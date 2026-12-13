//! GitHub Releases update check.
//!
//! Release checks and Linux package updates use the official GitHub release.

use std::time::Duration;

use serde::Deserialize;

/// GitHub endpoint for the newest non-draft, non-prerelease release.
pub const RELEASES_API: &str = "https://api.github.com/repos/Omprakash-p06/zenomen/releases/latest";

/// Human-facing releases page, used by the "open release page" action.
pub const RELEASES_URL: &str = "https://github.com/Omprakash-p06/zenomen/releases/latest";

/// GitHub rejects requests without a `User-Agent`.
const USER_AGENT: &str = concat!("ZenOmen/", env!("CARGO_PKG_VERSION"));

/// A release check must never stall the UI for long.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(6);

/// A published release as far as the app needs to know about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Normalised `major.minor.patch`, without a leading `v`.
    pub version: String,
    /// Release page URL reported by GitHub.
    pub url: String,
}

/// Outcome of comparing the newest release with the running version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheck {
    UpToDate,
    Available(ReleaseInfo),
}

/// What the UI should show about updates.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateStatus {
    /// No check has run yet.
    Unknown,
    /// A check is in flight.
    Checking,
    Installing,
    Installed,
    InstallFailed(String),
    /// The newest release is not newer than the running version.
    UpToDate,
    /// A newer release exists.
    Available {
        version: String,
        url: String,
    },
    /// The check could not complete; the reason is kept for the UI and logs.
    Failed(String),
}

impl UpdateStatus {
    /// One-line description for the Settings screen.
    pub fn message(&self) -> String {
        match self {
            Self::Unknown => "Not checked yet".to_string(),
            Self::Installing => "Downloading and installing update…".to_string(),
            Self::Installed => "Update installed. Restart ZenOmen to finish.".to_string(),
            Self::InstallFailed(reason) => format!("Update installation failed: {reason}"),
            Self::Checking => "Checking GitHub Releases…".to_string(),
            Self::UpToDate => format!("Up to date (v{})", env!("CARGO_PKG_VERSION")),
            Self::Available { version, .. } => format!("v{version} is available"),
            Self::Failed(reason) => format!("Update check failed: {reason}"),
        }
    }

    /// `true` only when a newer release was confirmed.
    pub fn is_available(&self) -> bool {
        matches!(self, Self::Available { .. } | Self::InstallFailed(_))
    }
}

/// Failure modes of an update check.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    /// The HTTP request itself failed (offline, DNS, timeout, non-2xx status).
    #[error("network request failed: {0}")]
    Request(String),
    /// GitHub answered, but not with something the app can trust.
    #[error("unexpected response from GitHub: {0}")]
    Response(String),
    /// The release payload did not contain a usable tag and URL.
    #[error("release metadata could not be parsed: {0}")]
    Parse(String),
}

#[derive(Deserialize)]
struct ReleasePayload {
    tag_name: String,
    html_url: String,
}

/// Parse a `major.minor.patch` version, tolerating a `v` prefix and a
/// pre-release/build suffix (`v1.2.3-rc.1`, `1.2.3+build`).
fn parse_version(tag: &str) -> Option<(u64, u64, u64)> {
    let trimmed = tag.trim();
    let without_prefix = trimmed.strip_prefix(['v', 'V']).unwrap_or(trimmed);
    let core = without_prefix
        .split(['-', '+'])
        .next()
        .filter(|core| !core.is_empty())?;

    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((major, minor, patch))
}

/// Normalise a release tag to `major.minor.patch`, or `None` when it is not a
/// version the app can compare.
pub fn normalize_version(tag: &str) -> Option<String> {
    parse_version(tag).map(|(major, minor, patch)| format!("{major}.{minor}.{patch}"))
}

/// `true` when `latest` is a strictly newer release than `current`.
///
/// Unparseable input fails closed: the app never claims an update exists from
/// a tag it could not compare.
pub fn is_newer(latest: &str, current: &str) -> bool {
    match (parse_version(latest), parse_version(current)) {
        (Some(latest), Some(current)) => latest > current,
        _ => false,
    }
}

/// Extract the tag and page URL from a GitHub release payload.
///
/// Only an `https` release URL is accepted, so a compromised or malformed
/// response cannot hand the UI a `file:` or `javascript:` target to open.
pub fn parse_release(body: &str) -> Result<ReleaseInfo, UpdateError> {
    let payload: ReleasePayload =
        serde_json::from_str(body).map_err(|e| UpdateError::Parse(e.to_string()))?;

    let version = normalize_version(&payload.tag_name)
        .ok_or_else(|| UpdateError::Parse(format!("unrecognised tag '{}'", payload.tag_name)))?;

    if !payload.html_url.starts_with("https://") {
        return Err(UpdateError::Response(format!(
            "release URL is not https: '{}'",
            payload.html_url
        )));
    }

    Ok(ReleaseInfo {
        version,
        url: payload.html_url,
    })
}

/// Ask GitHub for the newest release and compare it with `current`.
///
/// Runs one blocking HTTPS request with a bounded timeout; callers must keep it
/// off the UI thread.
pub fn check_latest(current: &str) -> Result<UpdateCheck, UpdateError> {
    let response = ureq::get(RELEASES_API)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .timeout(REQUEST_TIMEOUT)
        .call()
        .map_err(|e| UpdateError::Request(e.to_string()))?;

    let body = response
        .into_string()
        .map_err(|e| UpdateError::Response(e.to_string()))?;

    let release = parse_release(&body)?;
    if is_newer(&release.version, current) {
        Ok(UpdateCheck::Available(release))
    } else {
        Ok(UpdateCheck::UpToDate)
    }
}

#[cfg(all(target_os = "linux", feature = "ui", target_arch = "x86_64"))]
mod linux;

#[cfg(all(target_os = "linux", feature = "ui", target_arch = "x86_64"))]
pub use linux::{install_latest, restart_path, supports_install};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_version_accepts_prefixes_and_suffixes() {
        assert_eq!(normalize_version("v1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(normalize_version("1.2.3").as_deref(), Some("1.2.3"));
        assert_eq!(normalize_version("v1.2.3-rc.1").as_deref(), Some("1.2.3"));
        assert_eq!(
            normalize_version("v1.2.3+build.7").as_deref(),
            Some("1.2.3")
        );
        assert_eq!(normalize_version("1.2").as_deref(), Some("1.2.0"));
        assert_eq!(normalize_version("nightly"), None);
        assert_eq!(normalize_version("1.2.3.4"), None);
    }

    #[test]
    fn is_newer_compares_components_numerically() {
        assert!(is_newer("v1.10.0", "1.9.0"));
        assert!(is_newer("1.0.1", "1.0.0"));
        assert!(is_newer("2.0.0", "1.99.99"));
    }

    #[test]
    fn is_newer_is_false_for_equal_older_or_unparseable() {
        assert!(!is_newer("v1.0.1", "1.0.1"));
        assert!(!is_newer("1.0.0", "1.0.1"));
        assert!(!is_newer("nightly", "1.0.1"));
        assert!(!is_newer("1.0.2", "not-a-version"));
    }

    #[test]
    fn parse_release_extracts_normalised_version_and_url() {
        let body = r#"{
            "tag_name": "v1.2.3",
            "html_url": "https://github.com/Omprakash-p06/zenomen/releases/tag/v1.2.3"
        }"#;
        let release = parse_release(body).expect("valid payload");
        assert_eq!(release.version, "1.2.3");
        assert_eq!(
            release.url,
            "https://github.com/Omprakash-p06/zenomen/releases/tag/v1.2.3"
        );
    }

    #[test]
    fn parse_release_rejects_non_https_url() {
        let body = r#"{"tag_name":"v1.2.3","html_url":"file:///etc/passwd"}"#;
        assert!(matches!(parse_release(body), Err(UpdateError::Response(_))));
    }

    #[test]
    fn parse_release_rejects_malformed_json_and_bad_tags() {
        assert!(matches!(
            parse_release("not json"),
            Err(UpdateError::Parse(_))
        ));
        let body = r#"{"tag_name":"nightly","html_url":"https://example.com/x"}"#;
        assert!(matches!(parse_release(body), Err(UpdateError::Parse(_))));
    }

    #[test]
    fn update_status_message_and_flag() {
        assert_eq!(UpdateStatus::Unknown.message(), "Not checked yet");
        let available = UpdateStatus::Available {
            version: "9.9.9".to_string(),
            url: "https://example.com".to_string(),
        };
        assert!(available.is_available());
        assert_eq!(available.message(), "v9.9.9 is available");
        assert!(!UpdateStatus::UpToDate.is_available());
    }
}
