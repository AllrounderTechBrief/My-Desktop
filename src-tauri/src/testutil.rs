use crate::core::*;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[derive(Clone, Default)]
pub struct Spy {
    pub t: Arc<Mutex<Vec<(String, String)>>>,
    pub e: Arc<Mutex<Vec<String>>>,
}
impl Spy {
    pub fn toasts(&self) -> Vec<(String, String)> {
        self.t.lock().unwrap().clone()
    }
    pub fn events(&self) -> Vec<String> {
        self.e.lock().unwrap().clone()
    }
}
fn build(dir: std::path::PathBuf, ep: Option<Endpoints>) -> (Arc<Core>, Spy) {
    let spy = Spy::default();
    let (t, e) = (spy.t.clone(), spy.e.clone());
    let mut c = Core::new(dir, Box::new(move |ev, _| e.lock().unwrap().push(ev.to_string())), Box::new(move |a, b| t.lock().unwrap().push((a.into(), b.into())))).unwrap();
    let m = Arc::get_mut(&mut c).unwrap();
    m.backoff = std::time::Duration::from_millis(2);
    m.allow_private = true;
    if let Some(ep) = ep {
        m.ep = ep;
    }
    (c, spy)
}
pub fn test_core() -> (Arc<Core>, tempfile::TempDir) {
    let (c, d, _) = test_core_spy();
    (c, d)
}
pub fn test_core_spy() -> (Arc<Core>, tempfile::TempDir, Spy) {
    let d = tempfile::tempdir().unwrap();
    let (c, s) = build(d.path().to_path_buf(), None);
    (c, d, s)
}
pub fn test_core_ep(ep: Endpoints) -> (Arc<Core>, tempfile::TempDir, Spy) {
    let d = tempfile::tempdir().unwrap();
    let (c, s) = build(d.path().to_path_buf(), Some(ep));
    (c, d, s)
}
pub fn reopen(dir: &std::path::Path) -> (Arc<Core>, Spy) {
    build(dir.to_path_buf(), None)
}

/// Tiny local HTTP server. Handler gets the raw request (head + body) and returns (status, json body).
pub struct Srv {
    pub base: String,
    pub log: Arc<Mutex<Vec<String>>>,
}
impl Srv {
    pub async fn start(h: impl Fn(&str) -> (u16, String) + Send + Sync + 'static) -> Srv {
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let base = format!("http://{}", l.local_addr().unwrap());
        let log = Arc::new(Mutex::new(vec![]));
        let (lg, h) = (log.clone(), Arc::new(h));
        tokio::spawn(async move {
            loop {
                let Ok((mut s, _)) = l.accept().await else { return };
                let (lg, h) = (lg.clone(), h.clone());
                tokio::spawn(async move {
                    let mut buf = vec![];
                    let mut tmp = [0u8; 4096];
                    loop {
                        let n = s.read(&mut tmp).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&tmp[..n]);
                        let txt = String::from_utf8_lossy(&buf).to_string();
                        if let Some(i) = txt.find("\r\n\r\n") {
                            let cl = txt[..i].to_lowercase().split("content-length:").nth(1).and_then(|x| x.lines().next()?.trim().parse::<usize>().ok()).unwrap_or(0);
                            if buf.len() >= i + 4 + cl {
                                break;
                            }
                        }
                    }
                    let req = String::from_utf8_lossy(&buf).to_string();
                    lg.lock().unwrap().push(req.clone());
                    let (code, body) = h(&req);
                    // a body starting with "@@" carries extra header lines up to a blank line
                    let (extra, body) = match body.strip_prefix("@@").and_then(|r| r.split_once("\n\n")) {
                        Some((h, b)) => (h.lines().map(|l| format!("{l}\r\n")).collect::<String>(), b.to_string()),
                        None => (String::new(), body),
                    };
                    let _ = s.write_all(format!("HTTP/1.1 {code} X\r\nContent-Type: application/json\r\n{extra}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).as_bytes()).await;
                    let _ = s.shutdown().await;
                });
            }
        });
        Srv { base, log }
    }
    pub fn count(&self, needle: &str) -> usize {
        self.log.lock().unwrap().iter().filter(|r| r.contains(needle)).count()
    }
}

pub fn add_account(c: &Core, id: &str, provider: &str, email: &str) -> R<()> {
    c.db(|d| Ok(d.execute("INSERT INTO accounts(id,provider,email,label,color) VALUES(?,?,?,?,'#3b82f6')", rusqlite::params![id, provider, email, email])?))?;
    Ok(())
}
pub fn req_body(req: &str) -> String {
    req.split("\r\n\r\n").nth(1).unwrap_or("").to_string()
}
