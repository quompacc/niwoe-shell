use super::*;

/// Two pages: one upright, one cut and turned by a right angle.
pub fn sample() -> Vec<u8> {
    let first = "BT /F1 24 Tf 72 740 Td (Montageanleitung) Tj /F2 12 Tf 0 -40 Td \
(Den ersten Halter an die Wand legen und ausrichten.) Tj 0 -18 Td (Zwischen zwei \
Haltern h\\366chstens 60 cm Abstand lassen, bei) Tj 0 -18 Td (schweren B\\366den \
45 cm.) Tj ET 0.8 0.85 0.95 rg 72 400 450 180 re f";
    let second = "BT /F2 14 Tf 60 500 Td (Seite zwei, um 90 Grad gedreht) Tj ET";
    let fonts = "/Resources << /Font << /F1 7 0 R /F2 8 0 R >> >>";
    let font = "/Type /Font /Subtype /Type1 /Encoding /WinAnsiEncoding /BaseFont";
    let stream = |s: &str| format!("<< /Length {} >>\nstream\n{s}\nendstream", s.len());
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R 5 0 R] /Count 2 >>".to_owned(),
        format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Contents 4 0 R {fonts} >>"),
        stream(first),
        format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] \
/CropBox [40 40 555 802] /Rotate 90 /Contents 6 0 R {fonts} >>"
        ),
        stream(second),
        format!("<< {font} /Helvetica-Bold >>"),
        format!("<< {font} /Helvetica >>"),
    ];
    let mut out = "%PDF-1.4\n".to_owned();
    let mut table = "xref\n0 9\n0000000000 65535 f \n".to_owned();
    for (i, object) in objects.iter().enumerate() {
        table += &format!("{:010} 00000 n \n", out.len());
        out += &format!("{} 0 obj\n{object}\nendobj\n", i + 1);
    }
    let start = out.len();
    out += &format!("{table}trailer << /Size 9 /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n");
    out.into_bytes()
}

pub fn on_disk(name: &str, bytes: &[u8]) -> std::path::PathBuf {
    let name = format!("niwoe-preview-{}-{name}", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

/// The package depends on both; a machine that only builds may lack them,
/// or forbid sandboxes.
pub fn can_read(path: &Path) -> bool {
    let sandbox = boxed(path, "true", 5, MEMORY).unwrap().status();
    let tool = boxed(path, "pdfinfo", 5, MEMORY)
        .unwrap()
        .arg("-v")
        .output();
    sandbox.is_ok_and(|s| s.success()) && tool.is_ok_and(|o| o.status.success())
}

#[test]
fn sizes_are_those_one_sees() {
    let said = "Pages:           2\nPage    1 size:  595.276 x 841.89 pts (A4)\n\
Page    1 rot:   0\nPage    2 size:  515 x 762 pts\nPage    2 rot:   90\n\
Page    3 size:  nan x 0 pts\nFile size:       1302 bytes\n";
    let want = [(595.276, 841.89), (762.0, 515.0), (595.0, 842.0)];
    assert_eq!(read_sizes(said), want);
}

#[test]
fn a_word_has_its_place_and_no_escapes() {
    let line = r#"<word xMin="1.5" yMin="2" xMax="3" yMax="4">A&amp;B&lt;&amp;lt;</word>"#;
    let (word, said) = word(line).unwrap();
    assert_eq!((word.x, word.y, word.right, word.low), (1.5, 2.0, 3.0, 4.0));
    assert_eq!(said, "A&B<&lt;");
    assert!(super::word(r#"<word xMin="NaN" yMin="2" xMax="3" yMax="4">a</word>"#).is_none());
}

#[test]
fn only_whole_pictures_of_a_sane_size_are_taken() {
    let mut good = b"P6\n2 1\n255\n".to_vec();
    good.extend([255, 0, 0, 0, 0, 255]);
    let image = picture(&mut good.as_slice()).unwrap();
    assert_eq!(image.data(), [255, 0, 0, 255, 0, 0, 255, 255]);
    assert!(picture(&mut &good[..good.len() - 1]).is_none());
    assert!(picture(&mut b"P6\n99999 99999\n255\n".as_slice()).is_none());
    assert!(picture(&mut b"garbage".as_slice()).is_none());
}

#[test]
fn a_document_is_read_in_its_sandbox() {
    let path = on_disk("lesen.pdf", &sample());
    assert!(is(&path));
    if can_read(&path) {
        let opened = open(&path).unwrap();
        assert_eq!(opened.sizes, [(595.0, 842.0), (762.0, 515.0)]);
        let image = draw(&path, 1, 2.0).unwrap();
        assert_eq!((image.width(), image.height()), (1524, 1030));
        let mut pages = Vec::new();
        texts(&path, |first, more| {
            assert_eq!(first, pages.len());
            pages.extend(more);
            true
        });
        assert_eq!(pages.len(), 2);
        assert!(pages[0]
            .plain
            .contains("höchstens 60 cm Abstand lassen, bei schweren"));
        assert!(pages[1].plain.starts_with("Seite zwei"));
        // Nothing of the user is in there.
        let mut look = boxed(&path, "ls", 5, MEMORY).unwrap();
        let there = look.arg("/").output().unwrap().stdout;
        let there = String::from_utf8(there).unwrap();
        for hidden in ["home", "root", "run", "proc"] {
            assert!(!there.lines().any(|l| l == hidden), "{there}");
        }
    }
    std::fs::remove_file(path).unwrap();
}

#[test]
fn a_damaged_document_says_so() {
    let path = on_disk("kaputt.pdf", b"%PDF-1.4\nnichts weiter");
    if can_read(&path) {
        let said = open(&path).unwrap_err();
        // Another test may have set the language.
        assert!(said.contains("damaged") || said.contains("beschädigt"));
    }
    std::fs::remove_file(path).unwrap();
}
