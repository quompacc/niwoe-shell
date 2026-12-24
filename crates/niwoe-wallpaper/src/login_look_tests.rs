use super::*;

fn uid() -> u32 {
    // SAFETY: getuid cannot fail.
    unsafe { libc::getuid() }
}

/// A fresh store in the temp directory, removed on drop.
struct Store(PathBuf);

impl Store {
    fn new(tag: &str) -> Store {
        let path =
            std::env::temp_dir().join(format!("niwoe-login-look-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Store(path)
    }

    fn mine(&self) -> PathBuf {
        let dir = user_dir(&self.0, uid());
        fs::create_dir_all(&dir).unwrap();
        dir
    }
}

impl Drop for Store {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn small() -> Small {
    let rgb = (0..12 * 8)
        .map(|i| [i as f32, 255.0 - i as f32, 128.0])
        .collect();
    Small {
        width: 12,
        height: 8,
        rgb,
    }
}

#[test]
fn what_the_shell_writes_the_login_reads() {
    let store = Store::new("roundtrip");
    let writer = Writer::new(&store.0).unwrap();
    assert_eq!(read_mode(&store.0, uid()), None);
    writer.mode(Mode::Light).unwrap();
    assert_eq!(read_mode(&store.0, uid()), Some(Mode::Light));
    writer.mode(Mode::Dark).unwrap();
    assert_eq!(read_mode(&store.0, uid()), Some(Mode::Dark));

    assert_eq!(read_square(&store.0, uid()), None);
    for square in [true, false] {
        writer.square(square).unwrap();
        assert_eq!(read_square(&store.0, uid()), Some(square));
    }

    assert!(!writer.has_picture());
    writer.picture(&small()).unwrap();
    assert!(writer.has_picture());
    assert_eq!(read_picture(&store.0, uid()), Some(small()));
    let meta = fs::metadata(user_dir(&store.0, uid()).join(PICTURE_FILE)).unwrap();
    assert_eq!(meta.mode() & 0o777, 0o644);
    writer.remove_picture().unwrap();
    writer.remove_picture().unwrap();
    assert_eq!(read_picture(&store.0, uid()), None);
}

#[test]
fn no_store_means_nothing_is_written() {
    assert!(Writer::new(Path::new("/nonexistent/niwoe/appearance")).is_none());
}

#[test]
fn files_of_another_user_are_ignored() {
    let store = Store::new("owner");
    // Our files, read as if for another uid: the owner does not match.
    let other = uid().wrapping_add(1);
    let dir = user_dir(&store.0, other);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join(MODE_FILE), "light\n").unwrap();
    assert_eq!(read_mode(&store.0, other), None);
}

#[test]
fn links_fifos_large_files_and_nonsense_are_ignored() {
    let store = Store::new("odd");
    let dir = store.mine();
    let target = store.0.join("elsewhere");
    fs::write(&target, "light").unwrap();
    std::os::unix::fs::symlink(&target, dir.join(MODE_FILE)).unwrap();
    assert_eq!(read_mode(&store.0, uid()), None);

    fs::remove_file(dir.join(MODE_FILE)).unwrap();
    let fifo = std::ffi::CString::new(dir.join(MODE_FILE).to_str().unwrap()).unwrap();
    // SAFETY: a valid C string.
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o644) }, 0);
    assert_eq!(
        read_mode(&store.0, uid()),
        None,
        "a FIFO neither hangs nor counts"
    );

    fs::remove_file(dir.join(MODE_FILE)).unwrap();
    for text in ["light light", "Light", "dark\n\n", " dark", "", "light-ish"] {
        fs::write(dir.join(MODE_FILE), text).unwrap();
        assert_eq!(read_mode(&store.0, uid()), None, "{text:?}");
    }
    for text in ["square\n\n", "Square", "", "no"] {
        fs::write(dir.join(CORNERS_FILE), text).unwrap();
        assert_eq!(read_square(&store.0, uid()), None, "{text:?}");
    }
    fs::write(dir.join(MODE_FILE), "dark").unwrap();
    assert_eq!(read_mode(&store.0, uid()), Some(Mode::Dark));

    fs::write(dir.join(PICTURE_FILE), b"\x89PNG\r\n\x1a\nnot really").unwrap();
    assert_eq!(read_picture(&store.0, uid()), None);
    let big = vec![0u8; MAX_PICTURE_BYTES as usize + 1];
    fs::write(dir.join(PICTURE_FILE), big).unwrap();
    assert_eq!(read_picture(&store.0, uid()), None);
}

#[test]
fn a_linked_user_directory_is_ignored() {
    let store = Store::new("dirlink");
    let real = store.0.join("real");
    fs::create_dir_all(&real).unwrap();
    fs::write(real.join(MODE_FILE), "light").unwrap();
    std::os::unix::fs::symlink(&real, user_dir(&store.0, uid())).unwrap();
    assert_eq!(read_mode(&store.0, uid()), None);
    // The writer does not write through it either.
    assert!(Writer::new(&store.0).is_none());
}

#[test]
fn a_picture_too_large_in_pixels_is_ignored() {
    let store = Store::new("pixels");
    let dir = store.mine();
    let wide = image::RgbImage::new(MAX_PICTURE_SIDE + 1, 1);
    wide.save_with_format(dir.join(PICTURE_FILE), image::ImageFormat::Png)
        .unwrap();
    assert_eq!(read_picture(&store.0, uid()), None);
}
