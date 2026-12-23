//! The D-Bus side: `org.freedesktop.impl.portal.FileChooser` and
//! `org.freedesktop.impl.portal.AppChooser` on the session bus, with an
//! `org.freedesktop.impl.portal.Request` object per open dialog.
//!
//! Each call becomes an [`Ask`] for the window side and waits for its
//! answer; zbus runs every call in its own task, so several dialogs can be
//! open at once. When the app withdraws a request, xdg-desktop-portal
//! calls `Close` on its Request object and the dialog closes.

use std::collections::HashMap;
use std::sync::Arc;

use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::object_server::ObjectServer;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};

use crate::activity::{Activity, IDLE_EXIT};
use crate::portal::{Answer, Ask, Kind, Options, Parent, ToUi};

pub const BUS_NAME: &str = "org.freedesktop.impl.portal.desktop.niwoe";
pub const PATH: &str = "/org/freedesktop/portal/desktop";

type Results = HashMap<String, OwnedValue>;

/// Shared by both interfaces.
#[derive(Clone)]
struct Portal {
    activity: Arc<Activity>,
    ui: Sender<ToUi>,
}

struct Request {
    handle: String,
    ui: Sender<ToUi>,
}

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    async fn close(&self, #[zbus(object_server)] server: &ObjectServer) {
        tracing::info!(handle = %self.handle, "request closed by the app");
        let _ = self.ui.send(ToUi::Close(self.handle.clone()));
        let _ = server.remove::<Request, _>(self.handle.as_str()).await;
    }
}

struct Call {
    handle: OwnedObjectPath,
    kind: Kind,
    app_id: String,
    parent_window: String,
    title: String,
    options: HashMap<String, OwnedValue>,
    choices: Vec<String>,
}

impl Portal {
    async fn ask(&self, server: &ObjectServer, call: Call) -> (u32, Results) {
        reply(&self.answer(server, call).await)
    }

    async fn answer(&self, server: &ObjectServer, call: Call) -> Answer {
        let _busy = self.activity.begin();
        let handle = call.handle.to_string();
        tracing::info!(
            kind = ?call.kind,
            app_id = %call.app_id,
            parent = %call.parent_window,
            "dialog requested"
        );
        let request = Request {
            handle: handle.clone(),
            ui: self.ui.clone(),
        };
        match server.at(call.handle.as_ref(), request).await {
            Ok(true) => {}
            Ok(false) | Err(_) => {
                tracing::warn!(%handle, "request object path is taken");
                return Answer::Failed;
            }
        }
        let (tx, rx) = tokio::sync::oneshot::channel();
        let ask = Ask {
            handle: handle.clone(),
            kind: call.kind,
            app_id: call.app_id,
            parent: Parent::parse(&call.parent_window),
            title: call.title,
            options: Options::parse(&call.options),
            choices: call.choices,
            reply: tx,
        };
        // A window side that went away answers "failed", never hangs.
        let answer = match self.ui.send(ToUi::Ask(Box::new(ask))) {
            Ok(()) => rx.await.unwrap_or(Answer::Failed),
            Err(_) => Answer::Failed,
        };
        let _ = server.remove::<Request, _>(handle.as_str()).await;
        tracing::info!(%handle, response = answer.response(), "dialog answered");
        answer
    }
}

fn reply(answer: &Answer) -> (u32, Results) {
    (answer.response(), answer.results())
}

struct FileChooser(Portal);

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
impl FileChooser {
    #[zbus(out_args("response", "results"))]
    #[allow(clippy::too_many_arguments)]
    async fn open_file(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> (u32, Results) {
        let call = Call {
            handle,
            kind: Kind::Open,
            app_id,
            parent_window,
            title,
            options,
            choices: Vec::new(),
        };
        self.0.ask(server, call).await
    }

    #[zbus(out_args("response", "results"))]
    async fn save_file(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> (u32, Results) {
        let call = Call {
            handle,
            kind: Kind::Save,
            app_id,
            parent_window,
            title,
            options,
            choices: Vec::new(),
        };
        self.0.ask(server, call).await
    }

    #[zbus(out_args("response", "results"))]
    async fn save_files(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: HashMap<String, OwnedValue>,
        #[zbus(object_server)] server: &ObjectServer,
    ) -> (u32, Results) {
        let call = Call {
            handle,
            kind: Kind::SaveFiles,
            app_id,
            parent_window,
            title,
            options,
            choices: Vec::new(),
        };
        self.0.ask(server, call).await
    }
}

struct AppChooser(Portal);

#[zbus::interface(name = "org.freedesktop.impl.portal.AppChooser")]
impl AppChooser {
    #[zbus(out_args("response", "results"))]
    #[allow(clippy::too_many_arguments)]
    async fn choose_application(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        choices: Vec<String>,
        options: HashMap<String, OwnedValue>,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(connection)] conn: &zbus::Connection,
    ) -> (u32, Results) {
        let asker = app_id.clone();
        let call = Call {
            handle,
            kind: Kind::ChooseApp,
            app_id,
            parent_window,
            title: String::new(),
            options,
            choices,
        };
        let answer = self.0.answer(server, call).await;
        if let Answer::App {
            choice,
            always: Some(mime),
        } = &answer
        {
            crate::remember::always(conn, &asker, mime, choice).await;
        }
        reply(&answer)
    }

    async fn update_choices(&self, handle: OwnedObjectPath, choices: Vec<String>) {
        let _busy = self.0.activity.begin();
        let _ = self.0.ui.send(ToUi::UpdateChoices {
            handle: handle.to_string(),
            choices,
        });
    }
}

/// After giving up the name, calls that already reached us are answered;
/// the portal ends once nothing happened for this long.
const QUIET_EXIT: std::time::Duration = std::time::Duration::from_secs(2);

/// Serve on the session bus until idle, then tell the window side to quit.
pub fn run(ui: Sender<ToUi>, activity: Arc<Activity>) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            tracing::error!("runtime: {e}");
            let _ = ui.send(ToUi::Quit);
            return;
        }
    };
    if let Err(e) = runtime.block_on(serve(ui.clone(), activity)) {
        tracing::error!("D-Bus: {e}");
    }
    let _ = ui.send(ToUi::Quit);
}

async fn serve(ui: Sender<ToUi>, activity: Arc<Activity>) -> zbus::Result<()> {
    let portal = Portal {
        activity: activity.clone(),
        ui,
    };
    let conn = zbus::connection::Builder::session()?
        .name(BUS_NAME)?
        .serve_at(PATH, FileChooser(portal.clone()))?
        .serve_at(PATH, AppChooser(portal))?
        .build()
        .await?;
    tracing::info!("serving {BUS_NAME}");
    let waiting = activity.clone();
    let idle = tokio::task::spawn_blocking(move || waiting.wait_idle(IDLE_EXIT));
    let _ = idle.await;
    // Give the name up first: new calls start a new instance instead of
    // reaching one that is leaving.
    if let Err(e) = conn.release_name(BUS_NAME).await {
        tracing::warn!("release name: {e}");
    }
    let _ = tokio::task::spawn_blocking(move || activity.wait_idle(QUIET_EXIT)).await;
    tracing::info!("idle, exiting");
    Ok(())
}
