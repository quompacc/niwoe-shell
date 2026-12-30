//! Find the servers of an address: the list, who takes the domain's mail,
//! what the provider says, what the domain names. Never tells anybody the
//! address, only its domain.

use std::process::{Command, Stdio};

use crate::address::Address;
use crate::server::Setup;
use crate::{autoconfig, dns, providers};

/// Waits for the network: for a thread. `None` means by hand.
pub fn find(address: &Address) -> Option<Setup> {
    providers::known(address)
        .or_else(|| {
            let takers = dns::mail_exchangers(&address.domain);
            takers
                .iter()
                .find_map(|mx| providers::known_by_mx(mx, address))
        })
        .or_else(|| {
            let mut places = autoconfig::places(&address.domain).into_iter();
            places.find_map(|place| autoconfig::read(&page(&place)?, address))
        })
        .or_else(|| dns::named(address))
}

/// A page, only with curl, only over TLS, only up to a size.
fn page(address: &str) -> Option<String> {
    let longest = autoconfig::LONGEST.to_string();
    let out = Command::new("curl")
        .args(["-q", "-fsSL", "--proto", "=https", "--max-redirs", "3"])
        .args(["--connect-timeout", "5", "--max-time", "10"])
        .args(["--max-filesize", &longest, "--", address])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    let good = out.status.success().then_some(out.stdout)?;
    String::from_utf8(good).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "asks the real name servers and providers; run by hand"]
    fn real_providers_are_found() {
        let mut missing = Vec::new();
        for domain in [
            "gmx.de",
            "ionos.de",
            "mailbox.org",
            "freenet.de",
            "infomaniak.com",
            "fastmail.com",
            "microsoft.com",
        ] {
            let address = Address::parse(&format!("niemand@{domain}")).unwrap();
            match find(&address) {
                Some(s) => println!(
                    "{domain}: {} {}:{} {}:{} {:?}",
                    s.name, s.imap.host, s.imap.port, s.smtp.host, s.smtp.port, s.login
                ),
                None => missing.push(domain),
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }
}
