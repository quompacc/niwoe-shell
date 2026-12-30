#!/usr/bin/env python3
"""Writes crates/niwoe-mail/providers.tsv from Thunderbird's database.

    git clone --depth 1 https://github.com/thunderbird/autoconfig DIR
    python3 -I tools/mail/providers.py DIR > crates/niwoe-mail/providers.tsv

Only IMAP and SMTP with encryption are taken. Of several servers the one
encrypted from the first byte is preferred.
"""
import subprocess
import sys
import xml.etree.ElementTree as xml
from pathlib import Path

SECURITY = {"SSL": "tls", "STARTTLS": "starttls"}


def server(found, kind):
    able = []
    for s in found:
        security = SECURITY.get(s.findtext("socketType"))
        auth = {a.text.strip() for a in s.iter("authentication") if a.text}
        password = bool(auth & {"password-cleartext", "password-encrypted", "plain"})
        if not security or not (password or "OAuth2" in auth):
            continue
        user = (s.findtext("username") or "%EMAILADDRESS%").strip()
        host = s.findtext("hostname").strip()
        login = "password" if password else "browser"
        able.append((security != "tls", login != "password", host, s.findtext("port").strip(), security, user, login))
    if not able:
        return None
    _, _, host, port, security, user, login = min(able, key=lambda a: a[:2])
    return f"{host}:{port}:{security}", user, login


def main():
    root = Path(sys.argv[1])
    commit = subprocess.check_output(["git", "-C", root, "rev-parse", "HEAD"], text=True).strip()
    print("# From https://github.com/thunderbird/autoconfig (MPL-2.0), commit " + commit)
    print("# Written by tools/mail/providers.py. name, login, imap, its user, smtp, its user, domains")
    rows = []
    for path in sorted((root / "ispdb").glob("*.xml")):
        for p in xml.parse(path).getroot().iter("emailProvider"):
            imap = server(p.findall("incomingServer[@type='imap']"), "imap")
            smtp = server(p.findall("outgoingServer"), "smtp")
            domains = [d.text.strip().lower() for d in p.findall("domain") if d.text]
            if not imap or not smtp or not domains:
                continue
            name = (p.findtext("displayShortName") or p.findtext("displayName") or domains[0]).strip()
            login = "browser" if "browser" in (imap[2], smtp[2]) else "password"
            name = name.replace("%EMAILDOMAIN%", domains[0])
            name = {"GMail": "Gmail", "t-online": "T-Online"}.get(name, name)
            rows.append("\t".join([name, login, imap[0], imap[1], smtp[0], smtp[1], " ".join(domains)]))
    print("\n".join(sorted(rows, key=str.lower)))


main()
