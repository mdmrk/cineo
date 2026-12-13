use semver::Version;
use serde_json::Value;
use url::Url;

pub const LATEST_RELEASE_URL: &str = "https://api.github.com/repos/mdmrk/cineo/releases/latest";
const RELEASE_DOWNLOADS: &str = "https://github.com/mdmrk/cineo/releases/download";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateTarget {
    Windows,
    Linux,
}

impl UpdateTarget {
    pub fn executable(self) -> &'static str {
        match self {
            Self::Windows => "cineo-x86_64-windows.exe.gz",
            Self::Linux => "cineo-x86_64-linux.gz",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateRequest {
    pub version: Version,
    pub target: UpdateTarget,
    pub sums: Url,
    pub signature: Url,
    pub executable: Url,
    pub licenses: Url,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateFailure {
    Download,
    Signature,
    Checksum,
    Install,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UpdateProgress {
    #[default]
    Idle,
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    Extracting,
    Ready,
    Failed(UpdateFailure),
}

impl UpdateProgress {
    pub fn percent(self) -> Option<u8> {
        let Self::Downloading {
            received,
            total: Some(total),
        } = self
        else {
            return None;
        };
        if total == 0 {
            return None;
        }
        u8::try_from(received.min(total).saturating_mul(100) / total).ok()
    }
}

pub(crate) fn update_request(version: &Version, target: UpdateTarget) -> Option<UpdateRequest> {
    let asset = |name: &str| Url::parse(&format!("{RELEASE_DOWNLOADS}/v{version}/{name}")).ok();
    Some(UpdateRequest {
        version: version.clone(),
        target,
        sums: asset("SHA256SUMS")?,
        signature: asset("SHA256SUMS.minisig")?,
        executable: asset(target.executable())?,
        licenses: asset("cineo-licenses.zip")?,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum ReleaseError {
    #[error("response is not JSON: {0}")]
    Json(String),
    #[error("response has no `tag_name`")]
    MissingTag,
    #[error("`tag_name` is not a version")]
    InvalidTag,
}

pub fn parse_release(body: &[u8]) -> Result<Version, ReleaseError> {
    let json: Value =
        serde_json::from_slice(body).map_err(|err| ReleaseError::Json(err.to_string()))?;
    let tag = json
        .get("tag_name")
        .and_then(Value::as_str)
        .ok_or(ReleaseError::MissingTag)?;
    Version::parse(tag.strip_prefix('v').unwrap_or(tag)).map_err(|_| ReleaseError::InvalidTag)
}

pub fn release_page(version: &Version) -> String {
    format!("https://github.com/mdmrk/cineo/releases/tag/v{version}")
}

pub(crate) fn is_newer(latest: &Version) -> bool {
    Version::parse(env!("CARGO_PKG_VERSION")).is_ok_and(|current| *latest > current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tag_name_is_the_version_with_or_without_a_v() {
        assert_eq!(
            parse_release(br#"{"tag_name":"v0.4.0","name":"v0.4.0"}"#),
            Ok(Version::new(0, 4, 0))
        );
        assert_eq!(
            parse_release(br#"{"tag_name":"1.2.3-beta.1"}"#),
            Version::parse("1.2.3-beta.1").map_err(|_| ReleaseError::InvalidTag)
        );
    }

    #[test]
    fn a_response_without_a_version_is_an_error() {
        assert_eq!(
            parse_release(br#"{"name":"x"}"#),
            Err(ReleaseError::MissingTag)
        );
        assert_eq!(
            parse_release(br#"{"tag_name":"latest"}"#),
            Err(ReleaseError::InvalidTag)
        );
        assert!(matches!(
            parse_release(b"<html>"),
            Err(ReleaseError::Json(_))
        ));
    }

    #[test]
    fn only_a_higher_version_is_newer() {
        assert!(is_newer(&Version::new(999, 0, 0)));
        assert!(!is_newer(&Version::new(0, 0, 1)));
        assert!(!is_newer(
            &Version::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Version::new(0, 0, 0))
        ));
    }
}
