//! A printer of this computer: set up for good, or taken away. CUPS prints
//! to one found in the network as it is, but then forgets it again.
//! cups-pk-helper does it, and polkit asks for the user's consent.

use super::PrinterNotice;

const MARKS: &[char] = &['_', '-', '.'];

#[zbus::proxy(
    interface = "org.opensuse.CupsPkHelper.Mechanism",
    default_service = "org.opensuse.CupsPkHelper.Mechanism",
    default_path = "/"
)]
trait Mechanism {
    fn printer_add(
        &self,
        name: &str,
        uri: &str,
        ppd: &str,
        info: &str,
        location: &str,
    ) -> zbus::Result<String>;
    fn printer_set_enabled(&self, name: &str, enabled: bool) -> zbus::Result<String>;
    fn printer_set_accept_jobs(
        &self,
        name: &str,
        accept: bool,
        reason: &str,
    ) -> zbus::Result<String>;
    fn printer_delete(&self, name: &str) -> zbus::Result<String>;
}

/// Set `name` up; `first` makes it the default, there is no other.
pub(crate) fn set_up(name: &str, uri: &str, first: bool) -> PrinterNotice {
    if !valid(name) || !network(uri) {
        return PrinterNotice::SetUpFailed;
    }
    let done = ask(async |cups| {
        // The printer itself says what it can do; no driver is needed.
        said(
            cups.printer_add(name, uri, "everywhere", &name.replace('_', " "), "")
                .await,
        )?;
        said(cups.printer_set_enabled(name, true).await)?;
        said(cups.printer_set_accept_jobs(name, true, "").await)
    });
    if let Err(error) = done {
        tracing::warn!("{name} not set up: {error}");
        return PrinterNotice::SetUpFailed;
    }
    if first {
        return super::set_default(name);
    }
    PrinterNotice::None
}

/// Take `name` away; `next` becomes the default if it was that.
pub(crate) fn remove(name: &str, next: Option<&str>) -> PrinterNotice {
    let done = ask(async |cups| said(cups.printer_delete(name).await));
    if let Err(error) = done {
        tracing::warn!("{name} not removed: {error}");
        return PrinterNotice::RemoveFailed;
    }
    next.map_or(PrinterNotice::None, super::set_default)
}

/// The helper answers with an error text, or with none.
fn said(answer: zbus::Result<String>) -> Result<(), String> {
    match answer {
        Ok(text) if text.is_empty() => Ok(()),
        Ok(text) => Err(text),
        Err(error) => Err(error.to_string()),
    }
}

fn ask(what: impl AsyncFnOnce(&MechanismProxy<'_>) -> Result<(), String>) -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime.block_on(async {
        let bus = zbus::Connection::system()
            .await
            .map_err(|e| e.to_string())?;
        let cups = MechanismProxy::new(&bus).await.map_err(|e| e.to_string())?;
        what(&cups).await
    })
}

/// The name of a printer in the network comes from whoever announces it.
fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 127
        && !name.starts_with('-')
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || MARKS.contains(&c))
}

fn network(uri: &str) -> bool {
    ["dnssd://", "ipp://", "ipps://"]
        .iter()
        .any(|kind| uri.starts_with(kind))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_printer_of_the_network_with_a_plain_name_is_set_up() {
        assert!(valid("Brother_DCP_L3550CDW_series") && valid("Büro-2"));
        for name in ["", "-x", "a b", "a/b", "a\nb"] {
            assert!(!valid(name), "{name:?}");
        }
        assert!(network("dnssd://Test%20Drucker._ipps._tcp.local/?uuid=1"));
        assert!(!network("file:///dev/null") && !network("socket://10.0.0.2"));
    }
}
