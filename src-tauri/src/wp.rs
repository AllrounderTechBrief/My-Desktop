use crate::core::*;
use crate::google::{parse, send};
use rand::seq::SliceRandom;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

pub const BUILTIN: [(&str, &str); 7] = [("sunset-lake", "Sunset lake"), ("alpine-dawn", "Alpine dawn"), ("lavender", "Lavender fields"), ("ocean-cliffs", "Ocean cliffs"), ("autumn", "Autumn forest"), ("snow-peaks", "Snow peaks"), ("aurora", "Northern lights")];
const HOSTS: [&str; 4] = ["upload.wikimedia.org", "images.unsplash.com", "www.bing.com", "bing.com"];
pub const CACHE_MAX: u64 = 500 * 1024 * 1024;
const IMG_MAX: usize = 80 * 1024 * 1024;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct WallItem {
    pub provider: String,
    pub url: String,
    pub thumb: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub license_url: Option<String>,
}
fn item(provider: &str, url: String, thumb: String, title: String) -> WallItem {
    WallItem { provider: provider.into(), url, thumb, title, author: None, source: None, license: None, license_url: None }
}

pub fn url_allowed(u: &str) -> bool {
    reqwest::Url::parse(u).map(|u| u.scheme() == "https" && u.host_str().map(|h| HOSTS.contains(&h)).unwrap_or(false)).unwrap_or(false)
}
/// Accept CC0, public domain, CC BY and CC BY-SA only (no NC/ND).
pub fn license_ok(name: &str) -> bool {
    let n = name.to_lowercase().replace('-', " ");
    let t: Vec<&str> = n.split_whitespace().collect();
    match t.as_slice() {
        [] => false,
        ["cc0", ..] | ["public", "domain", ..] | ["pd", ..] => true,
        ["cc", "by", rest @ ..] => !rest.iter().any(|x| *x == "nc" || *x == "nd") && rest.first().map(|x| *x == "sa" || x.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(false)).unwrap_or(true),
        _ => false,
    }
}
fn strip_html(s: &str) -> String {
    let mut o = String::new();
    let mut tag = false;
    for ch in s.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => o.push(ch),
            _ => {}
        }
    }
    o.replace("&amp;", "&").replace("&quot;", "\"").replace("&#039;", "'").trim().to_string()
}
pub fn wiki_items(v: &Value) -> Vec<WallItem> {
    let mut pages: Vec<&Value> = v["query"]["pages"].as_object().map(|m| m.values().collect()).unwrap_or_default();
    pages.sort_by_key(|p| p["index"].as_i64().unwrap_or(0));
    pages
        .into_iter()
        .filter_map(|p| {
            let ii = &p["imageinfo"][0];
            let md = &ii["extmetadata"];
            let lic = md["LicenseShortName"]["value"].as_str()?;
            let (w, h) = (ii["width"].as_i64()?, ii["height"].as_i64()?);
            let url = ii["thumburl"].as_str().or(ii["url"].as_str())?;
            if !license_ok(lic) || w < 1600 || w <= h || !url_allowed(url) {
                return None;
            }
            let title = md["ObjectName"]["value"].as_str().map(strip_html).unwrap_or_else(|| p["title"].as_str().unwrap_or("").trim_start_matches("File:").to_string());
            let mut it = item("wikimedia", url.into(), url.into(), title);
            it.author = md["Artist"]["value"].as_str().map(strip_html).filter(|s| !s.is_empty());
            it.source = ii["descriptionurl"].as_str().map(String::from);
            it.license = Some(lic.into());
            it.license_url = md["LicenseUrl"]["value"].as_str().map(String::from);
            Some(it)
        })
        .collect()
}
pub fn unsplash_items(v: &Value) -> Vec<WallItem> {
    v["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let raw = p["urls"]["raw"].as_str()?;
            let url = format!("{raw}{}w=2560&q=85&fm=jpg&fit=max", if raw.contains('?') { "&" } else { "?" });
            let mut it = item("unsplash", url, p["urls"]["small"].as_str()?.into(), p["description"].as_str().or(p["alt_description"].as_str()).unwrap_or("Unsplash photo").into());
            it.author = p["user"]["name"].as_str().map(String::from);
            it.source = Some(format!("https://unsplash.com/photos/{}?utm_source=MyWorkDesk&utm_medium=referral", p["id"].as_str()?));
            it.license = Some("Unsplash License".into());
            it.license_url = Some("https://unsplash.com/license".into());
            Some(it)
        })
        .collect()
}
pub fn bing_items(v: &Value) -> Vec<WallItem> {
    v["images"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let base = format!("https://www.bing.com{}", p["urlbase"].as_str()?);
            let mut it = item("bing", format!("{base}_1920x1080.jpg"), format!("{base}_640x360.jpg"), p["title"].as_str().filter(|t| !t.is_empty()).unwrap_or("Bing image of the day").into());
            it.author = p["copyright"].as_str().map(String::from);
            it.source = p["copyrightlink"].as_str().map(String::from);
            it.license = Some("Bing image of the day (personal use)".into());
            Some(it)
        })
        .collect()
}
pub fn builtin_items() -> Vec<WallItem> {
    BUILTIN.iter().map(|(f, t)| item("builtin", format!("/wallpapers/{f}.jpg"), format!("/wallpapers/{f}.jpg"), (*t).into())).collect()
}
pub fn local_items(folder: &Path) -> Vec<WallItem> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(folder)
        .map(|r| r.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.is_file() && p.extension().and_then(|e| e.to_str()).map(|e| ["jpg", "jpeg", "png", "bmp", "webp"].contains(&e.to_lowercase().as_str())).unwrap_or(false)).collect())
        .unwrap_or_default();
    v.sort();
    v.into_iter().map(|p| item("local", p.to_string_lossy().into(), p.to_string_lossy().into(), p.file_stem().map(|s| s.to_string_lossy().into()).unwrap_or_default())).collect()
}

pub async fn search(c: &Core, provider: &str, category: &str, page: u32) -> R<Vec<WallItem>> {
    let page = page.max(1);
    let cat = if category.trim().is_empty() || category == "all" { "landscape" } else { category.trim() };
    match provider {
        "builtin" => Ok(builtin_items()),
        "local" => {
            let Some(f) = c.setting_str("wpLocalFolder") else { return fail("Choose a wallpaper folder in Settings first") };
            let all = local_items(Path::new(&f));
            Ok(all.into_iter().skip((page as usize - 1) * 48).take(48).collect())
        }
        "wikimedia" => {
            let q = [
                ("action", "query".to_string()),
                ("format", "json".into()),
                ("generator", "search".into()),
                ("gsrnamespace", "6".into()),
                ("gsrsearch", format!("{cat} incategory:\"Featured pictures on Wikimedia Commons\" filetype:bitmap")),
                ("gsrlimit", "40".into()),
                ("gsroffset", ((page - 1) * 40).to_string()),
                ("prop", "imageinfo".into()),
                ("iiprop", "url|size|extmetadata".into()),
                ("iiurlwidth", "1920".into()),
                ("iiextmetadatafilter", "LicenseShortName|LicenseUrl|Artist|ObjectName".into()),
            ];
            let v = parse(send(c, || c.http.get("https://commons.wikimedia.org/w/api.php").query(&q)).await?).await?;
            Ok(wiki_items(&v))
        }
        "unsplash" => {
            let Some(key) = c.secrets.get("unsplash_key") else { return fail("Add your Unsplash access key in Settings first") };
            let q = [("query", cat.to_string()), ("page", page.to_string()), ("per_page", "30".into()), ("orientation", "landscape".into())];
            let v = parse(send(c, || c.http.get("https://api.unsplash.com/search/photos").query(&q).header("Authorization", format!("Client-ID {key}")).header("Accept-Version", "v1")).await?).await?;
            Ok(unsplash_items(&v))
        }
        "bing" => {
            let q = [("format", "js".to_string()), ("idx", ((page - 1) * 8).to_string()), ("n", "8".into()), ("mkt", "en-US".into())];
            match send(c, || c.http.get("https://www.bing.com/HPImageArchive.aspx").query(&q)).await {
                Ok(r) => Ok(parse(r).await.map(|v| bing_items(&v)).unwrap_or_default()),
                Err(_) => Ok(vec![]), // unofficial feed: fail silently
            }
        }
        p => fail(format!("Unknown wallpaper provider: {p}")),
    }
}

pub fn prune(dir: &Path, max: u64, keep: Option<&Path>) {
    let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = std::fs::read_dir(dir)
        .map(|r| r.filter_map(|e| e.ok()).filter_map(|e| Some((e.metadata().ok()?, e.path()))).filter(|(m, _)| m.is_file()).map(|(m, p)| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), p)).collect())
        .unwrap_or_default();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    files.sort();
    for (_, len, p) in files {
        if total <= max {
            break;
        }
        if Some(p.as_path()) == keep {
            continue;
        }
        if std::fs::remove_file(&p).is_ok() {
            total -= len;
        }
    }
}
fn touch(p: &Path) {
    if let Ok(f) = std::fs::OpenOptions::new().write(true).open(p) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
}
fn builtin_path(res: &Path, url: &str) -> R<PathBuf> {
    let name = url.strip_prefix("/wallpapers/").filter(|n| BUILTIN.iter().any(|(f, _)| format!("{f}.jpg") == *n)).ok_or_else(|| AppErr::from("Unknown built-in wallpaper"))?;
    [res.join("wallpapers").join(name), PathBuf::from("../public/wallpapers").join(name), PathBuf::from("public/wallpapers").join(name)]
        .into_iter()
        .find(|p| p.is_file())
        .ok_or_else(|| AppErr::from("Built-in wallpaper file is missing"))
}
pub async fn download(c: &Core, res: &Path, it: &WallItem) -> R<PathBuf> {
    match it.provider.as_str() {
        "builtin" => builtin_path(res, &it.url),
        "local" => {
            let folder = c.setting_str("wpLocalFolder").ok_or_else(|| AppErr::from("No wallpaper folder is set"))?;
            let (f, p) = (std::fs::canonicalize(folder)?, std::fs::canonicalize(&it.url).map_err(|_| AppErr::from("File not found"))?);
            if !p.starts_with(&f) || !p.is_file() {
                return fail("That file is not inside your wallpaper folder");
            }
            Ok(PathBuf::from(&it.url))
        }
        "wikimedia" | "unsplash" | "bing" => {
            if !url_allowed(&it.url) {
                return fail("Blocked: wallpaper address is not from an allowed https source");
            }
            let dir = c.cache_dir();
            std::fs::create_dir_all(&dir)?;
            let ext = reqwest::Url::parse(&it.url).ok().and_then(|u| u.path().rsplit('.').next().map(|e| e.to_lowercase())).filter(|e| ["jpg", "jpeg", "png", "webp"].contains(&e.as_str())).unwrap_or_else(|| "jpg".into());
            let name = format!("{}.{ext}", Sha256::digest(it.url.as_bytes()).iter().take(16).map(|b| format!("{b:02x}")).collect::<String>());
            let dest = dir.join(&name);
            if dest.is_file() {
                touch(&dest);
                return Ok(dest);
            }
            if it.provider == "unsplash" {
                // Unsplash API guideline: report the download
                if let (Some(key), Some(id)) = (c.secrets.get("unsplash_key"), it.source.as_deref().and_then(|s| s.split("/photos/").nth(1)).map(|s| s.split('?').next().unwrap_or("").to_string())) {
                    let _ = send(c, || c.http.get(format!("https://api.unsplash.com/photos/{}/download", enc(&id))).header("Authorization", format!("Client-ID {key}"))).await;
                }
            }
            let client = reqwest::Client::builder().user_agent(UA).timeout(std::time::Duration::from_secs(120)).redirect(reqwest::redirect::Policy::custom(|a| if url_allowed(a.url().as_str()) { a.follow() } else { a.stop() })).build()?;
            let r = send(c, || client.get(&it.url)).await?;
            let st = r.status();
            if !st.is_success() {
                return fail(format!("Download failed ({st})"));
            }
            if !r.headers().get("content-type").and_then(|h| h.to_str().ok()).map(|t| t.starts_with("image/")).unwrap_or(false) {
                return fail("The server did not return an image");
            }
            let mut r = r;
            let mut buf: Vec<u8> = vec![];
            while let Some(ch) = r.chunk().await? {
                buf.extend_from_slice(&ch);
                if buf.len() > IMG_MAX {
                    return fail("Image is too large");
                }
            }
            let tmp = dir.join(format!("{name}.tmp"));
            std::fs::write(&tmp, &buf)?;
            std::fs::rename(&tmp, &dest)?;
            prune(&dir, CACHE_MAX, Some(&dest));
            Ok(dest)
        }
        p => fail(format!("Unknown wallpaper provider: {p}")),
    }
}

#[cfg(windows)]
pub fn set_desktop(p: &Path) -> R<()> {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let abs = std::fs::canonicalize(p)?;
    let s = abs.to_string_lossy().trim_start_matches(r"\\?\").to_string();
    let mut w: Vec<u16> = s.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe { SystemParametersInfoW(SPI_SETDESKWALLPAPER, 0, Some(w.as_mut_ptr() as *mut std::ffi::c_void), SPIF_UPDATEINIFILE | SPIF_SENDCHANGE) }.map_err(|e| AppErr::from(format!("Windows refused the wallpaper: {e}")))
}
#[cfg(not(windows))]
pub fn set_desktop(_p: &Path) -> R<()> {
    fail("Windows only")
}
pub async fn apply(c: &Core, res: &Path, it: &WallItem) -> R<()> {
    let p = download(c, res, it).await?;
    set_desktop(&p)?;
    c.emit("wallpaper-changed", serde_json::to_value(it)?);
    Ok(())
}

pub async fn rotate_once(c: &Core, res: &Path) -> R<WallItem> {
    let cfg = c.setting("wpRotate").unwrap_or(Value::Null);
    let (prov, cat) = (cfg["provider"].as_str().unwrap_or("builtin").to_string(), cfg["category"].as_str().unwrap_or("").to_string());
    let page = if prov == "local" || prov == "builtin" { 1 } else { rand::random::<u32>() % 3 + 1 };
    let mut items = search(c, &prov, &cat, page).await.unwrap_or_default();
    if items.is_empty() {
        items = builtin_items();
    }
    let it = items.choose(&mut rand::thread_rng()).cloned().ok_or_else(|| AppErr::from("No wallpapers available"))?;
    download(c, res, &it).await?;
    c.set_setting("background", &serde_json::to_value(&it)?)?;
    if cfg["apply"].as_bool().unwrap_or(false) {
        apply(c, res, &it).await?;
    } else {
        c.emit("wallpaper-changed", serde_json::to_value(&it)?);
    }
    Ok(it)
}
/// Due when rotation is on and `mins` have passed since the persisted last rotation.
pub fn rotation_due(cfg: &Value, last: Option<&str>, now: chrono::DateTime<chrono::Utc>) -> bool {
    if !cfg["on"].as_bool().unwrap_or(false) {
        return false;
    }
    let mins = cfg["mins"].as_i64().unwrap_or(60).max(1);
    last.and_then(parse_ts).map(|l| now >= l + chrono::Duration::minutes(mins)).unwrap_or(true)
}
pub fn unsplash_key(c: &Core, key: &str) -> R<()> {
    if key.trim().is_empty() {
        c.secrets.del("unsplash_key");
        Ok(())
    } else {
        c.secrets.set("unsplash_key", key.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testutil::*;
    use serde_json::json;
    #[test]
    fn licences() {
        for ok in ["CC0", "CC BY 4.0", "CC BY-SA 3.0", "CC BY-SA 4.0", "Public domain", "PD-old", "CC BY 2.0"] {
            assert!(license_ok(ok), "{ok}");
        }
        for bad in ["CC BY-NC 4.0", "CC BY-ND 2.0", "CC BY-NC-SA 3.0", "GFDL", "Attribution", "", "All rights reserved", "Fair use"] {
            assert!(!license_ok(bad), "{bad}");
        }
    }
    #[test]
    fn hosts() {
        assert!(url_allowed("https://upload.wikimedia.org/a.jpg"));
        assert!(url_allowed("https://images.unsplash.com/x"));
        assert!(!url_allowed("http://upload.wikimedia.org/a.jpg"));
        assert!(!url_allowed("https://evil.com/a.jpg"));
        assert!(!url_allowed("https://upload.wikimedia.org.evil.com/a.jpg"));
        assert!(!url_allowed("file:///etc/passwd"));
    }
    #[test]
    fn parses_wikimedia() {
        let v = json!({"query":{"pages":{"2":{"title":"File:B.jpg","index":2,"imageinfo":[{"width":3000,"height":2000,"thumburl":"https://upload.wikimedia.org/b.jpg","descriptionurl":"https://commons.wikimedia.org/wiki/File:B.jpg","extmetadata":{"LicenseShortName":{"value":"CC BY-NC 4.0"}}}]},
          "1":{"title":"File:A.jpg","index":1,"imageinfo":[{"width":3000,"height":2000,"thumburl":"https://upload.wikimedia.org/a.jpg","descriptionurl":"https://commons.wikimedia.org/wiki/File:A.jpg","extmetadata":{"LicenseShortName":{"value":"CC BY-SA 4.0"},"LicenseUrl":{"value":"https://creativecommons.org/licenses/by-sa/4.0"},"Artist":{"value":"<a href=\"x\">Jane</a>"},"ObjectName":{"value":"Lake"}}}]}}}});
        let r = wiki_items(&v);
        assert_eq!(r.len(), 1);
        assert_eq!((r[0].title.as_str(), r[0].author.as_deref(), r[0].license.as_deref()), ("Lake", Some("Jane"), Some("CC BY-SA 4.0")));
    }
    #[test]
    fn parses_others() {
        let u = unsplash_items(&json!({"results":[{"id":"abc","description":"d","urls":{"raw":"https://images.unsplash.com/p?ixid=1","small":"https://images.unsplash.com/s"},"user":{"name":"Al"}}]}));
        assert!(u[0].url.contains("&w=2560") && u[0].source.as_ref().unwrap().contains("utm_source"));
        let b = bing_items(&json!({"images":[{"urlbase":"/th?id=OHR.X","title":"T","copyright":"c"}]}));
        assert!(b[0].url.starts_with("https://www.bing.com/th?id=OHR.X_1920x1080") && url_allowed(&b[0].url));
        assert_eq!(builtin_items().len(), 7);
    }
    #[test]
    fn lru_prune_removes_oldest_first() {
        let d = tempfile::tempdir().unwrap();
        for (i, n) in ["a", "b", "c"].iter().enumerate() {
            let p = d.path().join(n);
            std::fs::write(&p, vec![0u8; 100]).unwrap();
            std::fs::File::options().write(true).open(&p).unwrap().set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(100 - i as u64 * 10)).unwrap();
        }
        prune(d.path(), 200, None);
        assert!(!d.path().join("a").exists() && d.path().join("b").exists() && d.path().join("c").exists());
        prune(d.path(), 0, Some(&d.path().join("c")));
        assert!(d.path().join("c").exists() && !d.path().join("b").exists());
    }
    #[test]
    fn rotation_schedule_survives_restart() {
        let cfg = json!({"on":true,"mins":30});
        let now = chrono::Utc::now();
        assert!(rotation_due(&cfg, None, now));
        assert!(!rotation_due(&cfg, Some(&(now - chrono::Duration::minutes(10)).to_rfc3339()), now));
        assert!(rotation_due(&cfg, Some(&(now - chrono::Duration::minutes(31)).to_rfc3339()), now));
        assert!(!rotation_due(&json!({"on":false,"mins":1}), None, now));
    }
    #[tokio::test]
    async fn download_rules() {
        let (c, d) = test_core();
        let bad = WallItem { provider: "wikimedia".into(), url: "https://evil.example/x.jpg".into(), thumb: "".into(), title: "".into(), author: None, source: None, license: None, license_url: None };
        assert!(download(&c, d.path(), &bad).await.is_err());
        let folder = d.path().join("pics");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a.jpg"), b"x").unwrap();
        std::fs::write(d.path().join("outside.jpg"), b"x").unwrap();
        c.set_setting("wpLocalFolder", &json!(folder.to_string_lossy())).unwrap();
        let items = search(&c, "local", "", 1).await.unwrap();
        assert_eq!(items.len(), 1);
        assert!(download(&c, d.path(), &items[0]).await.is_ok());
        let mut out = items[0].clone();
        out.url = d.path().join("outside.jpg").to_string_lossy().into();
        assert!(download(&c, d.path(), &out).await.is_err());
        let b = WallItem { provider: "builtin".into(), url: "/wallpapers/../../etc/passwd".into(), ..bad };
        assert!(download(&c, d.path(), &b).await.is_err());
        #[cfg(not(windows))]
        assert_eq!(set_desktop(&folder).unwrap_err().msg, "Windows only");
    }
}

#[cfg(all(test, windows))]
mod windows_tests {
    #[test]
    fn sets_the_real_desktop_wallpaper() {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../public/wallpapers/aurora.jpg");
        super::set_desktop(&p).unwrap();
        assert!(super::set_desktop(std::path::Path::new("C:/no/such/file.jpg")).is_err());
    }
}
