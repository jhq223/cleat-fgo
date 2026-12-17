//! GitHub APK releases: compare installed versions, stream and verify downloads.
use crate::storage;
#[cfg(target_os = "android")]
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
#[cfg(test)]
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

#[cfg(target_os = "android")]
const LATEST: &str =
    "https://github.com/jhq223/cleat-fgo-build/releases/latest/download/update.json";
const MAX_APK: u64 = 1024 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
pub struct ApkManifest {
    schema: u32,
    version: String,
    version_code: i64,
    module_version: String,
    url: String,
    size: u64,
    sha256: String,
}

impl ApkManifest {
    fn validate(&self) -> Result<(), String> {
        let url = reqwest::Url::parse(&self.url).map_err(|e| e.to_string())?;
        if self.schema != 1
            || self.version.is_empty()
            || self.version_code <= 0
            || self.size == 0
            || self.size > MAX_APK
            || !storage::is_digest(&self.sha256)
            || url.scheme() != "https"
            || url.host_str() != Some("github.com")
            || url.port().is_some()
            || !url
                .path()
                .starts_with("/jhq223/cleat-fgo-build/releases/download/")
            || !url.path().ends_with("/fgo-mod.apk")
            || !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("invalid APK release manifest".into());
        }
        semver::Version::parse(self.module_version.trim_start_matches('v'))
            .map_err(|e| e.to_string())?;
        Ok(())
    }
    fn newer_than(&self, installed_code: i64, module: &str) -> Result<bool, String> {
        let latest = semver::Version::parse(self.module_version.trim_start_matches('v'))
            .map_err(|e| e.to_string())?;
        let installed = semver::Version::parse(module).map_err(|e| e.to_string())?;
        Ok(self.version_code > installed_code
            || (self.version_code == installed_code && latest > installed))
    }
}

fn parse_manifest(bytes: &[u8]) -> Result<ApkManifest, String> {
    let mut manifest: ApkManifest = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    manifest.validate()?;
    manifest.sha256.make_ascii_lowercase();
    Ok(manifest)
}

fn apk_path(directory: &Path, manifest: &ApkManifest) -> PathBuf {
    directory.join(format!("fgo-{}.apk", manifest.sha256))
}

fn cleanup(directory: &Path, pending: Option<&ApkManifest>) {
    storage::prune_files(directory, |name| {
        if name == "available.json" {
            return pending.is_none();
        }
        let Some((stem, extension)) = name.rsplit_once('.') else {
            return false;
        };
        let Some(digest) = stem.strip_prefix("fgo-").filter(|s| storage::is_digest(s)) else {
            return false;
        };
        match extension {
            "notified" => true,
            "apk" | "part" => pending.is_none_or(|manifest| digest != manifest.sha256),
            _ => false,
        }
    });
}

fn pending_update(directory: &Path, installed: i64, module: &str) -> Option<ApkManifest> {
    let bytes = fs::read(directory.join("available.json")).ok()?;
    let manifest = parse_manifest(&bytes).ok()?;
    if manifest.newer_than(installed, module).ok()? {
        cleanup(directory, Some(&manifest));
        Some(manifest)
    } else {
        cleanup(directory, None);
        None
    }
}

#[cfg(target_os = "android")]
pub fn run() {
    use std::time::Duration;
    let Some(app) = crate::APP.get() else { return };
    let directory = app.base.join("updates");
    let installed = match crate::android::version_code() {
        Ok(code) => code,
        Err(error) => {
            log::warn!("installed APK version: {error}");
            return;
        }
    };
    let module = env!("CARGO_PKG_VERSION");
    // An installation restarts the process. Reclaim old APKs even offline
    // and even when the user has since disabled automatic checks.
    let mut pending = pending_update(&directory, installed, module);
    if pending.is_none() || !app.config.check_apk_updates {
        crate::android::clear_apk_notification();
    }
    if !app.config.check_apk_updates {
        return;
    }
    let client = match crate::update::client() {
        Ok(client) => client,
        Err(error) => {
            log::warn!("APK client: {error}");
            return;
        }
    };
    let interval = Duration::from_secs(app.config.update_interval_hours.clamp(1, 168) * 3600);
    let retry = Duration::from_secs(15 * 60);
    let mut shown = None;
    let mut startup = true;
    loop {
        let mut wait = interval;
        if startup {
            crate::android::apk_status("正在检查 APK 版本…");
        }
        let latest = crate::network::manifest(&client, LATEST, 64 * 1024, |bytes| {
            let manifest = parse_manifest(bytes)?;
            Ok(manifest.newer_than(installed, module)?.then_some(manifest))
        });
        match latest {
            Ok(Some(manifest)) => {
                cleanup(&directory, Some(&manifest));
                pending = Some(manifest);
            }
            Ok(None) => {
                log::info!("APK is current: versionCode={installed}, module={module}");
                if pending.is_some() {
                    crate::android::clear_apk_notification();
                }
                pending = None;
                shown = None;
                cleanup(&directory, None);
            }
            Err(error) => {
                log::warn!("APK check: {error}; checking cached update");
                if startup && pending.is_none() {
                    crate::android::apk_status("暂时无法检查 APK 更新，15 分钟后重试");
                    std::thread::sleep(Duration::from_secs(3));
                }
                wait = retry;
            }
        }
        if let Some(manifest) = pending.as_ref()
            && shown.as_ref() != Some(&manifest.sha256)
        {
            match prepare(
                &client,
                &directory,
                manifest,
                app.config.download_apk_updates,
            ) {
                Ok(()) => shown = Some(manifest.sha256.clone()),
                Err(error) => {
                    log::warn!("APK update: {error}");
                    std::thread::sleep(Duration::from_secs(3));
                    wait = retry;
                }
            }
        }
        crate::android::apk_status("");
        startup = false;
        std::thread::sleep(wait);
    }
}

#[cfg(target_os = "android")]
fn prepare(
    client: &Client,
    directory: &Path,
    manifest: &ApkManifest,
    download: bool,
) -> Result<(), String> {
    let label = format!(
        "{} · 汉化模块 {}",
        manifest.version, manifest.module_version
    );
    log::info!("APK update available: {label}");
    storage::atomic_write(
        &directory.join("available.json"),
        &serde_json::to_vec_pretty(manifest).map_err(|e| e.to_string())?,
    )?;
    let path = apk_path(directory, manifest);
    crate::android::apk_status(&format!("发现新版本 {label}，正在检查缓存…"));
    let cached = file_matches(&path, manifest)?;
    if !cached && !download {
        return crate::android::prompt_update(&label, None);
    }
    let mut progress = crate::android::DownloadProgress::default();
    let result = (|| {
        if !cached {
            crate::network::download_with_progress(
                client,
                &manifest.url,
                &path,
                manifest.size,
                &manifest.sha256,
                |percent, text| progress.update(percent, text),
            )?;
            progress.verifying();
        }
        crate::android::validate_apk(&path, manifest.version_code)?;
        let partial = path.with_extension("part");
        if partial.is_file() {
            let _ = fs::remove_file(partial);
        }
        log::info!("verified APK ready: {}", path.display());
        crate::android::prompt_update(&label, Some(&path))
    })();
    if result.is_err() {
        progress.failed();
    }
    result
}

fn file_matches(path: &Path, manifest: &ApkManifest) -> Result<bool, String> {
    crate::network::file_matches(path, manifest.size, &manifest.sha256)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn manifest() -> ApkManifest {
        ApkManifest {
            schema: 1,
            version: "v2.140.0".into(),
            version_code: 503,
            module_version: "0.2.0".into(),
            url: "https://github.com/jhq223/cleat-fgo-build/releases/download/v2.140.0/fgo-mod.apk"
                .into(),
            size: 3,
            sha256: hex::encode(Sha256::digest(b"apk")),
        }
    }
    #[test]
    fn never_downgrades_and_checks_same_game_module_updates() {
        let m = manifest();
        m.validate().unwrap();
        assert!(m.newer_than(502, "0.2.0").unwrap());
        assert!(m.newer_than(503, "0.1.3").unwrap());
        assert!(!m.newer_than(503, "0.2.0").unwrap());
        assert!(!m.newer_than(504, "0.1.0").unwrap());
        let mut m = m;
        m.url = "https://github.com.example.org/fgo-mod.apk".into();
        assert!(m.validate().is_err());
    }
    #[test]
    fn rejects_corrupt_cached_apks_and_non_release_assets() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("update.apk");
        fs::write(&path, b"apk").unwrap();
        assert!(file_matches(&path, &manifest()).unwrap());
        fs::write(&path, b"bad").unwrap();
        assert!(!file_matches(&path, &manifest()).unwrap());
        assert!(parse_manifest(b"<html>mirror error</html>").is_err());
    }

    #[test]
    fn pending_apk_survives_offline_restart_until_installed() {
        let dir = tempfile::tempdir().unwrap();
        let updates = dir.path();
        let current = manifest();
        let apk = apk_path(updates, &current);
        let old = updates.join(format!("fgo-{}.apk", "a".repeat(64)));
        let state = updates.join("available.json");
        fs::write(&state, serde_json::to_vec(&current).unwrap()).unwrap();
        for path in [&apk, &old] {
            fs::write(path, b"apk").unwrap();
            fs::write(path.with_extension("notified"), b"1").unwrap();
            fs::write(path.with_extension("part"), b"a").unwrap();
        }
        let other = updates.join("fgo-personal.apk");
        fs::write(&other, b"mine").unwrap();
        let pending = pending_update(updates, 503, "0.1.9").unwrap();
        assert!(file_matches(&apk, &pending).unwrap());
        assert!(apk.with_extension("part").is_file());
        assert!(!apk.with_extension("notified").exists());
        assert!(!old.exists());
        assert!(!old.with_extension("part").exists());
        assert!(pending_update(updates, 503, "0.2.0").is_none());
        assert!(!state.exists());
        assert!(!apk.exists());
        assert!(!apk.with_extension("part").exists());
        assert_eq!(fs::read(other).unwrap(), b"mine");
    }
}
