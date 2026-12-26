use crate::error::{AppError, AppResult};
use crate::http;
use crate::settings;
use serde::Deserialize;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

const REPO_RELEASES: &str =
    "https://api.github.com/repos/sandboxie-plus/Sandboxie/releases/latest";

/// GitHub is frequently unreachable from mainland China. If the API call or
/// the release download fails, these proxies are tried in order. They mirror
/// any `https://github.com/...` URL by prefixing it.
///
/// Verified 2026-12-03 from a CN connection: `gh-proxy.com` answers both the
/// API and release assets; `ghfast.top` refuses the API (403). Dead entries
/// cost a connect timeout each, so only keep proxies that were actually seen
/// working.
pub(crate) const MIRROR_PREFIXES: &[&str] = &["https://gh-proxy.com/", "https://ghfast.top/"];

/// Directories (relative to the launcher exe) that may hold the installer we
/// ship alongside the portable build, so first run works completely offline.
const BUNDLED_DIRS: &[&str] = &["", "vendor", "sandboxie", "resources", "resources/vendor"];

#[derive(Debug, Deserialize)]
struct ReleaseAsset {
    name: String,
    browser_download_url: String,
    size: Option<u64>,
}

#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<ReleaseAsset>,
}

#[derive(Debug, Clone)]
pub struct InstallerAsset {
    pub url: String,
    pub name: String,
    pub size: Option<u64>,
    #[allow(dead_code)]
    pub tag: String,
}

pub fn fetch_latest_sandboxie_asset() -> AppResult<InstallerAsset> {
    let resp = get_with_mirrors(REPO_RELEASES)?;
    if !resp.status().is_success() {
        return Err(AppError::Other(format!(
            "github releases HTTP {}",
            resp.status()
        )));
    }
    let rel: Release = resp
        .json()
        .map_err(|e| AppError::Other(format!("parse releases json: {e}")))?;
    // Prefer x64 NSIS installer
    let asset = rel
        .assets
        .iter()
        .find(|a| {
            let n = a.name.to_ascii_lowercase();
            n.starts_with("sandboxie-plus-x64") && n.ends_with(".exe")
        })
        .or_else(|| {
            rel.assets.iter().find(|a| {
                let n = a.name.to_ascii_lowercase();
                n.contains("sandboxie-plus") && n.ends_with(".exe")
            })
        })
        .ok_or_else(|| AppError::NotFound("no Sandboxie-Plus installer asset".into()))?;
    Ok(InstallerAsset {
        url: asset.browser_download_url.clone(),
        name: asset.name.clone(),
        size: asset.size,
        tag: rel.tag_name.clone(),
    })
}

pub fn downloads_dir() -> AppResult<PathBuf> {
    let dir = settings::config_dir()?.join("downloads");
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// An installer shipped next to the launcher executable. The portable release
/// bundles `Sandboxie-Plus-x64-*.exe` so first run never touches the network.
pub fn find_bundled_installer() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    let found = find_bundled_installer_in(&exe_dir);
    if let Some(p) = &found {
        tracing::info!("find_bundled_installer: using {}", p.display());
    }
    found
}

/// The path-independent half of [`find_bundled_installer`], so it can be
/// tested against a temp directory.
pub fn find_bundled_installer_in(exe_dir: &std::path::Path) -> Option<PathBuf> {
    for rel in BUNDLED_DIRS {
        let dir = if rel.is_empty() {
            exe_dir.to_path_buf()
        } else {
            exe_dir.join(rel)
        };
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.extension()
                    .and_then(|x| x.to_str())
                    .map(|x| x.eq_ignore_ascii_case("exe"))
                    .unwrap_or(false)
                    && p.file_name()
                        .and_then(|x| x.to_str())
                        .map(|n| n.to_ascii_lowercase().starts_with("sandboxie-plus-x64"))
                        .unwrap_or(false)
            })
            .collect();
        // Newest first: if several versions were dropped in, prefer the latest.
        candidates.sort();
        if let Some(p) = candidates.pop() {
            return Some(p);
        }
    }
    None
}

/// GET a URL, falling back to the configured GitHub mirrors. Shared with the
/// self-update checker so the release API lookup survives a blocked
/// `api.github.com`.
pub(crate) fn get_with_mirrors(url: &str) -> AppResult<reqwest::blocking::Response> {
    let try_get = |u: &str| {
        http::shared()
            .get(u)
            .header("Accept", "application/vnd.github+json")
            .send()
    };
    let mut last_err = match try_get(url) {
        Ok(r) if r.status().is_success() => return Ok(r),
        Ok(r) => format!("HTTP {}", r.status()),
        Err(e) => format!("{e}"),
    };
    tracing::warn!("get_with_mirrors: direct GET failed: {last_err}");
    for prefix in MIRROR_PREFIXES {
        let mirror = format!("{prefix}{url}");
        match try_get(&mirror) {
            Ok(r) if r.status().is_success() => {
                tracing::info!("get_with_mirrors: succeeded via {mirror}");
                return Ok(r);
            }
            Ok(r) => last_err = format!("{mirror}: HTTP {}", r.status()),
            Err(e) => last_err = format!("{mirror}: {e}"),
        }
    }
    Err(AppError::Other(format!("github releases: {last_err}")))
}

/// Download URL into `dst`, calling `on_progress(downloaded, total)` periodically.
pub fn download_with_progress<F: FnMut(u64, Option<u64>)>(
    url: &str,
    dst: &std::path::Path,
    mut on_progress: F,
) -> AppResult<()> {
    // Direct first, then the GitHub mirrors — a blocked `github.com` is the
    // single most common first-run failure in mainland China.
    let mut last_err = match download_one(url, dst, &mut on_progress) {
        Ok(()) => return Ok(()),
        Err(e) => format!("{e}"),
    };
    tracing::warn!("download_with_progress: direct failed: {last_err}");
    for prefix in MIRROR_PREFIXES {
        let mirror = format!("{prefix}{url}");
        match download_one(&mirror, dst, &mut on_progress) {
            Ok(()) => {
                tracing::info!("download_with_progress: succeeded via {mirror}");
                return Ok(());
            }
            Err(e) => last_err = format!("{mirror}: {e}"),
        }
    }
    Err(AppError::Other(format!("download failed: {last_err}")))
}

fn download_one<F: FnMut(u64, Option<u64>)>(
    url: &str,
    dst: &std::path::Path,
    on_progress: &mut F,
) -> AppResult<()> {
    let resp = http::shared()
        .get(url)
        .send()
        .map_err(|e| AppError::Other(format!("download: {e}")))?;
    if !resp.status().is_success() {
        return Err(AppError::Other(format!("download HTTP {}", resp.status())));
    }
    let total = resp
        .headers()
        .get("content-length")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<u64>().ok());
    if let Some(parent) = dst.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp = dst.with_extension("part");
    let mut file = File::create(&tmp)?;
    let mut buf = vec![0u8; 64 * 1024];
    let mut downloaded: u64 = 0;
    let mut last_emit = Instant::now() - Duration::from_secs(1);
    on_progress(0, total);
    let mut reader = resp;
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| AppError::Io(format!("read chunk: {e}")))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n])?;
        downloaded += n as u64;
        if last_emit.elapsed() >= Duration::from_millis(150) {
            on_progress(downloaded, total);
            last_emit = Instant::now();
        }
    }
    file.flush()?;
    drop(file);
    // A proxy that dies mid-stream still returns 200 and a short body. Without
    // this check we would hand a truncated .exe to the installer.
    if let Some(t) = total {
        if downloaded < t {
            return Err(AppError::Other(format!(
                "truncated download: {downloaded}/{t} bytes"
            )));
        }
    }
    if dst.exists() {
        let _ = fs::remove_file(dst);
    }
    fs::rename(&tmp, dst)?;
    on_progress(downloaded, total.or(Some(downloaded)));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_installer_is_found_and_newest_wins() {
        let root = std::env::temp_dir().join(format!("shadow-bundle-{}", rand::random::<u64>()));
        fs::create_dir_all(root.join("vendor")).unwrap();
        assert_eq!(find_bundled_installer_in(&root), None);

        fs::write(root.join("sandboxie-plus-x64-v1.19.1.exe"), b"x").unwrap();
        fs::write(root.join("vendor").join("Sandboxie-Plus-x64-v1.20.0.exe"), b"x").unwrap();
        fs::write(root.join("unrelated.exe"), b"x").unwrap();

        let got = find_bundled_installer_in(&root).expect("installer");
        assert_eq!(
            got.file_name().unwrap().to_string_lossy(),
            "sandboxie-plus-x64-v1.19.1.exe",
            "the copy next to the exe wins over a vendor/ copy"
        );

        fs::remove_file(root.join("sandboxie-plus-x64-v1.19.1.exe")).unwrap();
        let got = find_bundled_installer_in(&root).expect("installer");
        assert_eq!(
            got.file_name().unwrap().to_string_lossy(),
            "Sandboxie-Plus-x64-v1.20.0.exe"
        );

        fs::remove_dir_all(root).unwrap();
    }
}
