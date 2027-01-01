mod collection;
pub mod fontconfig;

use std::{
    collections::HashMap,
    ffi::{c_char, c_int, c_long, c_short, c_uchar, c_uint, c_ulong, c_ushort, c_void},
    ptr,
};

const FT_LOAD_RENDER: c_int = 0x4;
const FT_PIXEL_MODE_GRAY: c_uchar = 2;

type FtError = c_int;
type FtLibrary = *mut c_void;
type FtFace = *mut FtFaceRec;
type FtGlyphSlot = *mut FtGlyphSlotRec;

#[repr(C)]
struct FtGeneric {
    data: *mut c_void,
    finalizer: Option<unsafe extern "C" fn(*mut c_void)>,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct FtVector {
    x: c_long,
    y: c_long,
}

#[repr(C)]
struct FtBbox {
    x_min: c_long,
    y_min: c_long,
    x_max: c_long,
    y_max: c_long,
}

#[repr(C)]
struct FtBitmap {
    rows: c_uint,
    width: c_uint,
    pitch: c_int,
    buffer: *mut c_uchar,
    num_grays: c_ushort,
    pixel_mode: c_uchar,
    palette_mode: c_uchar,
    palette: *mut c_void,
}

#[repr(C)]
struct FtGlyphMetrics {
    width: c_long,
    height: c_long,
    hori_bearing_x: c_long,
    hori_bearing_y: c_long,
    hori_advance: c_long,
    vert_bearing_x: c_long,
    vert_bearing_y: c_long,
    vert_advance: c_long,
}

#[repr(C)]
struct FtGlyphSlotRec {
    library: FtLibrary,
    face: FtFace,
    next: FtGlyphSlot,
    glyph_index: c_uint,
    generic: FtGeneric,
    metrics: FtGlyphMetrics,
    linear_hori_advance: c_long,
    linear_vert_advance: c_long,
    advance: FtVector,
    format: c_uint,
    bitmap: FtBitmap,
    bitmap_left: c_int,
    bitmap_top: c_int,
}

#[repr(C)]
struct FtFaceRec {
    num_faces: c_long,
    face_index: c_long,
    face_flags: c_long,
    style_flags: c_long,
    num_glyphs: c_long,
    family_name: *const c_char,
    style_name: *const c_char,
    num_fixed_sizes: c_int,
    available_sizes: *mut c_void,
    num_charmaps: c_int,
    charmaps: *mut c_void,
    generic: FtGeneric,
    bbox: FtBbox,
    units_per_em: c_ushort,
    ascender: c_short,
    descender: c_short,
    height: c_short,
    max_advance_width: c_short,
    max_advance_height: c_short,
    underline_position: c_short,
    underline_thickness: c_short,
    glyph: FtGlyphSlot,
}

#[link(name = "freetype")]
extern "C" {
    fn FT_Init_FreeType(alibrary: *mut FtLibrary) -> FtError;
    fn FT_Done_FreeType(library: FtLibrary) -> FtError;
    fn FT_New_Memory_Face(
        library: FtLibrary,
        file_base: *const c_uchar,
        file_size: c_long,
        face_index: c_long,
        aface: *mut FtFace,
    ) -> FtError;
    fn FT_Done_Face(face: FtFace) -> FtError;
    fn FT_Set_Pixel_Sizes(face: FtFace, pixel_width: c_uint, pixel_height: c_uint) -> FtError;
    fn FT_Load_Char(face: FtFace, char_code: c_ulong, load_flags: c_int) -> FtError;
    fn FT_Get_Char_Index(face: FtFace, charcode: c_ulong) -> c_uint;
    fn FT_Load_Sfnt_Table(
        face: FtFace,
        tag: c_ulong,
        offset: c_long,
        buffer: *mut c_uchar,
        length: *mut c_ulong,
    ) -> FtError;
}

/// Glyphs kept per face. A UI uses a few hundred (characters × sizes);
/// past this the cache starts over instead of growing without bound.
const GLYPH_CACHE_LIMIT: usize = 2048;

/// Where the face's bytes live: in the binary, or owned by the face.
enum FontBytes {
    Static(&'static [u8]),
    Owned(Box<[u8]>),
}

impl FontBytes {
    fn as_slice(&self) -> &[u8] {
        match self {
            Self::Static(bytes) => bytes,
            Self::Owned(bytes) => bytes,
        }
    }
}

pub struct Glyph {
    pub width: usize,
    pub height: usize,
    pub left: i32,
    pub top: i32,
    pub advance_x: f32,
    pub bitmap: Vec<u8>,
}

pub struct Font {
    library: FtLibrary,
    face: FtFace,
    // FreeType reads the face from these bytes; they outlive `face`.
    _bytes: FontBytes,
    glyph_cache: HashMap<(char, u32), Glyph>,
}

unsafe impl Send for Font {}

impl Font {
    /// A face over bytes built into the binary.
    pub fn from_static_bytes(bytes: &'static [u8]) -> Option<Self> {
        Self::new(FontBytes::Static(bytes))
    }

    /// A face that owns its bytes, such as a file read at startup.
    pub fn from_bytes(bytes: Vec<u8>) -> Option<Self> {
        Self::new(FontBytes::Owned(bytes.into_boxed_slice()))
    }

    fn new(bytes: FontBytes) -> Option<Self> {
        let mut library: FtLibrary = ptr::null_mut();
        if unsafe { FT_Init_FreeType(&mut library) } != 0 || library.is_null() {
            return None;
        }
        let mut face: FtFace = ptr::null_mut();
        let data = bytes.as_slice();
        let Ok(file_size) = c_long::try_from(data.len()) else {
            unsafe {
                FT_Done_FreeType(library);
            }
            return None;
        };
        // The boxed or static bytes do not move when `bytes` does.
        let err = unsafe { FT_New_Memory_Face(library, data.as_ptr(), file_size, 0, &mut face) };
        if err != 0 || face.is_null() {
            unsafe {
                FT_Done_FreeType(library);
            }
            return None;
        }
        Some(Self {
            library,
            face,
            _bytes: bytes,
            glyph_cache: HashMap::new(),
        })
    }

    /// Whether the face has a glyph for every non-blank character.
    pub fn has_glyphs(&self, text: &str) -> bool {
        text.chars()
            .filter(|ch| !ch.is_whitespace())
            .all(|ch| unsafe { FT_Get_Char_Index(self.face, ch as c_ulong) } != 0)
    }

    /// (ascent, descent) at `size_px`, descent negative. Read the way
    /// ttf-parser (and so fontdue) reads them: typographic metrics when
    /// OS/2 asks for them, else `hhea`, with the same fallbacks.
    pub fn line_metrics(&self, size_px: f32) -> Option<(f32, f32)> {
        let head = self.sfnt_table(*b"head")?;
        let units_per_em = read_u16(&head, 18)?;
        if units_per_em == 0 {
            return None;
        }
        let hhea = self.sfnt_table(*b"hhea")?;
        let os2 = self.sfnt_table(*b"OS/2");
        let (ascender, descender) =
            vertical_metrics((read_i16(&hhea, 4)?, read_i16(&hhea, 6)?), os2.as_deref());
        let scale = size_px / f32::from(units_per_em);
        Some((f32::from(ascender) * scale, f32::from(descender) * scale))
    }

    /// The raw bytes of one sfnt table of the face.
    fn sfnt_table(&self, tag: [u8; 4]) -> Option<Vec<u8>> {
        let tag = c_ulong::from(u32::from_be_bytes(tag));
        let mut length: c_ulong = 0;
        let err = unsafe { FT_Load_Sfnt_Table(self.face, tag, 0, ptr::null_mut(), &mut length) };
        if err != 0 || length == 0 {
            return None;
        }
        let mut table = vec![0u8; usize::try_from(length).ok()?];
        let err = unsafe { FT_Load_Sfnt_Table(self.face, tag, 0, table.as_mut_ptr(), &mut length) };
        (err == 0).then_some(table)
    }

    fn set_size(&mut self, size_px: f32) -> bool {
        let px = size_px.round().clamp(1.0, 512.0) as c_uint;
        unsafe { FT_Set_Pixel_Sizes(self.face, 0, px) == 0 }
    }

    /// The rendered glyph, from the cache after the first call: drawing
    /// text that was drawn before allocates nothing.
    pub fn rasterize(&mut self, ch: char, size_px: f32) -> Option<&Glyph> {
        let size = size_px.round().clamp(1.0, 512.0) as u32;
        if self.glyph_cache.contains_key(&(ch, size)) {
            return self.glyph_cache.get(&(ch, size));
        }
        if !self.set_size(size_px) {
            return None;
        }
        if unsafe { FT_Load_Char(self.face, ch as c_ulong, FT_LOAD_RENDER) } != 0 {
            return None;
        }
        let slot = unsafe { (*self.face).glyph };
        if slot.is_null() {
            return None;
        }
        let slot_ref = unsafe { &*slot };
        let bitmap = &slot_ref.bitmap;
        let width = bitmap.width as usize;
        let height = bitmap.rows as usize;
        let mut pixels = vec![0u8; width.saturating_mul(height)];
        if width > 0
            && height > 0
            && !bitmap.buffer.is_null()
            && bitmap.pixel_mode == FT_PIXEL_MODE_GRAY
        {
            let pitch = bitmap.pitch;
            let abs_pitch = pitch.unsigned_abs() as usize;
            for row in 0..height {
                let src_row = if pitch >= 0 { row } else { height - 1 - row };
                let src = unsafe { bitmap.buffer.add(src_row * abs_pitch) };
                let dst = row * width;
                unsafe {
                    ptr::copy_nonoverlapping(src, pixels[dst..].as_mut_ptr(), width);
                }
            }
        }
        let glyph = Glyph {
            width,
            height,
            left: slot_ref.bitmap_left,
            top: slot_ref.bitmap_top,
            advance_x: slot_ref.advance.x as f32 / 64.0,
            bitmap: pixels,
        };
        if self.glyph_cache.len() >= GLYPH_CACHE_LIMIT {
            self.glyph_cache.clear();
        }
        Some(self.glyph_cache.entry((ch, size)).or_insert(glyph))
    }

    pub fn measure_text(&mut self, text: &str, size_px: f32) -> Option<(i32, i32)> {
        let mut width = 0.0f32;
        let mut above = 0i32;
        let mut below = 0i32;
        for ch in text.chars() {
            let glyph = self.rasterize(ch, size_px)?;
            width += glyph.advance_x;
            above = above.max(glyph.top.max(0));
            below = below.max((glyph.height as i32 - glyph.top).max(0));
        }
        Some((width.round() as i32, above + below))
    }
}

fn read_u16(table: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*table.get(at)?, *table.get(at + 1)?]))
}

fn read_i16(table: &[u8], at: usize) -> Option<i16> {
    read_u16(table, at).map(|v| v as i16)
}

/// Ascender and descender in font units from `hhea` and `OS/2`, as
/// ttf-parser 0.21 `Face::ascender`/`descender` choose them.
fn vertical_metrics(hhea: (i16, i16), os2: Option<&[u8]>) -> (i16, i16) {
    const SELECTION: usize = 62;
    const TYPO_ASCENDER: usize = 68;
    const TYPO_DESCENDER: usize = 70;
    const WIN_ASCENT: usize = 74;
    const WIN_DESCENT: usize = 76;
    const USE_TYPO_METRICS: u16 = 1 << 7;
    let Some(os2) = os2 else {
        return hhea;
    };
    let field = |at| read_i16(os2, at).unwrap_or(0);
    let version = read_u16(os2, 0).unwrap_or(0);
    let use_typo = version >= 4 && read_u16(os2, SELECTION).unwrap_or(0) & USE_TYPO_METRICS != 0;
    if use_typo {
        return (field(TYPO_ASCENDER), field(TYPO_DESCENDER));
    }
    let pick = |hhea: i16, typo: i16, win: i16| match (hhea, typo) {
        (0, 0) => win,
        (0, typo) => typo,
        (hhea, _) => hhea,
    };
    (
        pick(hhea.0, field(TYPO_ASCENDER), field(WIN_ASCENT)),
        pick(hhea.1, field(TYPO_DESCENDER), -field(WIN_DESCENT)),
    )
}

impl Drop for Font {
    fn drop(&mut self) {
        unsafe {
            FT_Done_Face(self.face);
            FT_Done_FreeType(self.library);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Font;

    #[test]
    fn freetype_rasterizes_embedded_font() {
        let bytes = niwoe_tokens::font::ADWAITA_SANS_REGULAR;
        let Some(mut font) = Font::from_static_bytes(bytes) else {
            panic!("FreeType failed to load embedded font");
        };
        let glyph = font.rasterize('H', 14.0).expect("glyph");
        assert!(glyph.width > 0);
        assert!(glyph.height > 0);
        assert!(glyph.bitmap.iter().any(|a| *a > 0));
    }

    #[test]
    fn a_cached_glyph_is_not_copied() {
        let mut font = Font::from_static_bytes(niwoe_tokens::font::ADWAITA_SANS_REGULAR)
            .expect("embedded font");
        let first = font.rasterize('a', 13.0).expect("glyph").bitmap.as_ptr();
        let again = font.rasterize('a', 13.0).expect("glyph").bitmap.as_ptr();
        assert_eq!(first, again);
    }

    #[test]
    fn the_glyph_cache_is_bounded() {
        let mut font = Font::from_static_bytes(niwoe_tokens::font::ADWAITA_SANS_REGULAR)
            .expect("embedded font");
        for size in 1..=40u32 {
            for ch in ('!'..='~').take(60) {
                font.rasterize(ch, size as f32);
            }
        }
        assert!(font.glyph_cache.len() <= super::GLYPH_CACHE_LIMIT);
    }

    #[test]
    fn an_owned_face_reads_coverage() {
        let font = Font::from_bytes(niwoe_tokens::font::ADWAITA_SANS_REGULAR.to_vec())
            .expect("owned font");
        assert!(font.has_glyphs("Hallo Welt äöüß"));
        assert!(!font.has_glyphs("\u{10FFFD}"));
        assert!(font.line_metrics(13.0).is_some());
    }
}
