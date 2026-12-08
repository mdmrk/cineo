#[derive(Debug, Clone, Copy)]
pub(super) struct System {
    pub(super) pulse: bool,
    pub(super) alsa: bool,
    pub(super) vaapi: bool,
    pub(super) fontconfig: bool,
}

const CA_FILES: &[&str] = &[
    "/etc/ssl/certs/ca-certificates.crt",
    "/etc/pki/ca-trust/extracted/pem/tls-ca-bundle.pem",
    "/etc/pki/tls/certs/ca-bundle.crt",
    "/etc/ssl/ca-bundle.pem",
    "/etc/ssl/cert.pem",
];

pub(super) fn ca_file(chosen: Option<String>, exists: impl Fn(&str) -> bool) -> Option<String> {
    chosen
        .into_iter()
        .chain(CA_FILES.iter().map(|&path| path.to_owned()))
        .find(|path| exists(path))
}

pub(super) fn options(system: System, ca_file: Option<String>) -> Vec<(&'static str, String)> {
    let outputs: Vec<&str> = [(system.pulse, "pulse"), (system.alsa, "alsa")]
        .into_iter()
        .filter_map(|(present, name)| present.then_some(name))
        .collect();
    let ao = if outputs.is_empty() {
        "null".to_owned()
    } else {
        outputs.join(",")
    };
    let mut options = vec![("ao", ao)];
    if !system.vaapi {
        options.push(("hwdec", "nvdec,nvdec-copy".to_owned()));
        options.push(("gpu-hwdec-interop", "cuda".to_owned()));
    }
    if !system.fontconfig {
        options.push(("sub-font-provider", "none".to_owned()));
        options.push(("osd-font-provider", "none".to_owned()));
    }
    options.extend(ca_file.map(|path| ("tls-ca-file", path)));
    options
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: System = System {
        pulse: true,
        alsa: true,
        vaapi: true,
        fontconfig: true,
    };

    fn set(system: System) -> Vec<(&'static str, String)> {
        options(system, None)
    }

    #[test]
    fn a_complete_system_only_gets_its_audio_outputs() {
        assert_eq!(set(ALL), [("ao", "pulse,alsa".to_owned())]);
    }

    #[test]
    fn a_missing_audio_library_is_never_tried() {
        let ao = |pulse, alsa| set(System { pulse, alsa, ..ALL })[0].1.clone();
        assert_eq!(ao(false, true), "alsa");
        assert_eq!(ao(true, false), "pulse");
        assert_eq!(ao(false, false), "null");
    }

    #[test]
    fn without_va_api_only_nvidia_decoding_is_tried() {
        let options = set(System {
            vaapi: false,
            ..ALL
        });
        assert!(options.contains(&("hwdec", "nvdec,nvdec-copy".to_owned())));
        assert!(options.contains(&("gpu-hwdec-interop", "cuda".to_owned())));
    }

    #[test]
    fn without_fontconfig_no_font_provider_is_used() {
        let options = set(System {
            fontconfig: false,
            ..ALL
        });
        assert!(options.contains(&("sub-font-provider", "none".to_owned())));
        assert!(options.contains(&("osd-font-provider", "none".to_owned())));
    }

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
        assert!(options(ALL, found).contains(&("tls-ca-file", fedora.to_owned())));
    }
}
