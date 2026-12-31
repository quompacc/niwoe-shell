//! The PNG in which one process of the preview hands a picture to another,
//! with the size of what it shows (text chunks as in the freedesktop
//! thumbnail standard).

use std::io::Read;
use std::path::Path;

use tiny_skia::Pixmap;

/// Larger files are not read.
const MAX_BYTES: u64 = 64 << 20;

#[derive(Debug, Clone)]
pub struct Thumb {
    pub image: Pixmap,
    /// The size of what it is a picture of, nought when it has none.
    pub size: (u32, u32),
}

/// A PNG that says how large the original is.
pub fn encode(thumb: &Thumb) -> Result<Vec<u8>, png::EncodingError> {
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

/// The picture at `file`.
pub fn open(file: &Path) -> Option<Thumb> {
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
    Some(Thumb { image, size })
}

/// A PNG as a premultiplied pixmap, with its text chunks.
fn decode(bytes: &[u8]) -> Option<(Pixmap, Vec<(String, String)>)> {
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
    let texts = info
        .uncompressed_latin1_text
        .iter()
        .map(|t| (t.keyword.clone(), t.text.clone()))
        .collect();
    Some((pixmap, texts))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_comes_back_with_its_size() {
        let mut image = Pixmap::new(3, 2).unwrap();
        // guard:allow: a colour in a test, not drawing code
        image.fill(tiny_skia::Color::from_rgba8(200, 0, 0, 255));
        let bytes = encode(&Thumb {
            image: image.clone(),
            size: (300, 200),
        })
        .unwrap();
        let file = std::env::temp_dir().join(format!("niwoe-thumb-{}.png", std::process::id()));
        std::fs::write(&file, bytes).unwrap();
        let again = open(&file).unwrap();
        assert_eq!((again.image, again.size), (image, (300, 200)));
        std::fs::remove_file(file).unwrap();
    }
}
