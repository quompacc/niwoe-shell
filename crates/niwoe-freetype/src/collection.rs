//! Font collections (`.ttc`): many faces in one file. A single face is
//! lifted out as a file of its own, so that nobody else needs to know
//! about collections, and not 13 MB stay in memory for each cut of Inter.

use crate::fontconfig::MAX_FONT_BYTES;

const HEADER: usize = 12;
const RECORD: usize = 16;

fn u32_at(bytes: &[u8], at: usize) -> Option<usize> {
    let four = bytes.get(at..at.checked_add(4)?)?;
    Some(u32::from_be_bytes(four.try_into().ok()?) as usize)
}

/// Face `index` of a collection as a font file; any other file as it is.
/// `None` when there is no such face or a table lies outside the file.
pub(crate) fn single(bytes: Vec<u8>, index: usize) -> Option<Vec<u8>> {
    if !bytes.starts_with(b"ttcf") {
        return Some(bytes);
    }
    if index >= u32_at(&bytes, 8)? {
        return None;
    }
    let face = u32_at(&bytes, HEADER + 4 * index)?;
    let header = bytes.get(face..face.checked_add(HEADER)?)?;
    let tables = usize::from(u16::from_be_bytes([header[4], header[5]]));
    let first = face + HEADER;
    let records = bytes.get(first..first.checked_add(tables * RECORD)?)?;
    let mut out = [header, records].concat();
    for (i, record) in records.as_chunks::<RECORD>().0.iter().enumerate() {
        let (from, length) = (u32_at(record, 8)?, u32_at(record, 12)?);
        let table = bytes.get(from..from.checked_add(length)?)?;
        // Tables may overlap; the sum must still stay a sane file.
        if (out.len() + length) as u64 > MAX_FONT_BYTES {
            return None;
        }
        let place = HEADER + i * RECORD + 8;
        let at = u32::try_from(out.len()).ok()?;
        out[place..place + 4].copy_from_slice(&at.to_be_bytes());
        out.extend_from_slice(table);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Font;

    const PLAIN: &[u8] = niwoe_tokens::font::ADWAITA_SANS_REGULAR;

    /// A collection of an empty face and the built-in one.
    fn collection() -> Vec<u8> {
        let start = 20 + HEADER;
        let mut all = b"ttcf\x00\x01\x00\x00\x00\x00\x00\x02".to_vec();
        all.extend_from_slice(&20u32.to_be_bytes());
        all.extend_from_slice(&(start as u32).to_be_bytes());
        all.extend_from_slice(&[0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mut face = PLAIN.to_vec();
        for i in 0..usize::from(u16::from_be_bytes([PLAIN[4], PLAIN[5]])) {
            let place = HEADER + i * RECORD + 8;
            let moved = (u32_at(PLAIN, place).unwrap() + start) as u32;
            face[place..place + 4].copy_from_slice(&moved.to_be_bytes());
        }
        all.extend_from_slice(&face);
        all
    }

    #[test]
    fn a_plain_font_stays_as_it_is() {
        assert_eq!(single(PLAIN.to_vec(), 3).as_deref(), Some(PLAIN));
    }

    #[test]
    fn a_face_is_lifted_out_of_a_collection() {
        let mut lifted = Font::from_bytes(single(collection(), 1).unwrap()).expect("opens");
        let mut plain = Font::from_static_bytes(PLAIN).unwrap();
        assert_eq!(
            lifted.measure_text("Größe", 40.0),
            plain.measure_text("Größe", 40.0)
        );
        assert!(single(collection(), 2).is_none());
    }

    #[test]
    fn a_broken_collection_is_no_font() {
        let whole = collection();
        for end in [4, 11, 16, 30, 40, 200, whole.len() - PLAIN.len() / 2] {
            assert!(single(whole[..end].to_vec(), 1).is_none(), "{end}");
        }
        let mut far = whole;
        far[16..20].copy_from_slice(&u32::MAX.to_be_bytes());
        assert!(single(far, 1).is_none());
    }
}
