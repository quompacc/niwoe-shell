use super::*;

fn cursor(frames: &[(u32, u32, u32, u8)]) -> Vec<u8> {
    let mut bytes = b"Xcur".to_vec();
    for n in [16u32, 1, frames.len() as u32] {
        bytes.extend(n.to_le_bytes());
    }
    let mut offset = 16 + frames.len() * 12;
    for (size, width, height, _) in frames {
        for n in [0xfffd_0002, *size, offset as u32] {
            bytes.extend(n.to_le_bytes());
        }
        offset += 36 + (width * height * 4) as usize;
    }
    for (size, width, height, pixel) in frames {
        for n in [36u32, 0xfffd_0002, *size, 1, *width, *height, 0, 0, 10] {
            bytes.extend(n.to_le_bytes());
        }
        for _ in 0..width * height {
            bytes.extend([*pixel, *pixel, *pixel, u8::MAX]);
        }
    }
    bytes
}

struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let nonce = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!(
            "niwoe-cursor-preview-{}-{nonce}",
            std::process::id()
        ));
        std::fs::create_dir(&root).unwrap();
        Self(root)
    }
    fn theme(&self, name: &str, metadata: &str, bytes: Option<&[u8]>) {
        let root = self.0.join(name);
        std::fs::create_dir_all(root.join("cursors")).unwrap();
        std::fs::write(root.join("index.theme"), metadata).unwrap();
        if let Some(bytes) = bytes {
            std::fs::write(root.join("cursors/left_ptr"), bytes).unwrap();
        }
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn inherited_preview_has_localized_name_reuses_arc_and_invalidates_size_or_file() {
    let root = Fixture::new();
    root.theme(
        "Child",
        "[Icon Theme]\nName=Child\nName[de]=Lesbarer Zeiger\nInherits=Parent\n",
        None,
    );
    root.theme(
        "Parent",
        "[Icon Theme]\nName=Parent\n",
        Some(&cursor(&[(16, 16, 16, 10), (32, 32, 32, 20)])),
    );
    let themes = vec!["Child".to_string()];
    let load = |size, previous| {
        CursorPreviews::load_in_roots(
            themes.clone(),
            size,
            previous,
            std::slice::from_ref(&root.0),
        )
    };
    let first = load(16, CursorPreviews::default());
    assert_eq!(first.entries[0].label, "Lesbarer Zeiger");
    let image = first.entries[0].image.as_ref().unwrap().clone();
    let again = load(16, first);
    assert!(Arc::ptr_eq(
        &image,
        again.entries[0].image.as_ref().unwrap()
    ));
    assert!(!again.matches(&themes, 32));
    assert!(!again.matches(&["Other".to_string()], 16));
    let larger = load(32, again);
    assert_eq!(larger.entries[0].image.as_ref().unwrap().width(), 32);
    assert!(!Arc::ptr_eq(
        &image,
        larger.entries[0].image.as_ref().unwrap()
    ));
    root.theme(
        "Parent",
        "[Icon Theme]\n",
        Some(&cursor(&[(32, 31, 31, 30)])),
    );
    let changed = load(32, larger);
    assert_eq!(changed.entries[0].image.as_ref().unwrap().width(), 31);
    std::fs::remove_file(root.0.join("Parent/cursors/left_ptr")).unwrap();
    assert!(load(32, changed).entries[0].image.is_none());
}

#[test]
fn the_first_root_wins() {
    let first = Fixture::new();
    let second = Fixture::new();
    first.theme(
        "Theme",
        "[Icon Theme]\n",
        Some(&cursor(&[(24, 24, 24, 10)])),
    );
    second.theme(
        "Theme",
        "[Icon Theme]\n",
        Some(&cursor(&[(24, 24, 24, 20)])),
    );
    let previews = CursorPreviews::load_in_roots(
        vec!["Theme".to_string()],
        24,
        CursorPreviews::default(),
        &[first.0.clone(), second.0.clone()],
    );
    assert_eq!(previews.entries[0].image.as_ref().unwrap().data()[0], 10);
}
