//! XLSX (ECMA-376): ilk sayfanın hücreleri okunur, tek sayfalık tablo yazılır. Formülün saklanan sonucu okunur.

use crate::xml::{self, escape, Node};
use crate::{zip, Error};
use std::fmt::Write;

#[derive(Clone, Debug, PartialEq)]
pub enum Cell {
    Text(String),
    /// değer ve ekranda gösterilecek ondalık basamak
    Number(f64, usize),
    Empty,
}
impl Cell {
    pub fn text(&self) -> String {
        match self {
            Cell::Text(s) => s.clone(),
            Cell::Number(v, _) => v.to_string(),
            Cell::Empty => String::new(),
        }
    }
}

pub fn is_xlsx(b: &[u8]) -> bool {
    zip::is_zip(b) && zip::names(b).is_ok_and(|n| n.iter().any(|n| n == "xl/workbook.xml"))
}

/// Excel'in sınırları; bozuk dosyadaki uçuk hücre adresi belleği doldurmasın.
const ROWS: usize = 1 << 20;
const COLUMNS: usize = 1 << 14;

pub fn read(b: &[u8]) -> Result<Vec<Vec<Cell>>, Error> {
    let names = zip::names(b)?;
    let part = |n: &str| xml::parse(&zip::read(b, n)?);
    let shared: Vec<String> = match names.iter().find(|n| n.eq_ignore_ascii_case("xl/sharedStrings.xml")) {
        Some(n) => part(n)?.all("si").map(rich).collect(),
        None => vec![],
    };
    // ilk sayfanın dosyası, çalışma kitabının sırasıyla
    let book = part("xl/workbook.xml")?;
    let id = book.child("sheets").and_then(|s| s.child("sheet")).and_then(|s| s.attr("id"));
    let links = part("xl/_rels/workbook.xml.rels")?;
    let target = links.all("Relationship").find(|r| r.attr("Id") == id).and_then(|r| r.attr("Target")).ok_or(Error::Broken)?;
    let path = match target.strip_prefix('/') {
        Some(t) => t.to_owned(),
        None => format!("xl/{target}"),
    };
    let sheet = part(&path)?;
    let mut out: Vec<Vec<Cell>> = vec![];
    for (k, row) in sheet.child("sheetData").into_iter().flat_map(|d| d.all("row")).enumerate() {
        let r = row.attr("r").and_then(|r| r.parse::<usize>().ok()).map_or(k.max(out.len()), |r| r.max(1) - 1);
        if r >= ROWS {
            return Err(Error::Broken);
        }
        out.resize(out.len().max(r + 1), vec![]);
        for c in row.all("c") {
            let at = c.attr("r").and_then(column).unwrap_or(out[r].len());
            if at >= COLUMNS {
                return Err(Error::Broken);
            }
            let v = c.value("v").unwrap_or("");
            let cell = match c.attr("t") {
                Some("s") => v.parse::<usize>().ok().and_then(|k| shared.get(k)).map_or(Cell::Empty, |s| Cell::Text(s.clone())),
                Some("inlineStr") => c.child("is").map_or(Cell::Empty, |i| Cell::Text(rich(i))),
                Some("str" | "b" | "e") => Cell::Text(v.to_owned()),
                _ => v.parse().map_or(Cell::Empty, |v| Cell::Number(v, 3)),
            };
            let n = out[r].len().max(at + 1);
            out[r].resize(n, Cell::Empty);
            out[r][at] = cell;
        }
    }
    Ok(out)
}

/// Biçimli yazının parçaları birleştirilir; okunuş (rPh) atılır.
fn rich(n: &Node) -> String {
    let own = n.child("t").map_or("", |t| &t.text[..]);
    n.all("r").filter_map(|r| r.child("t")).fold(own.to_owned(), |s, t| s + &t.text)
}
/// "AB12" → 27
fn column(r: &str) -> Option<usize> {
    let letters = r.bytes().take_while(u8::is_ascii_alphabetic);
    letters.map(|b| (b.to_ascii_uppercase() - b'A') as usize + 1).try_fold(0usize, |n, d| n.checked_mul(26)?.checked_add(d))?.checked_sub(1)
}
fn letters(mut k: usize) -> String {
    let mut s = vec![];
    loop {
        s.insert(0, b'A' + (k % 26) as u8);
        if k < 26 {
            return String::from_utf8_lossy(&s).into_owned();
        }
        k = k / 26 - 1;
    }
}

/// En çok ondalık basamak; her biri bir hücre biçimidir.
const DECIMALS: usize = 12;

/// Tek sayfa; `head` satır sayısı kalın yazılır.
pub fn write(sheet: &str, head: usize, rows: &[Vec<Cell>]) -> Vec<u8> {
    // sayfa adında yasak karakterler ve 31 harf sınırı
    let title: String = sheet.chars().map(|c| if "[]:*?/\\".contains(c) { '_' } else { c }).take(31).collect();
    let width = |k: usize| rows.iter().filter_map(|r| r.get(k)).map(|c| c.text().chars().count()).max().unwrap_or(0).clamp(8, 60) + 2;
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
    if columns > 0 {
        s += "<cols>";
        for k in 0..columns {
            let _ = write!(s, "<col min=\"{0}\" max=\"{0}\" width=\"{1}\" customWidth=\"1\"/>", k + 1, width(k));
        }
        s += "</cols>";
    }
    s += "<sheetData>";
    for (r, row) in rows.iter().enumerate() {
        let _ = write!(s, "<row r=\"{}\">", r + 1);
        for (k, c) in row.iter().enumerate() {
            let at = format!("{}{}", letters(k), r + 1);
            let _ = match c {
                Cell::Empty => Ok(()),
                Cell::Number(v, d) if v.is_finite() => write!(s, "<c r=\"{at}\" s=\"{}\"><v>{v}</v></c>", 2 + d.min(&DECIMALS)),
                c => {
                    let bold = usize::from(r < head);
                    write!(s, "<c r=\"{at}\" s=\"{bold}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escape(&c.text()))
                }
            };
        }
        s += "</row>";
    }
    s += "</sheetData></worksheet>";
    let mut styles = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\">");
    let _ = write!(styles, "<numFmts count=\"{}\">", DECIMALS + 1);
    for d in 0..=DECIMALS {
        let _ = write!(styles, "<numFmt numFmtId=\"{}\" formatCode=\"0{}{}\"/>", 164 + d, if d > 0 { "." } else { "" }, "0".repeat(d));
    }
    styles += "</numFmts><fonts count=\"2\"><font><sz val=\"11\"/><name val=\"Calibri\"/></font><font><b/><sz val=\"11\"/><name val=\"Calibri\"/></font></fonts>\
        <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill><fill><patternFill patternType=\"gray125\"/></fill></fills>\
        <borders count=\"1\"><border><left/><right/><top/><bottom/><diagonal/></border></borders>\
        <cellStyleXfs count=\"1\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\"/></cellStyleXfs>";
    let _ = write!(styles, "<cellXfs count=\"{}\"><xf numFmtId=\"0\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\"/><xf numFmtId=\"0\" fontId=\"1\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyFont=\"1\"/>", DECIMALS + 3);
    for d in 0..=DECIMALS {
        let _ =
            write!(styles, "<xf numFmtId=\"{}\" fontId=\"0\" fillId=\"0\" borderId=\"0\" xfId=\"0\" applyNumberFormat=\"1\"/>", 164 + d);
    }
    styles += "</cellXfs></styleSheet>";
    let types = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Default Extension=\"xml\" ContentType=\"application/xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml\"/></Types>";
    let rels = |items: &str| {
        format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\">{items}</Relationships>")
    };
    let link = |id: &str, kind: &str, to: &str| {
        format!("<Relationship Id=\"{id}\" Type=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships/{kind}\" Target=\"{to}\"/>")
    };
    let book = format!("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"http://schemas.openxmlformats.org/officeDocument/2006/relationships\"><sheets><sheet name=\"{}\" sheetId=\"1\" r:id=\"rId1\"/></sheets></workbook>", escape(if title.is_empty() { "Sayfa1" } else { &title }));
    zip::write(&[
        ("[Content_Types].xml", types.as_bytes()),
        ("_rels/.rels", rels(&link("rId1", "officeDocument", "xl/workbook.xml")).as_bytes()),
        ("xl/workbook.xml", book.as_bytes()),
        (
            "xl/_rels/workbook.xml.rels",
            rels(&(link("rId1", "worksheet", "worksheets/sheet1.xml") + &link("rId2", "styles", "styles.xml"))).as_bytes(),
        ),
        ("xl/styles.xml", styles.as_bytes()),
        ("xl/worksheets/sheet1.xml", s.as_bytes()),
    ])
}
