//! A file as a picture. PNG, JPEG, WebP and SVG are read here; what else
//! there is goes through `convert`. The content decides, not the name.

use std::fs::File;
use std::io::{BufRead, BufReader, Read, Seek};
use std::path::Path;
use std::sync::Arc;

use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader};

use crate::picture::convert::{self, Tool};
use crate::picture::raster::Raster;

/// Larger files and pictures are refused: nobody's memory should burst.
pub const MAX_BYTES: u64 = 1 << 30;
pub const MAX_PIXELS: u64 = 200_000_000;
const MAX_SVG_BYTES: u64 = 16 << 20;
/// The longer side a drawing is made with.
const SVG_SIDE: u32 = 2560;

#[derive(Clone)]
pub struct Frame {
    pub raster: Arc<Raster>,
    /// How long it stays, in milliseconds.
    pub ms: u32,
}

#[derive(Clone)]
pub struct Picture {
    /// One, or more when it moves.
    pub frames: Vec<Frame>,
    /// The size in the file, turned as shown.
    pub size: (u32, u32),
    /// Drawn at any size: `size` is only a proposal.
    pub vector: bool,
}

impl Picture {
    pub fn still(raster: Raster, size: (u32, u32)) -> Picture {
        Picture {
            frames: vec![Frame {
                raster: Arc::new(raster),
                ms: 0,
            }],
            size,
            vector: false,
        }
    }

    pub fn turned(&self) -> Picture {
        let turn = |f: &Frame| Frame {
            raster: Arc::new(f.raster.turned()),
            ms: f.ms,
        };
        Picture {
            frames: self.frames.iter().map(turn).collect(),
            size: (self.size.1, self.size.0),
            vector: self.vector,
        }
    }

    /// The size in logical pixels it opens with.
    pub fn natural(&self, scale: f64) -> (f64, f64) {
        let (w, h) = (f64::from(self.size.0), f64::from(self.size.1));
        if self.vector {
            let k = f64::from(niwoe_tokens::Viewer::DEFAULT.vector_side) / w.max(h);
            (w * k, h * k)
        } else {
            (w / scale, h / scale)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Image(ImageFormat),
    Svg,
    Other(Tool),
}

/// `path` holds a picture, whatever it is called. A drawing is text, so
/// that its name must say it: a page of text may well contain one.
pub fn is(path: &Path) -> bool {
    if !std::fs::metadata(path).is_ok_and(|m| m.is_file()) {
        return false;
    }
    let mut head = Vec::with_capacity(64);
    let Ok(file) = File::open(path) else {
        return false;
    };
    let read = file.take(64).read_to_end(&mut head);
    // Two letters at the beginning of a text are no BMP.
    read.is_ok()
        && head.contains(&0)
        && matches!(kind(&head), Some(Kind::Image(_) | Kind::Other(_)))
}

/// What the first bytes say.
fn kind(head: &[u8]) -> Option<Kind> {
    let brand = |names: &[&[u8]]| {
        head.get(4..8) == Some(b"ftyp") && head.get(8..12).is_some_and(|b| names.contains(&b))
    };
    let starts = |with: &[u8]| head.starts_with(with);
    Some(if starts(b"\x89PNG") {
        Kind::Image(ImageFormat::Png)
    } else if starts(&[0xff, 0xd8, 0xff]) {
        Kind::Image(ImageFormat::Jpeg)
    } else if starts(b"RIFF") && head.get(8..12) == Some(b"WEBP") {
        Kind::Image(ImageFormat::WebP)
    } else if starts(b"GIF8") {
        Kind::Other(Tool::Gif)
    } else if starts(b"BM") {
        Kind::Other(Tool::Bmp)
    } else if starts(b"II*\0") || starts(b"MM\0*") {
        Kind::Other(Tool::Tiff)
    } else if starts(&[0xff, 0x0a]) || starts(b"\0\0\0\x0cJXL ") {
        Kind::Other(Tool::Jxl)
    } else if brand(&[
        b"heic", b"heix", b"heim", b"heis", b"hevc", b"mif1", b"msf1", b"avif", b"avis",
    ]) {
        Kind::Other(Tool::Heif)
    } else if head.windows(4).any(|w| w == b"<svg") || starts(b"\x1f\x8b") {
        Kind::Svg
    } else {
        return None;
    })
}

pub fn load(path: &Path) -> Option<Picture> {
    // A pipe or device named like a picture would hold up this thread.
    let about = std::fs::metadata(path).ok()?;
    if !about.is_file() || about.len() > MAX_BYTES {
        return None;
    }
    let mut head = Vec::with_capacity(4096);
    File::open(path)
        .ok()?
        .take(4096)
        .read_to_end(&mut head)
        .ok()?;
    match kind(&head)? {
        Kind::Image(format) => raster(BufReader::new(File::open(path).ok()?), format),
        Kind::Svg => apart(path),
        Kind::Other(tool) => convert::load(path, tool),
    }
}

/// As [`load`], but only the first picture of one that moves, and only
/// what a converter reads or a drawing, that one `px` large.
pub fn still(path: &Path, px: u32) -> Option<Picture> {
    // A page of text may well contain one: only its name says it.
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("svg"))
    {
        return svg(path, px as f32);
    }
    let mut head = Vec::with_capacity(64);
    File::open(path)
        .ok()?
        .take(64)
        .read_to_end(&mut head)
        .ok()?;
    match kind(&head)? {
        Kind::Other(tool) => convert::still(path, tool),
        _ => None,
    }
}

/// The same of a picture in memory, no larger than `px`.
pub fn small(bytes: &[u8], px: u32) -> Option<tiny_skia::Pixmap> {
    let Kind::Image(format) = kind(bytes)? else {
        return None;
    };
    let picture = raster(std::io::Cursor::new(bytes), format)?;
    let own = &picture.frames.first()?.raster;
    own.fitting(px)
}

/// A PNG, JPEG or WebP, turned as its camera noted.
pub fn raster(file: impl BufRead + Seek, format: ImageFormat) -> Option<Picture> {
    let mut reader = ImageReader::new(file);
    reader.set_format(format);
    let mut decoder = reader.into_decoder().ok()?;
    let (w, h) = decoder.dimensions();
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return None;
    }
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_PIXELS * 8);
    decoder.set_limits(limits).ok()?;
    let orientation = decoder
        .orientation()
        .unwrap_or(image::metadata::Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder).ok()?;
    image.apply_orientation(orientation);
    let rgba = image.into_rgba8();
    let size = rgba.dimensions();
    Some(Picture::still(
        Raster::from_rgba(size.0, size.1, rgba.into_raw())?,
        size,
    ))
}

/// A drawing can ask for more work than ever ends. Another process draws
/// it, with limits.
fn apart(path: &Path) -> Option<Picture> {
    if cfg!(test) {
        return svg(path, SVG_SIDE as f32);
    }
    let made = niwoe_folder::outside::picture(path, SVG_SIDE)?;
    Some(Picture {
        vector: true,
        ..Picture::still(Raster::from_pixmap(made.image), made.size)
    })
}

/// The drawing `path`, its longer side `side` pixels.
fn svg(path: &Path, side: f32) -> Option<Picture> {
    let bytes = niwoe_sys::regular::read(path, MAX_SVG_BYTES)?;
    niwoe_icons::svg_guard::with(&bytes, |tree| drawn(tree, side))
}

fn drawn(tree: &resvg::usvg::Tree, side: f32) -> Option<Picture> {
    let (w, h) = (tree.size().width(), tree.size().height());
    let k = side / w.max(h);
    let len = |v: f32| ((v * k).round() as u32).max(1);
    let mut pixmap = tiny_skia::Pixmap::new(len(w), len(h))?;
    let at = resvg::tiny_skia::Transform::from_scale(k, k);
    resvg::render(tree, at, &mut pixmap.as_mut());
    let size = (w.ceil() as u32, h.ceil() as u32);
    Some(Picture {
        vector: true,
        ..Picture::still(Raster::from_pixmap(pixmap), size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("niwoe-picture-{}-{name}", std::process::id()))
    }

    #[test]
    fn the_content_decides_not_the_name() {
        let path = file("falsch.jpg");
        image::RgbaImage::from_pixel(3, 2, image::Rgba([1, 2, 3, 255]))
            .save_with_format(&path, ImageFormat::Png)
            .unwrap();
        let p = load(&path).unwrap();
        assert_eq!((p.size, p.frames.len()), ((3, 2), 1));
        std::fs::write(&path, "kein Bild").unwrap();
        assert!(load(&path).is_none());
        std::fs::remove_file(path).unwrap();
        assert_eq!(kind(b"\0\0\0\x18ftypheic"), Some(Kind::Other(Tool::Heif)));
        assert_eq!(kind(b"\0\0\0\x18ftypisom"), None);
    }

    #[test]
    fn a_drawing_gets_a_small_picture_too() {
        let path = file("bild.svg");
        let text = "<svg xmlns='http://www.w3.org/2000/svg' width='40' height='20'><rect width='40' height='20'/></svg>";
        std::fs::write(&path, text).unwrap();
        let p = still(&path, 256).unwrap();
        assert_eq!(p.size, (40, 20));
        let own = p.frames[0].raster.fitting(256).unwrap();
        assert_eq!((own.width(), own.height()), (256, 128));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_text_is_no_picture_because_of_how_it_begins() {
        let path = file("seite");
        for text in ["BMW\n", "<p><svg></svg></p>", "GIF89a", "", "II*"] {
            std::fs::write(&path, text).unwrap();
            assert!(!is(&path), "{text}");
        }
        image::RgbaImage::new(3, 2)
            .save_with_format(&path, ImageFormat::Png)
            .unwrap();
        assert!(is(&path));
        std::fs::remove_file(path).unwrap();
        assert!(!is(Path::new("/dev/zero")) && !is(Path::new("/nichts")));
    }

    #[test]
    fn a_camera_held_upright_gives_an_upright_picture() {
        // A 4x2 JPEG with an EXIF block that says: turn by a quarter.
        let mut jpeg = Vec::new();
        image::RgbImage::from_pixel(4, 2, image::Rgb([200, 0, 0]))
            .write_to(&mut std::io::Cursor::new(&mut jpeg), ImageFormat::Jpeg)
            .unwrap();
        let mut exif = b"\xff\xe1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0".to_vec();
        exif.extend(b"\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0");
        jpeg.splice(2..2, exif);
        let path = file("hochkant.jpg");
        std::fs::write(&path, jpeg).unwrap();
        assert_eq!(load(&path).unwrap().size, (2, 4));
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn a_drawing_opens_large_whatever_its_size() {
        let path = file("z.svg");
        std::fs::write(
            &path,
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="8"><path d="M0 0h16v8H0z"/></svg>"#,
        )
        .unwrap();
        let p = load(&path).unwrap();
        assert_eq!(p.natural(1.5), (640.0, 320.0));
        assert_eq!(p.frames[0].raster.w, 2560);
        assert_eq!(p.turned().size, (8, 16));
        std::fs::remove_file(path).unwrap();
    }
}
