//! The freedesktop thumbnail cache (Thumbnail Managing Standard):
//! `~/.cache/thumbnails/{normal,large,x-large,xx-large}/<md5(uri)>.png`,
//! written by file managers and thumbnailers. A thumbnail counts only
//! when its `Thumb::URI` names the file and its `Thumb::MTime` is the
//! file's; otherwise it is stale. Pictures decoded here are kept there as
//! well, so a folder of photos is quick the second time.

use std::io::{Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use tiny_skia::Pixmap;

use super::md5;

/// The cache's folders and their sizes, small to large.
const SIZES: [(&str, u32); 4] = [
    ("normal", 128),
    ("large", 256),
    ("x-large", 512),
    ("xx-large", 1024),
];

/// The size kept: enough for the largest tiles.
pub const KEPT: u32 = 512;
/// And for a preview that takes long to make, as large as it is looked at.
pub const KEPT_LARGE: u32 = 1024;

/// A picture out of the cache, or for it.
#[derive(Debug, Clone)]
pub struct Thumb {
    pub image: Pixmap,
    /// The size of what it is a picture of, nought when it has none.
    pub size: (u32, u32),
}

/// Thumbnails larger than this are not read.
const MAX_BYTES: u64 = 8 << 20;

/// `$XDG_CACHE_HOME/thumbnails` or `~/.cache/thumbnails`.
pub fn root() -> Option<PathBuf> {
    let cache = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache")))?;
    Some(cache.join("thumbnails"))
}

/// The URI as GLib writes it (`g_filename_to_uri`): the thumbnail's name
/// is the MD5 of exactly this text.
pub fn glib_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()/&=:@+$,".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// A valid thumbnail of `path` (modified at `mtime`) made for at least
/// `px` pixels.
pub fn sharp(root: &Path, path: &Path, mtime: i64, px: u32) -> Option<Thumb> {
    let (uri, name) = named(path);
    SIZES
        .iter()
        .filter(|(_, size)| *size >= px)
        .find_map(|(dir, _)| read(&root.join(dir).join(&name), &uri, mtime))
}

/// As `sharp`, or else the largest valid one.
pub fn find(root: &Path, path: &Path, mtime: i64, px: u32) -> Option<Thumb> {
    sharp(root, path, mtime, px).or_else(|| {
        let (uri, name) = named(path);
        SIZES
            .iter()
            .rev()
            .filter(|(_, size)| *size < px)
            .find_map(|(dir, _)| read(&root.join(dir).join(&name), &uri, mtime))
    })
}

/// The URI of `path` and the name its thumbnails have.
fn named(path: &Path) -> (String, String) {
    let uri = glib_uri(path);
    let name = format!("{}.png", md5::hex(uri.as_bytes()));
    (uri, name)
}

/// Keep `thumb` as the thumbnail of `path`. Only the user
/// can read it, and it is complete or not there at all.
pub fn keep(root: &Path, path: &Path, mtime: i64, thumb: &Thumb) -> std::io::Result<()> {
    if path.starts_with(root) {
        return Ok(()); // No thumbnails of thumbnails.
    }
    let side = thumb.image.width().max(thumb.image.height());
    let kept = SIZES.iter().filter(|(_, size)| *size >= KEPT);
    let folder = kept.clone().find(|(_, size)| *size >= side);
    let Some((folder, _)) = folder else {
        return Ok(());
    };
    let dir = root.join(folder);
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&dir)?;
    let (uri, name) = named(path);
    let bytes = encode(thumb, &uri, mtime).map_err(std::io::Error::other)?;
    let thread = std::thread::current().id();
    let part = dir.join(format!(".{name}.{}-{thread:?}", std::process::id()));
    let written = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&part)
        .and_then(|mut file| file.write_all(&bytes))
        .and_then(|()| std::fs::rename(&part, dir.join(&name)));
    if written.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    written
}

/// A PNG that says what it is a picture of.
pub fn encode(thumb: &Thumb, uri: &str, mtime: i64) -> Result<Vec<u8>, png::EncodingError> {
    let image = &thumb.image;
    let mut straight = Vec::with_capacity(image.data().len());
    for px in image.pixels() {
        let c = px.demultiply();
        straight.extend_from_slice(&[c.red(), c.green(), c.blue(), c.alpha()]);
    }
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, image.width(), image.height());
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    encoder.add_text_chunk("Thumb::URI".into(), uri.into())?;
    encoder.add_text_chunk("Thumb::MTime".into(), mtime.to_string())?;
    if thumb.size.0 > 0 && thumb.size.1 > 0 {
        encoder.add_text_chunk("Thumb::Image::Width".into(), thumb.size.0.to_string())?;
        encoder.add_text_chunk("Thumb::Image::Height".into(), thumb.size.1.to_string())?;
    }
    encoder.add_text_chunk("Software".into(), "NIWOE".into())?;
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&straight)?;
    writer.finish()?;
    Ok(out)
}

/// The thumbnail at `file` if it belongs to `uri` as of `mtime`.
fn read(file: &Path, uri: &str, mtime: i64) -> Option<Thumb> {
    let (thumb, texts) = open(file)?;
    let says = |key: &str| {
        texts
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    let same_uri = says("Thumb::URI") == Some(uri);
    let same_time = says("Thumb::MTime").and_then(|t| t.trim().parse::<i64>().ok()) == Some(mtime);
    (same_uri && same_time).then_some(thumb)
}

/// The PNG at `file` with its texts.
pub fn open(file: &Path) -> Option<(Thumb, Vec<(String, String)>)> {
    let meta = std::fs::metadata(file).ok()?;
    if !meta.is_file() || meta.len() > MAX_BYTES {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    std::fs::File::open(file)
        .ok()?
        .take(MAX_BYTES)
        .read_to_end(&mut bytes)
        .ok()?;
    let (image, texts) = decode(&bytes)?;
    let side = |key: &str| {
        let text = texts.iter().find(|(k, _)| k == key);
        text.and_then(|(_, v)| v.trim().parse().ok()).unwrap_or(0)
    };
    let size = (side("Thumb::Image::Width"), side("Thumb::Image::Height"));
    Some((Thumb { image, size }, texts))
}

/// A PNG as a premultiplied pixmap, with its text chunks.
pub fn decode(bytes: &[u8]) -> Option<(Pixmap, Vec<(String, String)>)> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().ok()?;
    let (w, h) = (reader.info().width, reader.info().height);
    if w == 0 || h == 0 || w > 4096 || h > 4096 {
        return None;
    }
    let mut buf = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut buf).ok()?;
    let data = &buf[..frame.buffer_size()];
    let mut pixmap = Pixmap::new(w, h)?;
    let out = pixmap.data_mut();
    let channels = frame.color_type.samples();
    for (i, px) in data.chunks_exact(channels).enumerate() {
        let (r, g, b, a) = match px {
            [v] => (*v, *v, *v, 255),
            [v, a] => (*v, *v, *v, *a),
            [r, g, b] => (*r, *g, *b, 255),
            [r, g, b, a] => (*r, *g, *b, *a),
            _ => return None,
        };
        let pre = |c: u8| ((u16::from(c) * u16::from(a) + 127) / 255) as u8;
        out.get_mut(i * 4..i * 4 + 4)?
            .copy_from_slice(&[pre(r), pre(g), pre(b), a]);
    }
    // Text chunks may also follow the image.
    let _ = reader.finish();
    let info = reader.info();
    let mut texts: Vec<(String, String)> = info
        .uncompressed_latin1_text
        .iter()
        .map(|t| (t.keyword.clone(), t.text.clone()))
        .collect();
    for t in &info.compressed_latin1_text {
        if let Ok(text) = t.get_text() {
            texts.push((t.keyword.clone(), text));
        }
    }
    for t in &info.utf8_text {
        if let Ok(text) = t.get_text() {
            texts.push((t.keyword.clone(), text));
        }
    }
    Some((pixmap, texts))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_thumb(file: &Path, uri: &str, mtime: i64) {
        let out = std::fs::File::create(file).unwrap();
        let mut encoder = png::Encoder::new(std::io::BufWriter::new(out), 2, 2);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .add_text_chunk("Thumb::URI".into(), uri.into())
            .unwrap();
        encoder
            .add_text_chunk("Thumb::MTime".into(), mtime.to_string())
            .unwrap();
        let mut writer = encoder.write_header().unwrap();
        writer.write_image_data(&[200u8; 16]).unwrap();
    }

    #[test]
    fn uris_are_escaped_like_glib() {
        assert_eq!(
            glib_uri(Path::new("/home/ed/Notizen (2).txt")),
            "file:///home/ed/Notizen%20(2).txt"
        );
        assert_eq!(glib_uri(Path::new("/a/ä#b")), "file:///a/%C3%A4%23b");
    }

    #[test]
    fn only_fresh_thumbnails_count() {
        let root = std::env::temp_dir().join(format!("niwoe-thumbs-{}", std::process::id()));
        std::fs::create_dir_all(root.join("large")).unwrap();
        let file = Path::new("/home/ed/Bericht.pdf");
        let uri = glib_uri(file);
        let png = root
            .join("large")
            .join(format!("{}.png", md5::hex(uri.as_bytes())));
        write_thumb(&png, &uri, 1700);
        let found = find(&root, file, 1700, 200).expect("found");
        assert_eq!((found.image.width(), found.image.height()), (2, 2));
        assert!(find(&root, file, 1701, 200).is_none(), "stale mtime");
        write_thumb(&png, "file:///else", 1700);
        assert!(find(&root, file, 1700, 200).is_none(), "other uri");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn a_kept_thumbnail_is_found_and_private() {
        use std::os::unix::fs::PermissionsExt;
        let root = std::env::temp_dir().join(format!("niwoe-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let file = Path::new("/home/ed/Küste am Morgen.jpg");
        let mut image = Pixmap::new(3, 2).unwrap();
        image.fill(tiny_skia::Color::from_rgba8(200, 100, 50, 255));
        let image = Thumb {
            image,
            size: (30, 20),
        };
        keep(&root, file, 1700, &image).unwrap();
        let found = sharp(&root, file, 1700, 400).unwrap();
        assert_eq!(found.image.data(), image.image.data());
        assert_eq!(found.size, (30, 20));
        assert!(sharp(&root, file, 1700, 600).is_none(), "too small");
        assert!(find(&root, file, 1700, 600).is_some(), "better than none");
        assert!(sharp(&root, file, 1701, 400).is_none(), "stale");
        let kept: Vec<_> = std::fs::read_dir(root.join("x-large")).unwrap().collect();
        assert_eq!(kept.len(), 1, "nothing half written stays");
        let mode = kept[0].as_ref().unwrap().metadata().unwrap().permissions();
        assert_eq!(mode.mode() & 0o777, 0o600);
        // The cache's own pictures get none.
        let own = root.join("x-large").join("a.png");
        keep(&root, &own, 1, &image).unwrap();
        assert!(find(&root, &own, 1, 100).is_none());
        let _ = std::fs::remove_dir_all(root);
    }
}
