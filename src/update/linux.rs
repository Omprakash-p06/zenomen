//! Install only assets matching the running Linux distribution format.

use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ring::digest::{Context, SHA256};
use ring::signature::{ED25519, UnparsedPublicKey};
use serde::Deserialize;
use tempfile::NamedTempFile;

use super::{RELEASES_API, USER_AGENT, is_newer, normalize_version};

const INSTALLED_GUI: &str = "/usr/bin/zenomen";
const PKEXEC: &str = "/usr/bin/pkexec";
const APT_GET: &str = "/usr/bin/apt-get";
const MAX_ASSET_BYTES: u64 = 128 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024;
const ED25519_SIGNATURE_BYTES: usize = 64;
const RELEASE_DOWNLOADS: &str = "https://github.com/Omprakash-p06/zenomen/releases/download/";

/// Ed25519 public key corresponding to `ZENOMEN_RELEASE_SIGNING_KEY` (`zenomen-release.pub`).
const RELEASE_SIGNING_PUBLIC_KEY: [u8; 32] = [
    0xe8, 0x8e, 0x32, 0x94, 0x76, 0x91, 0x87, 0x7d, 0x59, 0x38, 0xd5, 0xbf, 0xb6, 0xf9, 0x45, 0x64,
    0x68, 0x0f, 0xae, 0x08, 0x8c, 0x0b, 0xab, 0xa2, 0x80, 0x76, 0x8b, 0xe4, 0xf1, 0x0a, 0x12, 0xb6,
];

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
            && Path::new(PKEXEC).is_file()
            && Path::new(APT_GET).is_file()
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

fn find_named_asset<'a>(
    release: &'a Release,
    filename: &str,
    max_bytes: u64,
) -> Result<&'a Asset, String> {
    let expected_url = format!("{RELEASE_DOWNLOADS}{}/{filename}", release.tag_name);
    release
        .assets
        .iter()
        .find(|asset| {
            asset.name == filename
                && asset.browser_download_url == expected_url
                && (1..=max_bytes).contains(&asset.size)
        })
        .ok_or_else(|| format!("Release does not contain a supported {filename} asset"))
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
    find_named_asset(release, &filename, MAX_ASSET_BYTES)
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
    let expected_sha256 = resolve_signed_sha256(&release, asset)?;
    match target {
        InstallTarget::AppImage(path) => {
            let parent = path
                .parent()
                .ok_or("Cannot locate the AppImage directory")?;
            let mut download = NamedTempFile::new_in(parent).map_err(io_error)?;
            download_asset(asset, &expected_sha256, download.as_file_mut())?;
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
            // The .deb is verified against Ed25519-signed SHA256SUMS before elevation.
            // Use pkexec so the desktop Polkit agent prompts for authorization cleanly.
            let directory = tempfile::tempdir().map_err(io_error)?;
            let path = directory.path().join(&asset.name);
            let mut file = fs::File::create(&path).map_err(io_error)?;
            download_asset(asset, &expected_sha256, &mut file)?;
            drop(file);
            let status = Command::new(PKEXEC)
                .args([APT_GET, "install", "-y"])
                .arg(&path)
                .status()
                .map_err(io_error)?;
            if !status.success() {
                return Err(format!(
                    "Debian package installation failed ({status}). Install from the release page if authorization was cancelled or failed."
                ));
            }
            let installed = Command::new("/usr/bin/dpkg-query")
                .args(["-W", "-f=${db:Status-Status} ${Version}", "zen-omen"])
                .output()
                .map_err(io_error)?;
            let expected = format!("installed {}", release.tag_name.trim_start_matches('v'));
            if !installed.status.success() || installed.stdout != expected.as_bytes() {
                return Err("Installer did not report the expected ZenOmen version".into());
            }
        }
    }
    Ok(())
}

fn resolve_signed_sha256(release: &Release, asset: &Asset) -> Result<String, String> {
    let manifest_asset = find_named_asset(release, "SHA256SUMS", MAX_MANIFEST_BYTES)?;
    let sig_asset = find_named_asset(release, "SHA256SUMS.sig", ED25519_SIGNATURE_BYTES as u64)?;
    let manifest_bytes = download_small_bytes(manifest_asset, MAX_MANIFEST_BYTES)?;
    let sig_bytes = download_small_bytes(sig_asset, ED25519_SIGNATURE_BYTES as u64)?;
    let signed_sha256 = verify_signed_manifest(
        &manifest_bytes,
        &sig_bytes,
        &RELEASE_SIGNING_PUBLIC_KEY,
        &asset.name,
    )?;

    if let Some(api_digest) = asset
        .digest
        .as_deref()
        .and_then(|value| value.strip_prefix("sha256:"))
        .filter(|value| value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit()))
        && !api_digest.eq_ignore_ascii_case(&signed_sha256)
    {
        return Err("GitHub release digest disagrees with signed SHA256SUMS".into());
    }

    Ok(signed_sha256)
}

fn download_small_bytes(asset: &Asset, max_bytes: u64) -> Result<Vec<u8>, String> {
    if asset.size > max_bytes {
        return Err(format!("Asset {} exceeds size limit", asset.name));
    }
    let response = ureq::get(&asset.browser_download_url)
        .set("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(30))
        .call()
        .map_err(|error| error.to_string())?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(asset.size + 1)
        .read_to_end(&mut bytes)
        .map_err(io_error)?;
    if bytes.len() as u64 != asset.size {
        return Err(format!(
            "Downloaded size mismatch for {} (expected {}, got {})",
            asset.name,
            asset.size,
            bytes.len()
        ));
    }
    Ok(bytes)
}

fn verify_signed_manifest(
    manifest_bytes: &[u8],
    signature_bytes: &[u8],
    public_key: &[u8; 32],
    target_filename: &str,
) -> Result<String, String> {
    if signature_bytes.len() != ED25519_SIGNATURE_BYTES {
        return Err("Invalid Ed25519 signature length for SHA256SUMS.sig".into());
    }
    UnparsedPublicKey::new(&ED25519, public_key)
        .verify(manifest_bytes, signature_bytes)
        .map_err(|_| "Release signature verification failed for SHA256SUMS".to_string())?;

    let manifest = std::str::from_utf8(manifest_bytes)
        .map_err(|_| "Signed SHA256SUMS is not valid UTF-8".to_string())?;
    for line in manifest.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Some((hash, rest)) = trimmed.split_once(char::is_whitespace) else {
            continue;
        };
        let filename = rest.trim_start().trim_start_matches('*');
        if filename == target_filename
            && hash.len() == 64
            && hash.bytes().all(|byte| byte.is_ascii_hexdigit())
        {
            return Ok(hash.to_ascii_lowercase());
        }
    }
    Err(format!(
        "Signed SHA256SUMS does not contain an entry for {target_filename}"
    ))
}

fn download_asset(asset: &Asset, expected_sha256: &str, file: &mut fs::File) -> Result<(), String> {
    let response = ureq::get(&asset.browser_download_url)
        .set("User-Agent", USER_AGENT)
        .timeout(Duration::from_secs(180))
        .call()
        .map_err(|error| error.to_string())?;
    verify_stream(response.into_reader(), file, asset.size, expected_sha256)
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

    #[test]
    fn signed_manifest_verifies_and_rejects_tampering() {
        use ring::rand::SystemRandom;
        use ring::signature::{Ed25519KeyPair, KeyPair};

        let rng = SystemRandom::new();
        let pkcs8 = Ed25519KeyPair::generate_pkcs8(&rng).expect("pkcs8");
        let keypair = Ed25519KeyPair::from_pkcs8(pkcs8.as_ref()).expect("keypair");
        let pubkey: [u8; 32] = keypair.public_key().as_ref().try_into().expect("32 bytes");

        let manifest = b"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad  zenomen_1.1.0_amd64.deb\n";
        let sig = keypair.sign(manifest);

        let extracted =
            verify_signed_manifest(manifest, sig.as_ref(), &pubkey, "zenomen_1.1.0_amd64.deb")
                .expect("valid signature");
        assert_eq!(
            extracted,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );

        // Tampered manifest fails verification.
        let tampered = b"0000000000000000000000000000000000000000000000000000000000000000  zenomen_1.1.0_amd64.deb\n";
        assert!(
            verify_signed_manifest(tampered, sig.as_ref(), &pubkey, "zenomen_1.1.0_amd64.deb")
                .is_err()
        );

        // Wrong embedded key fails verification.
        assert!(
            verify_signed_manifest(
                manifest,
                sig.as_ref(),
                &RELEASE_SIGNING_PUBLIC_KEY,
                "zenomen_1.1.0_amd64.deb"
            )
            .is_err()
        );
    }
}
