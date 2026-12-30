//! Guards of the packaging (docs/arch-pakete.md).
//!
//! - No private key anywhere in the work tree: not as PEM text, not base64
//!   encoded, not as a key or package file. The signing key lives only
//!   outside git.
//! - Every PKGBUILD takes its version from the workspace (one for all).

use std::fs;
use std::path::{Path, PathBuf};

/// Larger files are pictures; a key is a few kilobytes.
const MAX_SCANNED_BYTES: u64 = 1 << 20;

/// Build output, git's own data and other agents' worktrees.
const SKIPPED_DIRS: [&str; 3] = ["target", ".git", ".claude"];

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("niwoe-tokens must live below the workspace root")
        .to_path_buf()
}

fn collect_files(directory: &Path, files: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(directory)
        .unwrap_or_else(|error| panic!("cannot scan {}: {error}", directory.display()));
    for entry in entries {
        let entry = entry.expect("directory entry must be readable");
        let path = entry.path();
        let file_type = entry.file_type().expect("file type must be readable");
        if file_type.is_dir() {
            let name = entry.file_name();
            if !SKIPPED_DIRS.iter().any(|skip| name == *skip) {
                collect_files(&path, files);
            }
        } else if file_type.is_file() {
            files.push(path);
        }
    }
}

/// The markers are put together at run time, so this file does not match.
fn private_key_markers() -> Vec<Vec<u8>> {
    let pem = format!("{}{}", "PRIVATE ", "KEY-----");
    // base64 of "-----BEGIN PRIVATE KEY" and "-----BEGIN RSA PRIVATE KEY",
    // as a key would look inside a data element.
    let plist_pkcs8 = format!("{}{}", "LS0tLS1CRUdJTiBQUklW", "QVRFIEtFWS");
    let plist_rsa = format!("{}{}", "LS0tLS1CRUdJTiBSU0Eg", "UFJJVkFURSBLRVk");
    vec![
        pem.into_bytes(),
        plist_pkcs8.into_bytes(),
        plist_rsa.into_bytes(),
    ]
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}

fn is_key_or_package_file(path: &Path) -> bool {
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or_default();
    [
        ".pem", ".key", ".p12", ".pfx", ".sig", ".zst", ".kbx", ".gpg~", ".db",
    ]
    .iter()
    .any(|suffix| name.ends_with(suffix))
}

#[test]
fn no_private_key_or_package_in_the_tree() {
    let root = workspace_root();
    let mut files = Vec::new();
    collect_files(&root, &mut files);
    let markers = private_key_markers();

    let mut found = Vec::new();
    for path in files {
        let relative = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .display()
            .to_string();
        if is_key_or_package_file(&path) {
            found.push(format!("{relative}: key or package file"));
            continue;
        }
        let size = fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        if size > MAX_SCANNED_BYTES {
            continue;
        }
        let bytes = fs::read(&path).unwrap_or_default();
        if markers.iter().any(|marker| contains(&bytes, marker)) {
            found.push(format!("{relative}: private key"));
        }
    }

    assert!(
        found.is_empty(),
        "private keys and packages never belong in the tree (docs/arch-pakete.md):\n{}",
        found.join("\n")
    );
}

#[test]
fn every_pkgbuild_takes_the_workspace_version() {
    let folder = workspace_root().join("packaging/arch");
    let mut checked = 0;
    for entry in fs::read_dir(&folder).expect("packaging/arch") {
        let recipe = entry
            .expect("directory entry must be readable")
            .path()
            .join("PKGBUILD");
        let Ok(text) = fs::read_to_string(&recipe) else {
            continue; // a script beside the folders
        };
        let name = recipe.display();
        assert!(
            text.contains("source \"$NIWOE_PACKAGING/common.sh\""),
            "{name}: common.sh gives the version"
        );
        assert!(
            !text.lines().any(|line| line.starts_with("pkgver=")),
            "{name}: a version of its own"
        );
        checked += 1;
    }
    assert!(checked > 10, "no PKGBUILDs in packaging/arch");
}
