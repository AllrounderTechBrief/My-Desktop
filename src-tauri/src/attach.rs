use serde::Serialize;
use std::path::Path;

pub const TEXT_EXT: &[&str] = &["txt", "md", "csv"];
pub const IMG_EXT: &[&str] = &["png", "jpg", "jpeg", "webp"];
pub const DOC_EXT: &[&str] = &["docx", "pptx", "xlsx", "pdf"];
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;
const MAX_CHARS: usize = 200_000;

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Attached {
    pub path: String,
    pub name: String,
    pub size: u64,
    pub kind: String,
    pub text: String,
}

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase()
}

/// Reads an attachment without changing it. Images go through local Windows OCR.
pub fn read(path: &str) -> Result<Attached, String> {
    let p = Path::new(path);
    let e = ext(p);
    let kind = if TEXT_EXT.contains(&e.as_str()) {
        "text"
    } else if IMG_EXT.contains(&e.as_str()) {
        "image"
    } else if DOC_EXT.contains(&e.as_str()) {
        "document"
    } else {
        return Err(format!("Unsupported file type .{e}. Use TXT, MD, CSV, PDF, DOCX, XLSX, PPTX, PNG, JPG or WEBP."));
    };
    let meta = std::fs::metadata(p).map_err(|_| "File not found".to_string())?;
    if !meta.is_file() {
        return Err("Not a file".into());
    }
    if meta.len() > MAX_BYTES {
        return Err("File is larger than 20 MB".into());
    }
    let mut text = if kind == "text" {
        let b = std::fs::read(p).map_err(|e| e.to_string())?;
        String::from_utf8_lossy(&b).into_owned()
    } else if kind == "document" {
        let t = doc_text(p, &e)?;
        if t.trim().is_empty() {
            return Err(if e == "pdf" { "This PDF has no selectable text (it may be a scan). Take a screenshot and attach the image instead.".into() } else { "No text found in this file".into() });
        }
        t
    } else {
        ocr(path)?
    };
    if text.chars().count() > MAX_CHARS {
        text = text.chars().take(MAX_CHARS).collect();
    }
    Ok(Attached {
        path: path.into(),
        name: p.file_name().and_then(|n| n.to_str()).unwrap_or("file").into(),
        size: meta.len(),
        kind: kind.into(),
        text,
    })
}

#[cfg(windows)]
fn ocr(path: &str) -> Result<String, String> {
    use windows::core::HSTRING;
    use windows::Graphics::Imaging::{BitmapDecoder, BitmapPixelFormat, SoftwareBitmap};
    use windows::Media::Ocr::OcrEngine;
    use windows::Storage::{FileAccessMode, StorageFile};
    let run = || -> windows::core::Result<String> {
        let f = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))?.get()?;
        let s = f.OpenAsync(FileAccessMode::Read)?.get()?;
        let d = BitmapDecoder::CreateAsync(&s)?.get()?;
        let b = d.GetSoftwareBitmapAsync()?.get()?;
        let b = SoftwareBitmap::Convert(&b, BitmapPixelFormat::Bgra8)?;
        let e = OcrEngine::TryCreateFromUserProfileLanguages()?;
        let r = e.RecognizeAsync(&b)?.get()?;
        let lines = r.Lines()?;
        let mut out = Vec::new();
        for l in lines {
            out.push(l.Text()?.to_string());
        }
        Ok(out.join("\n"))
    };
    let t = run().map_err(|e| format!("OCR failed: {}", e.message()))?;
    if t.trim().is_empty() {
        return Err("No text found in this image".into());
    }
    Ok(t)
}

#[cfg(not(windows))]
fn ocr(_path: &str) -> Result<String, String> {
    Err("OCR needs Windows".into())
}

/// Saves a new .md/.txt file and verifies it by reading it back.
pub fn save(path: &str, text: &str) -> Result<u64, String> {
    let p = Path::new(path);
    if !["md", "txt"].contains(&ext(p).as_str()) {
        return Err("Save as .md or .txt".into());
    }
    std::fs::write(p, text).map_err(|e| e.to_string())?;
    let back = std::fs::read_to_string(p).map_err(|e| e.to_string())?;
    if back != text {
        return Err("Saved file did not verify".into());
    }
    Ok(back.len() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn read_text_keeps_original_and_rejects_bad() {
        let d = std::env::temp_dir().join(format!("mdh-att-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("a.md");
        std::fs::write(&f, "hello").unwrap();
        let a = read(f.to_str().unwrap()).unwrap();
        assert_eq!((a.text.as_str(), a.size, a.kind.as_str(), a.name.as_str()), ("hello", 5, "text", "a.md"));
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "hello");
        let x = d.join("b.exe");
        std::fs::write(&x, "x").unwrap();
        assert!(read(x.to_str().unwrap()).unwrap_err().contains("Unsupported"));
        assert!(read(d.join("none.txt").to_str().unwrap()).is_err());
        let o = d.join("out.md");
        assert_eq!(save(o.to_str().unwrap(), "res").unwrap(), 3);
        assert!(save(d.join("o.exe").to_str().unwrap(), "x").is_err());
        let _ = std::fs::remove_dir_all(d);
    }
}

// ---------- Office / PDF text (read-only, local) ----------
const ENTRY_MAX: u64 = 50 * 1024 * 1024;
const XLSX_ROWS: usize = 2000;

fn doc_text(p: &Path, e: &str) -> Result<String, String> {
    if e == "pdf" {
        let b = std::fs::read(p).map_err(|e| e.to_string())?;
        // pdf-extract can panic on unusual files; never let that crash the app.
        return std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(&b))
            .map_err(|_| "Could not read this PDF".to_string())?
            .map(|t| t.split('\n').map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string())
            .map_err(|_| "Could not read this PDF".to_string());
    }
    let f = std::fs::File::open(p).map_err(|e| e.to_string())?;
    let mut z = zip::ZipArchive::new(f).map_err(|_| "This file is damaged or not a real Office file".to_string())?;
    Ok(match e {
        "docx" => xml_text(&entry(&mut z, "word/document.xml").ok_or("No document text found")?, "w:t", "w:p", Some("w:tab")),
        "pptx" => {
            let mut slides: Vec<(u32, String)> = z.file_names().filter_map(|n| n.strip_prefix("ppt/slides/slide")?.strip_suffix(".xml")?.parse().ok().map(|i| (i, n.to_string()))).collect();
            slides.sort();
            slides.iter().filter_map(|(i, n)| Some(format!("Slide {i}\n{}", xml_text(&entry(&mut z, n)?, "a:t", "a:p", None).trim()))).collect::<Vec<_>>().join("\n\n")
        }
        "xlsx" => xlsx_text(&mut z),
        _ => String::new(),
    })
}

fn entry<R: std::io::Read + std::io::Seek>(z: &mut zip::ZipArchive<R>, name: &str) -> Option<String> {
    use std::io::Read;
    let f = z.by_name(name).ok()?;
    let mut s = String::new();
    f.take(ENTRY_MAX).read_to_string(&mut s).ok()?;
    Some(s)
}

/// Splits XML into (tag, text-before-next-tag) pieces. Tag excludes the angle brackets.
fn tags(xml: &str) -> impl Iterator<Item = (&str, &str)> {
    xml.split('<').skip(1).filter_map(|chunk| chunk.split_once('>'))
}
fn tag_name(t: &str) -> (&str, bool, bool) {
    let closing = t.starts_with('/');
    let t = t.trim_start_matches('/');
    let name = t.split(|c: char| c.is_whitespace() || c == '/').next().unwrap_or("");
    (name, closing, t.ends_with('/'))
}
fn attr<'a>(t: &'a str, k: &str) -> Option<&'a str> {
    let i = t.find(&format!(" {k}=\""))? + k.len() + 3;
    t[i..].split('"').next()
}
pub fn unescape(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(j) = tail.find(';').filter(|j| *j <= 10) else {
            out.push('&');
            rest = &tail[1..];
            continue;
        };
        let ent = &tail[1..j];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch {
            Some(c) => out.push(c),
            None => out.push_str(&tail[..=j]),
        }
        rest = &tail[j + 1..];
    }
    out.push_str(rest);
    out
}

/// Text inside `text_tag` elements; a newline after each closing `para_tag`.
pub fn xml_text(xml: &str, text_tag: &str, para_tag: &str, tab_tag: Option<&str>) -> String {
    let mut out = String::new();
    let mut inside = false;
    for (t, txt) in tags(xml) {
        let (name, closing, selfclose) = tag_name(t);
        if name == text_tag {
            inside = !closing && !selfclose;
        } else if closing && name == para_tag {
            out.push('\n');
        } else if Some(name) == tab_tag {
            out.push('\t');
        }
        if inside && !closing {
            out.push_str(&unescape(txt));
        }
    }
    out.lines().map(str::trim_end).collect::<Vec<_>>().join("\n").trim().to_string()
}

fn col_index(cell_ref: &str) -> usize {
    cell_ref.chars().take_while(|c| c.is_ascii_alphabetic()).fold(0, |a, c| a * 26 + (c.to_ascii_uppercase() as usize - 'A' as usize + 1)).saturating_sub(1)
}

fn xlsx_text<R: std::io::Read + std::io::Seek>(z: &mut zip::ZipArchive<R>) -> String {
    let mut shared: Vec<String> = vec![];
    if let Some(x) = entry(z, "xl/sharedStrings.xml") {
        let (mut cur, mut in_t) = (String::new(), false);
        for (t, txt) in tags(&x) {
            let (name, closing, selfclose) = tag_name(t);
            match name {
                "si" if closing => shared.push(std::mem::take(&mut cur)),
                "t" => in_t = !closing && !selfclose,
                _ => {}
            }
            if in_t && !closing {
                cur.push_str(&unescape(txt));
            }
        }
    }
    let names: Vec<String> = entry(z, "xl/workbook.xml").map(|x| tags(&x).filter(|(t, _)| tag_name(t).0 == "sheet").filter_map(|(t, _)| attr(t, "name").map(unescape)).collect()).unwrap_or_default();
    let mut sheets: Vec<(u32, String)> = z.file_names().filter_map(|n| n.strip_prefix("xl/worksheets/sheet")?.strip_suffix(".xml")?.parse().ok().map(|i| (i, n.to_string()))).collect();
    sheets.sort();
    let mut out = vec![];
    for (k, (_, n)) in sheets.iter().take(5).enumerate() {
        let Some(x) = entry(z, n) else { continue };
        let mut rows: Vec<String> = vec![];
        let (mut row, mut kind, mut col, mut val, mut in_v) = (Vec::<String>::new(), String::new(), 0usize, String::new(), false);
        for (t, txt) in tags(&x) {
            let (name, closing, selfclose) = tag_name(t);
            match name {
                "c" if !closing => {
                    kind = attr(t, "t").unwrap_or("").to_string();
                    col = attr(t, "r").map(col_index).unwrap_or(row.len());
                    val.clear();
                    if selfclose {
                        continue;
                    }
                }
                "c" => {
                    let v = if kind == "s" { val.trim().parse::<usize>().ok().and_then(|i| shared.get(i).cloned()).unwrap_or_default() } else { std::mem::take(&mut val) };
                    if col < 200 {
                        while row.len() < col {
                            row.push(String::new());
                        }
                        row.push(v);
                    }
                    val.clear();
                }
                "v" | "t" => in_v = !closing && !selfclose,
                "row" if closing => {
                    if row.iter().any(|c| !c.is_empty()) {
                        rows.push(row.join("\t"));
                    }
                    row.clear();
                    if rows.len() >= XLSX_ROWS {
                        break;
                    }
                }
                _ => {}
            }
            if in_v && !closing {
                val.push_str(&unescape(txt));
            }
        }
        let title = names.get(k).cloned().unwrap_or_else(|| format!("Sheet {}", k + 1));
        out.push(format!("[{title}]\n{}", rows.join("\n")));
    }
    out.join("\n\n")
}

#[cfg(test)]
mod doc_tests {
    use super::*;
    use std::io::Write;

    fn make_zip(path: &Path, files: &[(&str, &str)]) {
        let mut w = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
        for (n, c) in files {
            w.start_file(*n, zip::write::SimpleFileOptions::default()).unwrap();
            w.write_all(c.as_bytes()).unwrap();
        }
        w.finish().unwrap();
    }

    #[test]
    fn reads_docx_pptx_xlsx_pdf() {
        let d = tempfile::tempdir().unwrap();
        let docx = d.path().join("a.docx");
        make_zip(&docx, &[("word/document.xml", r#"<w:document><w:body><w:p><w:r><w:t>Hello</w:t></w:r><w:r><w:t xml:space="preserve"> world &amp; co</w:t></w:r></w:p><w:tbl/><w:p><w:r><w:t>Line</w:t><w:tab/><w:t>two</w:t></w:r></w:p></w:body></w:document>"#)]);
        assert_eq!(read(docx.to_str().unwrap()).unwrap().text, "Hello world & co\nLine\ttwo");

        let pptx = d.path().join("b.pptx");
        make_zip(&pptx, &[("ppt/slides/slide10.xml", "<p:sld><a:p><a:r><a:t>Ten</a:t></a:r></a:p></p:sld>"), ("ppt/slides/slide2.xml", "<p:sld><a:p><a:r><a:t>Two &lt;b&gt;</a:t></a:r></a:p></p:sld>")]);
        assert_eq!(read(pptx.to_str().unwrap()).unwrap().text, "Slide 2\nTwo <b>\n\nSlide 10\nTen");

        let xlsx = d.path().join("c.xlsx");
        make_zip(&xlsx, &[
            ("xl/workbook.xml", r#"<workbook><sheets><sheet name="Q1 &amp; Q2" sheetId="1"/></sheets></workbook>"#),
            ("xl/sharedStrings.xml", "<sst><si><t>Item</t></si><si><r><t>Am</t></r><r><t>ount</t></r></si><si><t>Rent</t></si></sst>"),
            ("xl/worksheets/sheet1.xml", r#"<worksheet><sheetData><row r="1"><c r="A1" t="s"><v>0</v></c><c r="B1" t="s"><v>1</v></c></row><row r="2"><c r="A2" t="s"><v>2</v></c><c r="C2"><v>950.5</v></c></row><row r="3"><c r="A3" t="inlineStr"><is><t>Note</t></is></c></row></sheetData></worksheet>"#),
        ]);
        assert_eq!(read(xlsx.to_str().unwrap()).unwrap().text, "[Q1 & Q2]\nItem\tAmount\nRent\t\t950.5\nNote");

        let pdf = d.path().join("d.pdf");
        std::fs::write(&pdf, include_bytes!("../testdata/hello.pdf")).unwrap();
        let t = read(pdf.to_str().unwrap()).unwrap().text;
        assert!(t.contains("Invoice 2041 total EUR 129.50") && t.contains("Due 31 January 2027"), "{t:?}");

        let bad = d.path().join("e.docx");
        std::fs::write(&bad, b"not a zip").unwrap();
        assert!(read(bad.to_str().unwrap()).unwrap_err().contains("damaged"));
        let junk = d.path().join("f.pdf");
        std::fs::write(&junk, b"%PDF-1.4 garbage").unwrap();
        assert!(read(junk.to_str().unwrap()).is_err());
    }

    #[test]
    fn unescape_entities() {
        assert_eq!(unescape("a &amp; b &#233; &#x20AC; &bogus; &"), "a & b é € &bogus; &");
        assert_eq!(col_index("C12"), 2);
        assert_eq!(col_index("AA1"), 26);
    }
}

/// Used by Ultra screen look.
pub(crate) fn ocr_path(path: &str) -> Result<String, String> {
    ocr(path)
}
