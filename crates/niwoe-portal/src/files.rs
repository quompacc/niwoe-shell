//! File dialogs (`org.freedesktop.impl.portal.FileChooser`): GNOME's file
//! manager shows them, this only passes the calls on. Naming Nautilus as a
//! portal of its own does not do: xdg-desktop-portal would start it while it
//! starts itself, and Nautilus asks xdg-desktop-portal for its look, so that
//! both waited for each other.

use std::collections::HashMap;
use std::sync::Arc;

use zbus::object_server::ObjectServer;
use zbus::zvariant::{OwnedObjectPath, OwnedValue};
use zbus::Connection;

use crate::activity::Activity;
use crate::dbus::PATH;
use crate::portal::Answer;

const NAUTILUS: &str = "org.gnome.Nautilus";
const INTERFACE: &str = "org.freedesktop.impl.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.impl.portal.Request";

type Options = HashMap<String, OwnedValue>;
type Reply = (u32, Options);

pub struct FileChooser(pub Arc<Activity>);

/// The app withdraws its request here; Nautilus has one of its own.
struct Request(tokio::sync::mpsc::Sender<()>);

#[zbus::interface(name = "org.freedesktop.impl.portal.Request")]
impl Request {
    async fn close(&self) {
        let _ = self.0.try_send(());
    }
}

/// Handle, app, its window, title and options, as all three calls have them.
type Call = (OwnedObjectPath, String, String, String, Options);

impl FileChooser {
    async fn pass_on(
        &self,
        method: &str,
        call: Call,
        server: &ObjectServer,
        conn: &Connection,
    ) -> Reply {
        let _busy = self.0.begin();
        let failed = || (Answer::Failed.response(), HashMap::new());
        let handle = call.0.clone();
        tracing::info!(method, app_id = %call.1, "file dialog");
        let (close, mut closed) = tokio::sync::mpsc::channel(1);
        if !server.at(&handle, Request(close)).await.unwrap_or(false) {
            tracing::warn!(%handle, "request object path is taken");
            return failed();
        }
        let asked = conn.call_method(Some(NAUTILUS), PATH, Some(INTERFACE), method, &call);
        let reply = tokio::select! {
            reply = asked => reply.and_then(|r| r.body().deserialize::<Reply>()),
            _ = closed.recv() => {
                let _ = conn
                    .call_method(Some(NAUTILUS), &handle, Some(REQUEST), "Close", &())
                    .await;
                Ok((Answer::Cancelled.response(), HashMap::new()))
            }
        };
        let _ = server.remove::<Request, _>(&handle).await;
        reply.unwrap_or_else(|e| {
            tracing::warn!("Nautilus: {e}");
            failed()
        })
    }
}

#[zbus::interface(name = "org.freedesktop.impl.portal.FileChooser")]
#[allow(clippy::too_many_arguments)]
impl FileChooser {
    #[zbus(out_args("response", "results"))]
    async fn open_file(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(connection)] conn: &Connection,
    ) -> Reply {
        let call = (handle, app_id, parent_window, title, options);
        self.pass_on("OpenFile", call, server, conn).await
    }

    #[zbus(out_args("response", "results"))]
    async fn save_file(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(connection)] conn: &Connection,
    ) -> Reply {
        let call = (handle, app_id, parent_window, title, options);
        self.pass_on("SaveFile", call, server, conn).await
    }

    #[zbus(out_args("response", "results"))]
    async fn save_files(
        &self,
        handle: OwnedObjectPath,
        app_id: String,
        parent_window: String,
        title: String,
        options: Options,
        #[zbus(object_server)] server: &ObjectServer,
        #[zbus(connection)] conn: &Connection,
    ) -> Reply {
        let call = (handle, app_id, parent_window, title, options);
        self.pass_on("SaveFiles", call, server, conn).await
    }
}
