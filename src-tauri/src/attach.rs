use serde::Serialize;
use std::path::Path;

pub const TEXT_EXT: &[&str] = &["txt", "md", "csv"];
pub const IMG_EXT: &[&str] = &["png", "jpg", "jpeg", "webp"];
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
    } else {
        return Err(format!("Unsupported file type .{e}. Use TXT, MD, CSV, PNG, JPG or WEBP."));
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
