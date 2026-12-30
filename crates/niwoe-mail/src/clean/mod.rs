//! What a mail says about itself, made safe to show: sender, links, the
//! provider's verdict, text.
//!
//! All of it is written by strangers. The functions are pure and never
//! panic, whatever they are given.

mod css;
mod dmarc;
mod dom;
mod html;
mod link;
mod plain;
mod sender;
mod shape;
mod text;

pub use dmarc::{dmarc, Dmarc};
pub use html::{Html, Pictures, Source, MAX_LINKS};
pub(crate) use link::percent_decode;
pub use link::{
    check_url, display_host, link_from_html, links_in_text, CheckedUrl, Link, LinkVerdict,
    LinkWarning, UrlRefused,
};
pub use plain::{html_to_linked_text, html_to_text};
pub use sender::{sender, Sender, SenderWarning};
pub use text::{clean_lines, clean_text};
