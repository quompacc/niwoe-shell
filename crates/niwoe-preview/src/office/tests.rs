use super::*;
use crate::mark::Run;

fn parts(all: &[(&str, &str)]) -> Parts {
    let own = |(name, text): &(&str, &str)| (name.to_string(), text.to_string());
    all.iter().map(own).collect()
}

pub const DOCUMENT: &str = r#"<?xml version="1.0"?><w:document xmlns:w="w"><w:body>
<w:p><w:pPr><w:pStyle w:val="Titel"/></w:pPr><w:r><w:t>Mietvertrag</w:t></w:r></w:p>
<w:p><w:pPr><w:pStyle w:val="berschrift1"/></w:pPr><w:r><w:t>Räume</w:t></w:r></w:p>
<w:p><w:r><w:t xml:space="preserve">Die Wohnung hat </w:t></w:r><w:r><w:rPr><w:b/></w:rPr><w:t>drei Zimmer</w:t></w:r>
<w:del><w:r><w:delText>, zwei Bäder</w:delText></w:r></w:del><w:ins><w:r><w:t> und ein Bad</w:t></w:r></w:ins>
<w:r><w:footnoteReference w:id="2"/></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Miete</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>kalt</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="1"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>warm</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="1"/></w:numPr></w:pPr><w:r><w:t>Kaution</w:t></w:r></w:p>
<w:p><w:pPr><w:numPr><w:ilvl w:val="0"/><w:numId w:val="2"/></w:numPr></w:pPr><w:r><w:t>Schlüssel</w:t></w:r></w:p>
<w:tbl><w:tblPr><w:tblLook w:val="0000"/></w:tblPr>
<w:tr><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Monat</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:rPr><w:b/></w:rPr><w:t>Betrag</w:t></w:r></w:p></w:tc></w:tr>
<w:tr><w:tc><w:tcPr><w:gridSpan w:val="2"/></w:tcPr><w:p><w:r><w:t>Januar</w:t></w:r></w:p><w:p><w:r><w:t>2027</w:t></w:r></w:p></w:tc></w:tr></w:tbl>
<w:p><w:hyperlink r:id="r1"><w:r><w:t>Hausordnung</w:t></w:r></w:hyperlink><w:hyperlink r:id="r3"><w:r><w:t> böse</w:t></w:r></w:hyperlink></w:p>
<w:p><w:r><w:drawing><wp:extent cx="952500" cy="476250"/><a:blip r:embed="r2"/></w:drawing></w:r></w:p>
<w:sectPr/></w:body></w:document>"#;

fn word_file() -> Parts {
    parts(&[
        ("word/document.xml", DOCUMENT),
        (
            "word/styles.xml",
            r#"<w:styles><w:style w:styleId="Titel"><w:name w:val="Title"/></w:style>
            <w:style w:styleId="Basis"><w:name w:val="x"/><w:pPr><w:outlineLvl w:val="0"/></w:pPr></w:style>
            <w:style w:styleId="berschrift1"><w:name w:val="heading 1"/><w:basedOn w:val="Basis"/></w:style></w:styles>"#,
        ),
        (
            "word/numbering.xml",
            r#"<w:numbering><w:abstractNum w:abstractNumId="7">
            <w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="decimal"/><w:lvlText w:val="§ %1"/></w:lvl>
            <w:lvl w:ilvl="1"><w:start w:val="1"/><w:numFmt w:val="lowerLetter"/><w:lvlText w:val="%1.%2)"/></w:lvl></w:abstractNum>
            <w:abstractNum w:abstractNumId="8"><w:lvl w:ilvl="0"><w:numFmt w:val="bullet"/><w:lvlText w:val="x"/></w:lvl></w:abstractNum>
            <w:num w:numId="1"><w:abstractNumId w:val="7"/></w:num><w:num w:numId="2"><w:abstractNumId w:val="8"/></w:num></w:numbering>"#,
        ),
        (
            "word/_rels/document.xml.rels",
            r#"<Relationships><Relationship Id="r1" Target="https://example.org/haus" TargetMode="External"/>
            <Relationship Id="r2" Target="media/bild1.png"/>
            <Relationship Id="r3" Target="file:///etc/passwd" TargetMode="External"/></Relationships>"#,
        ),
        (
            "word/footnotes.xml",
            r#"<w:footnotes><w:footnote w:type="separator" w:id="-1"><w:p/></w:footnote>
            <w:footnote w:id="2"><w:p><w:r><w:t>Laut Grundriss.</w:t></w:r></w:p></w:footnote></w:footnotes>"#,
        ),
    ])
}

fn text_of_runs(runs: &Runs) -> String {
    runs.iter().map(|r| r.text.as_str()).collect()
}

/// Blocks as lines that are easy to compare.
fn told(blocks: &[Block], deep: usize, out: &mut Vec<String>) {
    let gap = " ".repeat(deep);
    for block in blocks {
        match block {
            Block::Head(level, runs) => out.push(format!("{gap}h{level} {}", text_of_runs(runs))),
            Block::Text(runs) => out.push(format!("{gap}{}", text_of_runs(runs))),
            Block::List(_, items) => {
                for item in items {
                    let label = item.label.as_deref().unwrap_or("•");
                    out.push(format!("{gap}{label}"));
                    told(&item.blocks, deep + 1, out);
                }
            }
            Block::Table(sides, rows) => {
                for row in rows {
                    let cells: Vec<String> = row.iter().map(text_of_runs).collect();
                    out.push(format!("{gap}|{}| {}", sides.len(), cells.join("|")));
                }
            }
            Block::Picture(name, _) => out.push(format!("{gap}[{name}]")),
            Block::Rule => out.push(format!("{gap}---")),
            other => out.push(format!("{other:?}")),
        }
    }
}

fn lines(paper: &Paper) -> Vec<String> {
    let mut out = Vec::new();
    told(&paper.text.blocks, 0, &mut out);
    out
}

#[test]
fn a_word_file_says_what_word_shows() {
    let paper = word::read(&word_file()).unwrap();
    assert_eq!(
        lines(&paper),
        [
            "h1 Mietvertrag",
            "h1 Räume",
            "Die Wohnung hat drei Zimmer und ein Bad[1]",
            "§ 1",
            " Miete",
            " 1.a)",
            "  kalt",
            " 1.b)",
            "  warm",
            "§ 2",
            " Kaution",
            "•",
            " Schlüssel",
            "|2| Monat|Betrag",
            "|2| Januar\n2027|",
            "Hausordnung böse",
            "[word/media/bild1.png]",
            "---",
            "[1]",
            " Laut Grundriss.",
        ]
    );
    assert_eq!(paper.text.links, ["https://example.org/haus"]);
    assert_eq!(paper.sizes["word/media/bild1.png"], (100.0, 50.0));
    let Block::Text(runs) = &paper.text.blocks[2] else {
        panic!()
    };
    assert_eq!(runs.iter().filter(|r| r.strong).count(), 1);
}

#[test]
fn broken_and_odd_word_files_do_no_harm() {
    assert!(word::read(&parts(&[])).is_none());
    assert!(word::read(&parts(&[("word/document.xml", "")])).is_none());
    // A table without an end, in itself, more often than is looked at.
    let deep = format!("<body>{}<p><r><t>x", "<tbl><tr><tc>".repeat(50));
    let paper = word::read(&parts(&[("word/document.xml", &deep)])).unwrap();
    assert!(paper.text.blocks.len() <= 1);
    let styles = r#"<style styleId="a"><basedOn val="b"/></style><style styleId="b"><basedOn val="a"/></style>"#;
    let text = r#"<body><p><pPr><pStyle val="a"/></pPr><r><t>da</t></r></p></body>"#;
    let round = parts(&[("word/document.xml", text), ("word/styles.xml", styles)]);
    assert_eq!(lines(&word::read(&round).unwrap()), ["da"]);
    // Cut off anywhere, it is still read.
    for end in (0..DOCUMENT.len()).step_by(37) {
        if DOCUMENT.is_char_boundary(end) {
            let mut file = word_file();
            file.insert("word/document.xml".into(), DOCUMENT[..end].into());
            word::read(&file);
        }
    }
}

const SHEET: &str = r#"<worksheet><cols><col min="1" max="1" width="20"/><col min="3" max="3" hidden="1"/></cols><sheetData>
<row r="1"><c r="A1" t="s" s="1"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row>
<row r="3"><c r="A3" s="2"><v>46382</v></c><c r="B3" s="3"><v>1234.5</v></c><c r="D3" t="b"><v>1</v></c></row>
<row r="4" hidden="1"><c r="A4"><v>7</v></c></row>
<row><c><f>SUM(B3)</f></c><c t="inlineStr"><is><t>frei</t></is></c><c t="e"><v>#DIV/0!</v></c></row>
</sheetData></worksheet>"#;

pub fn excel_file() -> Parts {
    parts(&[
        (
            "xl/workbook.xml",
            r#"<workbook><sheets><sheet name="Kosten &amp; Miete" r:id="a"/><sheet name="geheim" state="hidden" r:id="a"/>
            <sheet name="Leer" r:id="b"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships><Relationship Id="a" Target="worksheets/sheet1.xml"/><Relationship Id="b" Target="/xl/worksheets/sheet2.xml"/></Relationships>"#,
        ),
        ("xl/worksheets/sheet1.xml", SHEET),
        ("xl/worksheets/sheet2.xml", "<worksheet><sheetData/></worksheet>"),
        (
            "xl/sharedStrings.xml",
            "<sst><si><t>Datum</t></si><si><r><t>Bet</t></r><r><t>rag</t></r><rPh><t>x</t></rPh></si></sst>",
        ),
        (
            "xl/styles.xml",
            r##"<styleSheet><numFmts><numFmt numFmtId="164" formatCode="#,##0.00\ &quot;€&quot;"/></numFmts>
            <fonts><font/><font><b/></font></fonts><cellStyleXfs><xf numFmtId="9"/></cellStyleXfs>
            <cellXfs><xf numFmtId="0"/><xf fontId="1"/><xf numFmtId="14"/><xf numFmtId="164"/></cellXfs></styleSheet>"##,
        ),
    ])
}

fn row(sheet: &crate::book::Sheet, number: u32) -> Vec<String> {
    let row = sheet.row(number);
    row.map_or_else(Vec::new, |r| {
        let cells = r.cells.iter();
        cells
            .map(|c| format!("{}{}", crate::book::letters(c.column), c.text))
            .collect()
    })
}

#[test]
fn an_excel_file_shows_its_values_as_excel_does() {
    let book = excel::read(&excel_file()).unwrap();
    let names: Vec<_> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Kosten & Miete", "Leer"]);
    let sheet = &book.sheets[0];
    assert_eq!(row(sheet, 0), ["ADatum", "BBetrag"]);
    assert!(sheet.row(0).unwrap().cells[0].strong);
    assert_eq!(row(sheet, 2), ["A26.12.2026", "B1.234,50 €", "DWAHR"]);
    assert!(sheet.row(2).unwrap().cells[1].right);
    assert!(sheet.row(3).is_none(), "a hidden row");
    assert_eq!(row(sheet, 4), ["A=SUM(B3)", "Bfrei", "C#DIV/0!"]);
    assert_eq!(sheet.extent(), (4, 5));
    assert_eq!(sheet.lines(), 4);
    assert!(!book.cut);
    assert!(excel::read(&parts(&[("xl/workbook.xml", "<workbook/>")])).is_none());
}

const ODT: &str = r#"<office:document-content><office:automatic-styles>
<style:style style:name="T1" style:family="text"><style:text-properties fo:font-weight="bold"/></style:style>
<text:list-style style:name="L1"><text:list-level-style-number text:level="1" style:num-suffix="." style:num-format="1"/>
<text:list-level-style-number text:level="2" style:num-suffix=")" style:num-format="a"/></text:list-style></office:automatic-styles>
<office:body><office:text><text:tracked-changes><text:p>weg</text:p></text:tracked-changes>
<text:p text:style-name="Title">Ausflug</text:p><text:h text:outline-level="2">Weg</text:h>
<text:p>Um<text:s text:c="2"/><text:span text:style-name="T1">neun</text:span> Uhr<text:note><text:note-citation>1</text:note-citation><text:note-body><text:p>Pünktlich.</text:p></text:note-body></text:note></text:p>
<text:list text:style-name="L1"><text:list-item><text:p>Bus</text:p><text:p>Linie 4</text:p><text:list><text:list-item><text:p>hin</text:p></text:list-item><text:list-item><text:p>zurück</text:p></text:list-item></text:list></text:list-item><text:list-item><text:p>Bahn</text:p></text:list-item></text:list>
<text:p><draw:frame svg:width="2.54cm" svg:height="1in"><draw:image xlink:href="Pictures/a.png"/><draw:image xlink:href="Pictures/a.svg"/></draw:frame></text:p>
<table:table><table:table-row><table:table-cell><text:p>a</text:p></table:table-cell><table:table-cell><text:p>b</text:p></table:table-cell></table:table-row></table:table>
</office:text></office:body></office:document-content>"#;

#[test]
fn a_text_of_libreoffice_is_read_as_well() {
    let paper = odf::text(&parts(&[("content.xml", ODT)])).unwrap();
    assert_eq!(
        lines(&paper),
        [
            "h1 Ausflug",
            "h2 Weg",
            "Um\u{a0}\u{a0}neun Uhr[1]",
            "1.",
            " Bus",
            " Linie 4",
            " a)",
            "  hin",
            " b)",
            "  zurück",
            "2.",
            " Bahn",
            "[Pictures/a.png]",
            "|2| ",
            "|2| a|b",
            "---",
            "[1]",
            " Pünktlich.",
        ]
    );
    assert_eq!(paper.sizes["Pictures/a.png"], (96.0, 96.0));
    for end in (0..ODT.len())
        .step_by(29)
        .filter(|e| ODT.is_char_boundary(*e))
    {
        odf::text(&parts(&[("content.xml", &ODT[..end])]));
    }
}

#[test]
fn a_table_of_libreoffice_repeats_cells_and_rows() {
    let xml = r#"<office:body><office:spreadsheet><table:table table:name="Plan">
        <table:table-column table:number-columns-repeated="16384"/>
        <table:table-row><table:table-cell office:value-type="string"><text:p>eins</text:p><text:p>zwei</text:p></table:table-cell>
        <table:table-cell table:number-columns-repeated="2" office:value-type="float" office:value="3"><text:p>3,00</text:p></table:table-cell>
        <table:table-cell table:number-columns-repeated="16381"/></table:table-row>
        <table:table-row table:number-rows-repeated="3"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
        <table:table-row table:number-rows-repeated="2"><table:table-cell/><table:table-cell><text:p>x</text:p><office:annotation><text:p>Notiz</text:p></office:annotation></table:table-cell></table:table-row>
        <table:table-row table:number-rows-repeated="1048570"><table:table-cell table:number-columns-repeated="16384"/></table:table-row>
        </table:table></office:spreadsheet></office:body>"#;
    let book = odf_table::read(&parts(&[("content.xml", xml)])).unwrap();
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "Plan");
    assert_eq!(row(sheet, 0), ["Aeins\nzwei", "B3,00", "C3,00"]);
    assert_eq!(row(sheet, 4), ["Bx"]);
    assert_eq!(row(sheet, 5), ["Bx"]);
    assert_eq!(sheet.extent(), (3, 6));
}

#[test]
fn points_out_of_order_become_lists_in_lists() {
    let point = |level, text: &str| Point {
        level,
        label: None,
        blocks: vec![Block::Text(vec![Run {
            text: text.into(),
            ..Run::default()
        }])],
    };
    let list = nested(vec![
        point(2, "a"),
        point(0, "b"),
        point(3, "c"),
        point(1, "d"),
        point(0, "e"),
    ]);
    let mut out = Vec::new();
    told(&[list], 0, &mut out);
    let texts: Vec<_> = out.iter().filter(|l| !l.contains('•')).collect();
    assert_eq!(texts, [" a", " b", "  c", "  d", " e"]);
}

#[test]
fn parts_lead_only_within_the_file() {
    assert_eq!(within("word", "media/a.png"), "word/media/a.png");
    assert_eq!(within("word", "../x/a.png"), "x/a.png");
    assert_eq!(within("word", "/xl/a.xml"), "xl/a.xml");
    assert_eq!(within("word", "../../../etc/passwd"), "etc/passwd");
}

/// A real file, only where 7-Zip and bubblewrap are installed and may run.
pub fn packed(name: &str, parts: &Parts) -> Option<std::path::PathBuf> {
    let dir = std::env::temp_dir().join(format!("niwoe-office-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for (part, text) in parts {
        let file = dir.join("in").join(part);
        std::fs::create_dir_all(file.parent()?).ok()?;
        std::fs::write(file, text).ok()?;
    }
    let file = dir.join(name);
    let made = std::process::Command::new("7z")
        .args(["a", "-tzip", "-bd"])
        .arg(&file)
        .arg(".")
        .current_dir(dir.join("in"))
        .output();
    let ran = |s: std::io::Result<std::process::ExitStatus>| s.is_ok_and(|s| s.success());
    let sandbox = boxed(&file, "true", 5, MEMORY)?.status();
    if made.is_ok_and(|m| m.status.success()) && ran(sandbox) {
        return Some(file);
    }
    eprintln!("left out: 7z or bwrap is missing here");
    let _ = std::fs::remove_dir_all(&dir);
    None
}

pub fn word_on_disk() -> Option<std::path::PathBuf> {
    packed("Mietvertrag.docx", &word_file())
}

#[test]
fn real_files_are_unpacked_in_the_sandbox() {
    let Some(file) = packed("Vertrag.docx", &word_file()) else {
        return;
    };
    let What::Paper(paper) = open(&file).unwrap().what else {
        panic!()
    };
    assert_eq!(lines(&paper)[0], "h1 Mietvertrag");
    let table = packed("Kosten.xlsx", &excel_file()).unwrap();
    assert!(matches!(open(&table).unwrap().what, What::Book(_)));
    // Neither what is no ZIP nor one that holds something else.
    let odd = file.with_file_name("Text.docx");
    std::fs::write(&odd, "kein Archiv").unwrap();
    assert!(open(&odd).is_err());
    std::fs::copy(&table, &odd).unwrap();
    assert!(open(&odd).is_err());
    for file in [file, table] {
        std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
