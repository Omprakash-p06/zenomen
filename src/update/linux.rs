//! Install only assets matching the running Linux distribution format.

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ring::digest::{Context, SHA256};
use serde::Deserialize;
use tempfile::NamedTempFile;

use super::{RELEASES_API, USER_AGENT, is_newer, normalize_version};

const INSTALLED_GUI: &str = "/usr/bin/zenomen";
const PACKAGEKIT: &str = "/usr/bin/pkcon";
const MAX_ASSET_BYTES: u64 = 128 * 1024 * 1024;
const RELEASE_DOWNLOADS: &str = "https://github.com/Omprakash-p06/zenomen/releases/download/";

enum InstallTarget {
    Debian,
    AppImage(PathBuf),
}

impl InstallTarget {
    fn detect() -> Option<Self> {
        let executable = std::env::current_exe().ok()?;
        if let (Some(image), Some(mount)) =
            (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR"))
            && executable.starts_with(Path::new(&mount))
        {
            let image = fs::canonicalize(image).ok()?;
            if image.is_file() {
                return Some(Self::AppImage(image));
            }
        }
        if executable == Path::new(INSTALLED_GUI)
            && Path::new(PACKAGEKIT).is_file()
            && Path::new("/usr/bin/dpkg-query").is_file()
        {
            return Some(Self::Debian);
        }
        None
    }
}

pub fn supports_install() -> bool {
    InstallTarget::detect().is_some()
}

pub fn restart_path() -> Option<PathBuf> {
    match InstallTarget::detect()? {
        InstallTarget::Debian => Some(INSTALLED_GUI.into()),
        InstallTarget::AppImage(path) => Some(path),
    }
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    assets: Vec<Asset>,
}

#[derive(Deserialize)]
struct Asset {
    name: String,
    size: u64,
    digest: Option<String>,
    browser_download_url: String,
}

fn select_asset<'a>(release: &'a Release, target: &InstallTarget) -> Result<&'a Asset, String> {
    let version = normalize_version(&release.tag_name).ok_or("Invalid release version")?;
    if release.tag_name != format!("v{version}") || !is_newer(&version, env!("CARGO_PKG_VERSION")) {
        return Err("No newer stable release is available".into());
    }
    let filename = match target {
        InstallTarget::Debian => format!("zenomen_{version}_amd64.deb"),
        InstallTarget::AppImage(_) => format!("ZenOmen-{version}-x86_64.AppImage"),
    };
    let expected_url = format!("{RELEASE_DOWNLOADS}{}/{filename}", release.tag_name);
    release
        .assets
        .iter()
        .find(|asset| {
            asset.name == filename
                && asset.browser_download_url == expected_url
                && (1..=MAX_ASSET_BYTES).contains(&asset.size)
        })
        .ok_or_else(|| format!("Release does not contain a supported {filename} asset"))
}

pub fn install_latest() -> Result<(), String> {
    let target = InstallTarget::detect().ok_or("This installation requires a manual update")?;
    let response = ureq::get(RELEASES_API)
        .set("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(10))
        .call()
        .map_err(|error| error.to_string())?;
    let release: Release = serde_json::from_reader(response.into_reader().take(1024 * 1024))
        .map_err(|error| error.to_string())?;
    let asset = select_asset(&release, &target)?;
    match target {
        InstallTarget::AppImage(path) => {
            let parent = path
                .parent()
                .ok_or("Cannot locate the AppImage directory")?;
            let mut download = NamedTempFile::new_in(parent).map_err(io_error)?;
            download_asset(asset, download.as_file_mut())?;
            let permissions = fs::metadata(&path).map_err(io_error)?.permissions();
            download
                .as_file()
                .set_permissions(fs::Permissions::from_mode(permissions.mode() & 0o777))
                .map_err(io_error)?;
            download.as_file().sync_all().map_err(io_error)?;
            download
                .persist(&path)
                .map_err(|error| io_error(error.error))?;
        }
        InstallTarget::Debian => {
            // PackageKit makes the authorization and package trust decisions.
            // Keep the file private to the user (and therefore readable by root).
            let directory = tempfile::tempdir().map_err(io_error)?;
            let path = directory.path().join(&asset.name);
            let mut file = fs::File::create(&path).map_err(io_error)?;
            download_asset(asset, &mut file)?;
            drop(file);
            let status = Command::new(PACKAGEKIT)
                .args(["--noninteractive", "install-local"])
                .arg(path)
                .status()
                .map_err(io_error)?;
            if !status.success() {
                return Err(format!(
                    "PackageKit installation failed ({status}). Install from the release page if your package manager requires it."
                ));
            }
            let installed = Command::new("/usr/bin/dpkg-query")
                .args(["-W", "-f=${db:Status-Status} ${Version}", "zen-omen"])
                .output()
                .map_err(io_error)?;
            let expected = format!("installed {}", release.tag_name.trim_start_matches('v'));
            if !installed.status.success() || installed.stdout != expected.as_bytes() {
                return Err("PackageKit did not report the expected ZenOmen version".into());
            }
        }
    }
    Ok(())
}

fn download_asset(asset: &Asset, file: &mut fs::File) -> Result<(), String> {
    let expected = asset
        .digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .ok_or("The release asset is missing a valid SHA-256 digest")?;
    let response = ureq::get(&asset.browser_download_url)
        .set("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(180))
        .call()
        .map_err(|error| error.to_string())?;
    verify_stream(response.into_reader(), file, asset.size, expected)
}

fn verify_stream(
    reader: impl Read,
    mut output: impl Write,
    expected_size: u64,
    expected_digest: &str,
) -> Result<(), String> {
    let mut reader = reader.take(expected_size + 1);
    let mut digest = Context::new(&SHA256);
    let mut buffer = [0; 16 * 1024];
    let mut size = 0u64;
    loop {
        let count = reader.read(&mut buffer).map_err(io_error)?;
        if count == 0 {
            break;
        }
        let chunk = &buffer[..count];
        digest.update(chunk);
        output.write_all(chunk).map_err(io_error)?;
        size += count as u64;
    }
    let actual = digest
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    if size != expected_size || !actual.eq_ignore_ascii_case(expected_digest) {
        return Err(
            "The downloaded file does not match the release size and SHA-256 digest".into(),
        );
    }
    output.flush().map_err(io_error)
}

fn io_error(error: io::Error) -> String {
    error.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verification_rejects_wrong_digest_and_extra_or_missing_bytes() {
        let sha256 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let mut output = Vec::new();
        assert!(verify_stream(&b"abc"[..], &mut output, 3, sha256).is_ok());
        assert_eq!(output, b"abc");
        assert!(verify_stream(&b"abcd"[..], io::sink(), 3, sha256).is_err());
        assert!(verify_stream(&b"ab"[..], io::sink(), 3, sha256).is_err());
        assert!(verify_stream(&b"xbc"[..], io::sink(), 3, sha256).is_err());
    }

    #[test]
    fn selection_requires_exact_project_release_asset() {
        let mut release = Release {
            tag_name: "v99.0.0".into(),
            assets: vec![Asset {
                name: "zenomen_99.0.0_amd64.deb".into(),
                size: 10,
                digest: None,
                browser_download_url: format!(
                    "{RELEASE_DOWNLOADS}v99.0.0/zenomen_99.0.0_amd64.deb"
                ),
            }],
        };
        assert!(select_asset(&release, &InstallTarget::Debian).is_ok());
        release.assets[0]
            .browser_download_url
            .replace_range(..8, "http://");
        assert!(select_asset(&release, &InstallTarget::Debian).is_err());
    }
}
