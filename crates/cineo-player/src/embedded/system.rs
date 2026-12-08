use std::path::Path;
use std::sync::OnceLock;

use tracing::info;

const CA_FILES: &[&str] = &[
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
];

fn ca_file(chosen: Option<String>, exists: impl Fn(&str) -> bool) -> Option<String> {
    chosen
        .into_iter()
        .chain(CA_FILES.iter().map(|&path| path.to_owned()))
        .find(|path| exists(path))
}

pub(super) fn options() -> &'static [(&'static str, String)] {
    static OPTIONS: OnceLock<Vec<(&str, String)>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let ca_file = ca_file(std::env::var("SSL_CERT_FILE").ok(), |path| {
            Path::new(path).is_file()
        });
        info!(ca_file, "certificates for playback");
        let mut options = Vec::new();
        if cfg!(target_os = "linux") {
            options.push(("ao", "pulse,alsa".to_owned()));
        }
        options.extend(ca_file.map(|path| ("tls-ca-file", path)));
        options
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_existing_certificate_file_is_used() {
        let fedora = "/etc/pki/tls/certs/ca-bundle.crt";
        let found = ca_file(None, |path| path == fedora);
        assert_eq!(found.as_deref(), Some(fedora));
        let chosen = ca_file(Some("/nix/ca.crt".into()), |_| true);
        assert_eq!(chosen.as_deref(), Some("/nix/ca.crt"));
        let missing = ca_file(Some("/gone.crt".into()), |path| path == fedora);
        assert_eq!(missing.as_deref(), Some(fedora));
        assert_eq!(ca_file(None, |_| false), None);
    }
}
