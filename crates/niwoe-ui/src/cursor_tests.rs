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

#[test]
fn nearest_preview_uses_first_frame_and_preserves_compositor_bytes() {
    let bytes = cursor(&[(16, 16, 16, 10), (32, 32, 32, 20), (32, 32, 32, 30)]);
    let image = first_nearest_frame(&bytes, 24).unwrap().image;
    assert_eq!(image.width(), 16);
    assert_eq!(&image.data()[..4], &[10, 10, 10, u8::MAX]);
    let image = first_nearest_frame(&bytes, 30).unwrap().image;
    assert_eq!(image.width(), 32);
    assert_eq!(image.data()[0], 20);
}

#[test]
fn invalid_offsets_dimensions_hotspots_and_truncated_files_are_rejected() {
    let bytes = cursor(&[(24, 24, 24, 10)]);
    for length in [0, 4, 15, 27, 63, bytes.len() - 1] {
        assert!(first_nearest_frame(&bytes[..length], 24).is_none());
    }
    for (offset, value) in [
        (4, u32::MAX),
        (12, 4097),
        (24, u32::MAX),
        (28 + 16, 0),
        (28 + 20, u32::MAX),
        (28 + 24, 25),
    ] {
        let mut invalid = bytes.clone();
        invalid[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
        assert!(first_nearest_frame(&invalid, 24).is_none());
    }
    assert!(first_nearest_frame(&cursor(&[(24, 257, 257, 10)]), 24).is_none());
    // Large unselected frames do not prevent a valid bounded selected preview.
    assert!(first_nearest_frame(&cursor(&[(24, 24, 24, 10), (256, 257, 257, 20)]), 24).is_some());
}

#[test]
fn lookup_stops_at_cycles_and_large_files_are_not_read() {
    let root = std::env::temp_dir().join(format!("niwoe-cursor-{}", std::process::id()));
    for (name, inherits) in [("A", "B"), ("B", "A")] {
        std::fs::create_dir_all(root.join(name)).unwrap();
        let text = format!("Inherits={inherits}\n");
        std::fs::write(root.join(name).join("index.theme"), text).unwrap();
    }
    assert!(find(std::slice::from_ref(&root), "A", &["left_ptr"]).is_none());
    let path = root.join("oversized");
    std::fs::write(&path, vec![0u8; FILE_LIMIT + 1]).unwrap();
    assert!(read_bounded(&path, FILE_LIMIT).is_none());
    std::fs::remove_dir_all(&root).unwrap();
}
