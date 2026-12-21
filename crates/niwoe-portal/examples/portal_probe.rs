//! A test client for the portal: calls xdg-desktop-portal like an app,
//! waits for the `Response` and prints it. For checks in the VM.
//!
//!   portal_probe open-file [close-after-secs]
//!   portal_probe save-file [close-after-secs]
//!   portal_probe save-files [close-after-secs]          (two files)
//!   portal_probe open-uri <uri> [close-after-secs]     (ask=true: "Öffnen mit")
//!   portal_probe open-with <path> [ask]                (OpenURI.OpenFile)
//!
//! With `close-after-secs` the probe withdraws its request
//! (`org.freedesktop.portal.Request.Close`) after that many seconds; the
//! dialog must close.

use std::collections::HashMap;
use std::time::Duration;

use zbus::export::futures_core::Stream;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const TOKEN: &str = "niwoe_probe";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime");
    if let Err(e) = runtime.block_on(run(&args)) {
        eprintln!("portal_probe: {e}");
        std::process::exit(1);
    }
}

async fn run(args: &[String]) -> zbus::Result<()> {
    let conn = zbus::Connection::session().await?;
    // The request's path is known before the call (portal docs): subscribe
    // first so the response cannot be missed.
    let sender = conn
        .unique_name()
        .map(|n| n.trim_start_matches(':').replace('.', "_"))
        .unwrap_or_default();
    let handle = format!("{PATH}/request/{sender}/{TOKEN}");
    let request = zbus::Proxy::new(
        &conn,
        DEST,
        handle.as_str(),
        "org.freedesktop.portal.Request",
    )
    .await?;
    let mut responses = request.receive_signal("Response").await?;

    let mut options: HashMap<&str, Value<'_>> = HashMap::new();
    options.insert("handle_token", Value::from(TOKEN));
    let (what, close_after) = match args.first().map(String::as_str) {
        Some("open-file") => ("open-file", args.get(1)),
        Some("open-folder") => {
            options.insert("directory", Value::from(true));
            ("open-file", args.get(1))
        }
        Some("save-file") => {
            options.insert("current_name", Value::from("Notiz.txt"));
            ("save-file", args.get(1))
        }
        Some("save-files") => {
            // Byte strings with their NUL, as GTK sends them.
            let files = vec![b"Notizen.txt\0".to_vec(), b"Einkauf.txt\0".to_vec()];
            options.insert("files", Value::from(files));
            ("save-files", args.get(1))
        }
        Some("open-uri") => {
            options.insert("ask", Value::from(true));
            ("open-uri", args.get(2))
        }
        Some("open-with") => {
            options.insert("ask", Value::from(args.get(2).is_some_and(|a| a == "ask")));
            ("open-with", None)
        }
        _ => {
            eprintln!("usage: portal_probe open-file|open-folder|save-file|save-files|open-uri <uri>|open-with <path> [ask] [close-after-secs]");
            std::process::exit(2);
        }
    };
    let path: OwnedObjectPath = match what {
        "open-with" => {
            let file = std::fs::File::open(args.get(1).map(String::as_str).unwrap_or(""))
                .map_err(|e| zbus::Error::Failure(e.to_string()))?;
            let fd = zbus::zvariant::Fd::from(std::os::fd::AsFd::as_fd(&file));
            let iface = Some("org.freedesktop.portal.OpenURI");
            let reply = conn
                .call_method(Some(DEST), PATH, iface, "OpenFile", &("", fd, options))
                .await?;
            reply.body().deserialize()?
        }
        "open-uri" => {
            let uri = args.get(1).cloned().unwrap_or_default();
            let body = ("", uri.as_str(), options);
            call(&conn, "org.freedesktop.portal.OpenURI", "OpenURI", &body).await?
        }
        "save-file" => {
            let body = ("", "Probe: speichern", options);
            call(
                &conn,
                "org.freedesktop.portal.FileChooser",
                "SaveFile",
                &body,
            )
            .await?
        }
        "save-files" => {
            let body = ("", "Probe: mehrere speichern", options);
            let iface = "org.freedesktop.portal.FileChooser";
            call(&conn, iface, "SaveFiles", &body).await?
        }
        _ => {
            let body = ("", "Probe: öffnen", options);
            call(
                &conn,
                "org.freedesktop.portal.FileChooser",
                "OpenFile",
                &body,
            )
            .await?
        }
    };
    println!("request {}", path.as_str());
    if let Some(secs) = close_after.and_then(|s| s.parse::<u64>().ok()) {
        // Blocking is fine here: the response would queue meanwhile.
        std::thread::sleep(Duration::from_secs(secs));
        request.call_method("Close", &()).await?;
        println!("request withdrawn after {secs} s");
        return Ok(());
    }
    let message = std::future::poll_fn(|cx| std::pin::Pin::new(&mut responses).poll_next(cx))
        .await
        .ok_or(zbus::Error::Failure("no response".into()))?;
    let (code, results): (u32, HashMap<String, OwnedValue>) = message.body().deserialize()?;
    println!("response {code} {results:?}");
    Ok(())
}

type Body<'a> = (&'a str, &'a str, HashMap<&'a str, Value<'a>>);

async fn call(
    conn: &zbus::Connection,
    iface: &str,
    method: &str,
    body: &Body<'_>,
) -> zbus::Result<OwnedObjectPath> {
    let reply = conn
        .call_method(Some(DEST), PATH, Some(iface), method, body)
        .await?;
    reply.body().deserialize()
}
