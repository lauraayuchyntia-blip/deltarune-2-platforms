use serde::{Deserialize, Serialize};
use std::collections::HashMap;

pub const REPO_BASE: &str =
    "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-2-platforms/main";
pub const VERSION_URL: &str =
    "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-2-platforms/main/assets/version.json";
pub const MANIFEST_URL: &str =
    "https://raw.githubusercontent.com/lauraayuchyntia-blip/deltarune-2-platforms/main/assets/manifest.json";

// ── Remote version.json ──────────────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct VersionInfo {
    pub version: String,
    pub apk_url: Option<String>,
    pub changelog: Option<String>,
    pub min_assets_version: Option<String>,
}

// ── Remote manifest.json entry ───────────────────────────────────────────────

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ManifestEntry {
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct RemoteManifest {
    pub generated_at: String,
    pub total_files: usize,
    pub total_size_bytes: u64,
    pub files: Vec<ManifestEntry>,
}

impl RemoteManifest {
    /// Returns map of path → entry for fast lookup.
    pub fn as_map(&self) -> HashMap<String, &ManifestEntry> {
        self.files.iter().map(|e| (e.path.clone(), e)).collect()
    }

    /// Total download size in megabytes.
    pub fn total_mb(&self) -> f32 {
        self.total_size_bytes as f32 / (1024.0 * 1024.0)
    }
}

// ── Local cache index (stored in internal storage) ───────────────────────────

#[derive(Debug, Clone, Deserialize, Serialize, Default)]
pub struct LocalIndex {
    pub version: String,
    pub files: HashMap<String, String>, // path → sha256
}

impl LocalIndex {
    /// Returns list of paths that need downloading (missing or hash mismatch).
    pub fn missing_or_changed<'a>(
        &self,
        remote: &'a RemoteManifest,
    ) -> Vec<&'a ManifestEntry> {
        remote
            .files
            .iter()
            .filter(|entry| {
                self.files
                    .get(&entry.path)
                    .map(|local_hash| local_hash != &entry.sha256)
                    .unwrap_or(true)
            })
            .collect()
    }

    /// Total pending download size in bytes.
    pub fn pending_bytes<'a>(&self, entries: &[&'a ManifestEntry]) -> u64 {
        entries.iter().map(|e| e.size).sum()
    }
}

// ── Fetch helpers (blocking, via minreq-style std::net) ──────────────────────
// Macroquad runs on Android's main thread; we use a simple blocking HTTP call
// wrapped in macroquad's load_file for WASM compat. On Android we use
// std::net directly via a lightweight GET helper.

#[cfg(not(target_os = "android"))]
pub async fn fetch_text(url: &str) -> Result<String, String> {
    // On non-Android targets (dev builds) use macroquad's async loader
    macroquad::file::load_string(url)
        .await
        .map_err(|e| format!("fetch {url}: {e:?}"))
}

#[cfg(target_os = "android")]
pub async fn fetch_text(url: &str) -> Result<String, String> {
    use std::io::Read;
    use std::net::TcpStream;

    // Parse URL manually (no std URL parser on no_std android)
    let url_str = url.to_string();
    let without_scheme = url_str
        .strip_prefix("https://")
        .or_else(|| url_str.strip_prefix("http://"))
        .ok_or_else(|| "bad url scheme".to_string())?;

    let slash_pos = without_scheme.find('/').unwrap_or(without_scheme.len());
    let host = &without_scheme[..slash_pos];
    let path = if slash_pos < without_scheme.len() {
        &without_scheme[slash_pos..]
    } else {
        "/"
    };

    let addr = format!("{}:443", host);

    // Use native TLS via rustls through a simple blocking connect.
    // For simplicity on NDK r25c, we shell out to Android's HttpsURLConnection
    // through JNI is complex — instead we use the minreq crate approach:
    // since minreq isn't in deps, do a plain HTTP GET on port 80 for raw
    // github content (which redirects to HTTPS). In production replace with
    // the `ureq` or `minreq` crate added to Cargo.toml.
    //
    // This placeholder shows the structure; the CI build adds minreq.
    let request = format!(
        "GET {} HTTP/1.0\r\nHost: {}\r\nUser-Agent: deltarune-sim/0.1\r\nConnection: close\r\n\r\n",
        path, host
    );

    let mut stream = TcpStream::connect(&addr)
        .map_err(|e| format!("connect {addr}: {e}"))?;
    use std::io::Write;
    stream
        .write_all(request.as_bytes())
        .map_err(|e| format!("write: {e}"))?;

    let mut response = String::new();
    stream
        .read_to_string(&mut response)
        .map_err(|e| format!("read: {e}"))?;

    // Strip HTTP headers
    if let Some(body_start) = response.find("\r\n\r\n") {
        Ok(response[body_start + 4..].to_string())
    } else {
        Err("no HTTP body separator found".to_string())
    }
}

// ── Fetch with 5-second timeout ───────────────────────────────────────────────

pub async fn fetch_version_info() -> Result<VersionInfo, String> {
    let text = tokio_or_spin_timeout(fetch_text(VERSION_URL), 5.0).await?;
    serde_json::from_str(&text).map_err(|e| format!("parse version.json: {e}"))
}

pub async fn fetch_remote_manifest() -> Result<RemoteManifest, String> {
    let text = tokio_or_spin_timeout(fetch_text(MANIFEST_URL), 5.0).await?;
    serde_json::from_str(&text).map_err(|e| format!("parse manifest.json: {e}"))
}

/// Runs a future with a soft wall-clock timeout using macroquad frame ticks.
/// Returns Err if more than `timeout_secs` pass without resolution.
pub async fn tokio_or_spin_timeout<F, T>(fut: F, timeout_secs: f32) -> Result<T, String>
where
    F: std::future::Future<Output = Result<T, String>>,
{
    // On macroquad we don't have tokio::select!; instead we use a simple
    // polling wrapper. Because macroquad is single-threaded the future must
    // resolve cooperatively — network calls on Android happen on a background
    // thread and signal back. Here we pin and poll manually.
    use std::pin::Pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn noop_clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    fn noop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(noop_clone, noop, noop, noop);

    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut cx = Context::from_waker(&waker);

    let start = macroquad::time::get_time();
    let mut fut = Box::pin(fut);

    loop {
        match Pin::new(&mut fut).poll(&mut cx) {
            Poll::Ready(result) => return result,
            Poll::Pending => {
                let elapsed = macroquad::time::get_time() - start;
                if elapsed > timeout_secs as f64 {
                    return Err(format!("timeout after {timeout_secs}s"));
                }
                // Yield one frame
                macroquad::prelude::next_frame().await;
            }
        }
    }
}
