use crate::core::*;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Copy)]
pub struct ModelSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub filename: &'static str,
    pub url: &'static str,
    pub size_bytes: u64,
    pub size_label: &'static str,
    pub sha256: &'static str,
    pub recommended: bool,
    pub description: &'static str,
}

pub const MODELS: [ModelSpec; 3] = [
    ModelSpec {
        id: "tiny_en",
        name: "Tiny (English, fastest)",
        filename: "ggml-tiny.en.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny.en.bin",
        size_bytes: 77_704_715,
        size_label: "78 MB",
        sha256: "921e4cf8686fdd993dcd081a5da5b6c365bfde1162e72b08d75ac75289920b1f",
        recommended: true,
        description: "Fastest on laptop CPUs (~0.7s). Best for quick English commands and hands-free wake.",
    },
    ModelSpec {
        id: "base",
        name: "Base (multilingual)",
        filename: "ggml-base.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-base.bin",
        size_bytes: 147_951_465,
        size_label: "148 MB",
        sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe",
        recommended: false,
        description: "Balanced speed (~2-3s on laptop CPU) and multilingual accuracy.",
    },
    ModelSpec {
        id: "small",
        name: "Small (multilingual, slow on CPU)",
        filename: "ggml-small.bin",
        url: "https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin",
        size_bytes: 487_601_967,
        size_label: "488 MB",
        sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b",
        recommended: false,
        description: "Highest accuracy for accents, but takes ~10-20s per phrase on laptop CPUs.",
    },
];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelInfo {
    pub id: String,
    pub name: String,
    pub filename: String,
    pub size_bytes: u64,
    pub size_label: String,
    pub sha256: String,
    pub recommended: bool,
    pub description: String,
    pub downloaded: bool,
    pub verified: bool,
    pub active: bool,
}

pub fn spec(id: &str) -> R<&'static ModelSpec> {
    MODELS
        .iter()
        .find(|m| m.id == id)
        .ok_or_else(|| AppErr::from(format!("Unknown speech model: {id}")))
}

pub fn models_dir(core: &Core) -> PathBuf {
    core.dir.join("models")
}

pub fn model_path(core: &Core, id: &str) -> R<PathBuf> {
    Ok(models_dir(core).join(spec(id)?.filename))
}

pub fn sha256_file(path: &Path) -> R<String> {
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    let digest = hasher.finalize();
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn verify_file(path: &Path, expected_sha256: &str) -> R<bool> {
    if !path.is_file() {
        return Ok(false);
    }
    let got = sha256_file(path)?;
    Ok(got.eq_ignore_ascii_case(expected_sha256))
}

pub fn is_ready(core: &Core, id: &str) -> bool {
    let Ok(m) = spec(id) else { return false };
    let p = models_dir(core).join(m.filename);
    p.is_file() && std::fs::metadata(&p).map(|x| x.len() == m.size_bytes).unwrap_or(false)
}

/// Resolves the best available verified model if the configured one isn't downloaded yet.
pub fn resolve_active_id(core: &Core) -> R<String> {
    let wanted = core.setting_str("voiceModel").unwrap_or_else(|| "base".into());
    if is_ready(core, &wanted) {
        return Ok(wanted);
    }
    for fallback in ["tiny_en", "base", "small"] {
        if is_ready(core, fallback) {
            return Ok(fallback.into());
        }
    }
    Ok(wanted)
}

/// Ensures the requested model exists locally and matches its pinned SHA-256.
pub fn verified_path(core: &Core, id: &str) -> R<PathBuf> {
    let m = spec(id)?;
    let p = models_dir(core).join(m.filename);
    if !p.is_file() {
        return fail(format!(
            "Speech model \"{}\" is not downloaded yet. Download it in Settings > Voice.",
            m.name
        ));
    }
    let meta = std::fs::metadata(&p)?;
    if meta.len() != m.size_bytes {
        return fail(format!(
            "Speech model \"{}\" file size does not match. Delete and re-download it in Settings > Voice.",
            m.name
        ));
    }
    if !verify_file(&p, m.sha256)? {
        return fail(format!(
            "Speech model \"{}\" failed its SHA-256 safety check. Refusing to load it.",
            m.name
        ));
    }
    Ok(p)
}

pub fn list(core: &Core) -> Vec<ModelInfo> {
    let active = core.setting_str("voiceModel").unwrap_or_else(|| "base".into());
    MODELS
        .iter()
        .map(|m| {
            let p = models_dir(core).join(m.filename);
            let downloaded = p.is_file();
            let verified = downloaded
                && std::fs::metadata(&p)
                    .map(|x| x.len() == m.size_bytes)
                    .unwrap_or(false);
            ModelInfo {
                id: m.id.into(),
                name: m.name.into(),
                filename: m.filename.into(),
                size_bytes: m.size_bytes,
                size_label: m.size_label.into(),
                sha256: m.sha256.into(),
                recommended: m.recommended,
                description: m.description.into(),
                downloaded,
                verified,
                active: active == m.id,
            }
        })
        .collect()
}

pub fn delete(core: &Core, id: &str) -> R<()> {
    let p = model_path(core, id)?;
    if p.exists() {
        std::fs::remove_file(&p)?;
    }
    let part = p.with_extension("bin.part");
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    Ok(())
}

pub async fn download<F>(core: &Core, id: &str, mut on_progress: F) -> R<PathBuf>
where
    F: FnMut(u64, u64),
{
    let m = spec(id)?;
    let dir = models_dir(core);
    std::fs::create_dir_all(&dir)?;
    let dest = dir.join(m.filename);
    let part = dir.join(format!("{}.part", m.filename));
    if part.exists() {
        let _ = std::fs::remove_file(&part);
    }
    let client = reqwest::Client::builder()
        .user_agent(UA)
        .timeout(std::time::Duration::from_secs(900))
        .build()?;
    let mut res = client
        .get(m.url)
        .send()
        .await
        .map_err(|e| AppErr::from(format!("Could not download speech model: {e}")))?;
    if !res.status().is_success() {
        return fail(format!("Model download failed (HTTP {}).", res.status().as_u16()));
    }
    let total = res.content_length().unwrap_or(m.size_bytes);
    let mut file = tokio::fs::File::create(&part).await?;
    let mut got: u64 = 0;
    let mut last_pct: u64 = 0;
    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|e| AppErr::from(format!("Download interrupted: {e}")))?
    {
        file.write_all(&chunk).await?;
        got += chunk.len() as u64;
        let pct = (got.saturating_mul(100)) / total.max(1);
        if pct > last_pct || got == total {
            last_pct = pct;
            on_progress(got, total);
        }
    }
    file.flush().await?;
    drop(file);

    let ok = match verify_file(&part, m.sha256) {
        Ok(v) => v,
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
    };
    if !ok {
        let _ = std::fs::remove_file(&part);
        return fail(format!(
            "Downloaded file for \"{}\" did not match its pinned SHA-256 checksum and was deleted.",
            m.name
        ));
    }
    if dest.exists() {
        std::fs::remove_file(&dest)?;
    }
    std::fs::rename(&part, &dest)?;
    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;

    #[test]
    fn sha256_verification_accepts_match_and_rejects_tamper() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("sample.bin");
        std::fs::write(&p, b"hello whisper").unwrap();
        let good = sha256_file(&p).unwrap();
        assert!(verify_file(&p, &good).unwrap());
        assert!(!verify_file(
            &p,
            "0000000000000000000000000000000000000000000000000000000000000000"
        )
        .unwrap());
        std::fs::write(&p, b"tampered data").unwrap();
        assert!(!verify_file(&p, &good).unwrap());
    }

    #[test]
    fn verified_path_rejects_missing_and_wrong_size() {
        let (c, _d) = test_core();
        assert!(verified_path(&c, "base").is_err());
        assert!(verified_path(&c, "nonexistent").is_err());
        std::fs::create_dir_all(models_dir(&c)).unwrap();
        let p = model_path(&c, "base").unwrap();
        std::fs::write(&p, b"fake model bytes").unwrap();
        assert!(verified_path(&c, "base").is_err());
        delete(&c, "base").unwrap();
        assert!(!p.exists());
    }
}
