//! The pictures of contacts. Some providers put one into the contact, some
//! (iCloud) only say where it is. Kept is a small one of our own making.

use calcard::vcard::{VCardParameterName, VCardParameterValue, VCardProperty, VCardValue};
use calcard::{Entry, Parser};
use niwoe_scene::picture::{decode, jpeg, square};

/// Enough for the open card on a screen with everything twice as large.
const SIDE: u32 = 192;
const ADDRESS: usize = 4000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Face {
    Here(Vec<u8>),
    At {
        address: String,
        cut: Option<String>,
    },
}

/// What a contact says about its picture; one inside comes out small.
pub fn of(raw: &str) -> Option<Face> {
    let Entry::VCard(card) = Parser::new(raw).entry() else {
        return None;
    };
    let entry = card.property(&VCardProperty::Photo)?;
    let mut all = entry.params.iter();
    let cut = all.find_map(|p| match (&p.name, &p.value) {
        (VCardParameterName::Other(name), VCardParameterValue::Text(cut))
            if name.eq_ignore_ascii_case("X-ABCROP-RECTANGLE") =>
        {
            Some(cut.clone())
        }
        _ => None,
    });
    match entry.values.first()? {
        VCardValue::Binary(data) => small(&data.data, cut.as_deref()).map(Face::Here),
        VCardValue::Text(at) if at.len() < ADDRESS && at.starts_with("https://") => {
            let address = at.trim().to_owned();
            Some(Face::At { address, cut })
        }
        _ => None,
    }
}

/// The part Apple shows, or else the middle, as a small JPEG.
pub fn small(data: &[u8], cut: Option<&str>) -> Option<Vec<u8>> {
    let mut image = decode(data)?;
    let part = cut.and_then(|c| part(c, image.width(), image.height()));
    if let Some([x, y, w, h]) = part {
        image = image.crop_imm(x, y, w, h);
    }
    jpeg(&square(&image, SIDE))
}

/// "ABClipRect_1&60&179&181&181&…": left, up from the bottom, width, height.
fn part(cut: &str, width: u32, height: u32) -> Option<[u32; 4]> {
    let mut all = cut.split('&').skip(1).map(|n| n.parse::<u32>().ok());
    let mut next = || all.next().flatten();
    let (x, up, w, h) = (next()?, next()?, next()?, next()?);
    let y = height.checked_sub(up.checked_add(h)?)?;
    (w > 0 && h > 0 && x.checked_add(w)? <= width).then_some([x, y, w, h])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(line: &str) -> Option<Face> {
        of(&format!(
            "BEGIN:VCARD\r\nVERSION:3.0\r\nFN:A\r\n{line}\r\nEND:VCARD\r\n"
        ))
    }

    #[test]
    fn icloud_says_where_it_is() {
        let at = "https://gateway.icloud.com/contacts/1/ck/card/a,b;c=";
        let cut = "ABClipRect_1&60&179&181&181&qZ54yqewvBZj2mycxrnqsA==";
        let whole = card(&format!(
            "PHOTO;X-ABCROP-RECTANGLE={cut};TYPE=JPEG;VALUE=uri:{at}"
        ));
        let (address, cut) = (at.to_owned(), Some(cut.to_owned()));
        assert_eq!(whole, Some(Face::At { address, cut }));
        assert_eq!(card("PHOTO;VALUE=uri:http://a.example/x"), None);
        assert_eq!(card("PHOTO;VALUE=uri:file:///etc/passwd"), None);
        assert_eq!(card("PHOTO;ENCODING=b;TYPE=JPEG:AAAA"), None);
        assert_eq!(card("NOTE:x"), None);
    }

    #[test]
    fn the_part_counts_from_the_bottom() {
        assert_eq!(part("r&10&20&30&40&x", 100, 100), Some([10, 40, 30, 40]));
        for bad in ["", "r&1", "r&10&70&30&40", "r&80&0&30&40", "r&0&0&0&0"] {
            assert_eq!(part(bad, 100, 100), None, "{bad}");
        }
    }

    #[test]
    fn one_inside_comes_out_small() {
        // Red, 2 by 2.
        let png = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAACAQMAAABIeJ9nAAAAIGNIUk0AAHomAACAhAAA+gAAAIDoAAB1MAAA6mAAADqYAAAXcJy6UTwAAAADUExURf8AABniCTcAAAAHdElNRQfqDB8SHR01SU9XAAAAJXRFWHRkYXRlOmNyZWF0ZQAyMDI2LTEyLTMxVDE4OjI5OjI5KzAwOjAwJoQpbgAAACV0RVh0ZGF0ZTptb2RpZnkAMjAyNi0xMi0zMVQxODoyOToyOSswMDowMFfZkdIAAAAodEVYdGRhdGU6dGltZXN0YW1wADIwMjYtMTItMzFUMTg6Mjk6MjkrMDA6MDAAzLANAAAADElEQVQI12NgYGAAAAAEAAEnNCcKAAAAAElFTkSuQmCC";
        for line in [
            format!("PHOTO;ENCODING=b;TYPE=PNG:{png}"),
            format!("PHOTO:data:image/png;base64,{png}"),
        ] {
            let Some(Face::Here(jpeg)) = card(&line) else {
                panic!("{line}");
            };
            assert_eq!(decode(&jpeg).unwrap().width(), 2);
        }
    }
}
