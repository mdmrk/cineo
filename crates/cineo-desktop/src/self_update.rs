use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::time::Duration;

use aws_lc_rs::digest::{SHA256, digest};
use cineo_core::app::{UpdateFailure, UpdateRequest, UpdateTarget};
use cineo_net::{AddonClient, NetPolicy};
use minisign_verify::{PublicKey, Signature};
use semver::Version;
use tracing::{error, info, warn};

pub const PUBLIC_KEY: &str = "RWQPKOI7lXW1zBfoRntGmEe8QJf5TdJTDUZ4NEDFJtrSNdNmxrdBpHln";
const AFTER_UPDATE: &str = "--after-update";
const LICENSES: &str = "cineo-licenses.zip";
const INSTALLED_NAME: &str = if cfg!(windows) { "cineo.exe" } else { "cineo" };
const TARGET: Option<UpdateTarget> = if cfg!(windows) {
    Some(UpdateTarget::Windows)
} else if cfg!(target_os = "linux") {
    Some(UpdateTarget::Linux)
} else {
    None
};
const MAX_DOWNLOAD: usize = 256 * 1024 * 1024;
const MAX_EXECUTABLE: u64 = 512 * 1024 * 1024;

pub(crate) fn policy() -> NetPolicy {
    NetPolicy {
        max_body_bytes: MAX_DOWNLOAD,
        timeout: Duration::from_secs(600),
        ..NetPolicy::default()
    }
}

pub(crate) fn target(exe: &Path) -> Option<UpdateTarget> {
    TARGET.filter(|_| !packaged(exe) && can_update(exe))
}

pub(crate) fn packaged(exe: &Path) -> bool {
    cfg!(target_os = "linux") && exe.parent() == Some(Path::new("/usr/bin"))
}

fn can_update(exe: &Path) -> bool {
    if exe.file_name().is_none_or(|name| name != INSTALLED_NAME) {
        return false;
    }
    let Some(dir) = exe.parent() else {
        return false;
    };
    let probe = dir.join(".cineo-update-probe");
    let writable = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    let _ = std::fs::remove_file(&probe);
    writable
}

fn verify_sums(
    key: &str,
    version: &Version,
    sums: &[u8],
    signature: &[u8],
) -> Result<(), UpdateFailure> {
    let key = PublicKey::from_base64(key).map_err(|_| UpdateFailure::Signature)?;
    let signature = std::str::from_utf8(signature)
        .ok()
        .and_then(|text| Signature::decode(text).ok())
        .ok_or(UpdateFailure::Signature)?;
    key.verify(sums, &signature, false)
        .map_err(|_| UpdateFailure::Signature)?;
    if signature.trusted_comment() == format!("cineo v{version} SHA256SUMS") {
        Ok(())
    } else {
        Err(UpdateFailure::Signature)
    }
}

fn check_file(sums: &[u8], name: &str, bytes: &[u8]) -> Result<(), UpdateFailure> {
    let expected = std::str::from_utf8(sums)
        .ok()
        .and_then(|text| {
            text.lines().find_map(|line| {
                let (hash, file) = line.split_once(char::is_whitespace)?;
                (file.trim_start().trim_start_matches('*') == name)
                    .then(|| hash.to_ascii_lowercase())
            })
        })
        .ok_or(UpdateFailure::Checksum)?;
    let actual: String = digest(&SHA256, bytes)
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if actual == expected {
        Ok(())
    } else {
        Err(UpdateFailure::Checksum)
    }
}

fn unpack(archive: &[u8], limit: u64) -> Result<Vec<u8>, UpdateFailure> {
    use std::io::Read as _;
    let mut executable = Vec::new();
    if let Err(err) = flate2::read::GzDecoder::new(archive)
        .take(limit + 1)
        .read_to_end(&mut executable)
    {
        warn!(%err, "the update does not unpack");
        return Err(UpdateFailure::Install);
    }
    if executable.len() as u64 > limit {
        warn!(limit, "the update unpacks to more than the limit");
        return Err(UpdateFailure::Install);
    }
    Ok(executable)
}

fn beside(exe: &Path, suffix: &str) -> PathBuf {
    let mut name = exe.file_name().map_or_else(OsString::new, OsString::from);
    name.push(suffix);
    exe.with_file_name(name)
}

type Rename = fn(&Path, &Path) -> std::io::Result<()>;

fn swap(exe: &Path, new: &[u8]) -> Result<(), UpdateFailure> {
    swap_with(exe, new, |from, to| std::fs::rename(from, to))
}

fn swap_with(exe: &Path, new: &[u8], rename: Rename) -> Result<(), UpdateFailure> {
    let staged = beside(exe, ".new");
    let old = beside(exe, ".old");
    remove_if_present(&old);
    remove_if_present(&staged);
    write_executable(&staged, new).map_err(|err| not_installed(&err, &staged))?;
    if let Err(err) = rename(exe, &old) {
        remove_if_present(&staged);
        return Err(not_installed(&err, exe));
    }
    if let Err(err) = rename(&staged, exe) {
        let failure = not_installed(&err, exe);
        if let Err(err) = rename(&old, exe) {
            error!(%err, file = %old.display(), "cannot restore the previous executable");
        }
        remove_if_present(&staged);
        return Err(failure);
    }
    Ok(())
}

fn not_installed(err: &std::io::Error, file: &Path) -> UpdateFailure {
    warn!(%err, file = %file.display(), "the update was not installed");
    UpdateFailure::Install
}

fn remove_if_present(file: &Path) {
    match std::fs::remove_file(file) {
        Err(err) if err.kind() != std::io::ErrorKind::NotFound => {
            warn!(%err, file = %file.display(), "cannot remove a leftover update file");
        }
        _ => {}
    }
}

fn write_executable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write as _;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o755);
    options.open(path)?.write_all(bytes)
}

pub fn remove_leftover(exe: &Path) {
    let old = beside(exe, ".old");
    if old.exists() {
        match std::fs::remove_file(&old) {
            Ok(()) => info!(file = %old.display(), "removed the executable an update replaced"),
            Err(err) => warn!(%err, file = %old.display(), "cannot remove the replaced executable"),
        }
    }
}

#[cfg(windows)]
fn system_tar() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from)
        .join(r"System32\tar.exe")
}

#[cfg(windows)]
fn replace_licenses(dir: &Path, zip: &[u8]) -> Result<(), UpdateFailure> {
    use std::os::windows::process::CommandExt as _;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let licenses = dir.join("licenses");
    let staging = dir.join(".licenses-update");
    let archive = dir.join(".licenses-update.zip");
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging).map_err(|err| not_installed(&err, &staging))?;
    std::fs::write(&archive, zip).map_err(|err| not_installed(&err, &archive))?;
    let extracted = std::process::Command::new(system_tar())
        .arg("-xf")
        .arg(&archive)
        .arg("-C")
        .arg(&staging)
        .creation_flags(CREATE_NO_WINDOW)
        .status()
        .is_ok_and(|status| status.success());
    let _ = std::fs::remove_file(&archive);
    let unpacked = staging.join("cineo-licenses");
    let replaced = extracted && unpacked.is_dir() && replace_dir(&unpacked, &licenses);
    let _ = std::fs::remove_dir_all(&staging);
    if replaced {
        Ok(())
    } else {
        Err(UpdateFailure::Install)
    }
}

#[cfg(not(windows))]
fn replace_licenses(_dir: &Path, _zip: &[u8]) -> Result<(), UpdateFailure> {
    Err(UpdateFailure::Install)
}

#[derive(Default)]
struct Throttle(Option<u64>);

impl Throttle {
    fn due(&mut self, received: u64, total: Option<u64>) -> bool {
        let step = match total {
            Some(total) if total > 0 => received.saturating_mul(100) / total,
            _ => received / (1024 * 1024),
        };
        self.0.replace(step) != Some(step)
    }
}

async fn download(
    client: &AddonClient,
    url: &url::Url,
    progress: impl FnMut(u64, Option<u64>) + Send,
) -> Result<Vec<u8>, UpdateFailure> {
    client
        .fetch_release_file(url, progress)
        .await
        .map_err(|err| {
            warn!(%err, %url, "update download failed");
            UpdateFailure::Download
        })
}

pub(crate) async fn install(
    client: &AddonClient,
    request: &UpdateRequest,
    exe: PathBuf,
    progress: impl Fn(u64, Option<u64>) + Send + Sync,
    extracting: impl FnOnce(),
) -> Result<(), UpdateFailure> {
    let sums = download(client, &request.sums, |_, _| {}).await?;
    let signature = download(client, &request.signature, |_, _| {}).await?;
    verify_sums(PUBLIC_KEY, &request.version, &sums, &signature)?;
    let mut throttle = Throttle::default();
    let archive = download(client, &request.executable, |received, total| {
        if throttle.due(received, total) {
            progress(received, total);
        }
    })
    .await?;
    check_file(&sums, request.target.executable(), &archive)?;
    let dir = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let licenses = if request.target == UpdateTarget::Windows && dir.join("licenses").is_dir() {
        let zip = download(client, &request.licenses, |_, _| {}).await?;
        check_file(&sums, LICENSES, &zip)?;
        Some(zip)
    } else {
        None
    };
    extracting();
    tokio::task::spawn_blocking(move || {
        let executable = unpack(&archive, MAX_EXECUTABLE)?;
        if let Some(zip) = licenses {
            replace_licenses(&dir, &zip)?;
        }
        swap(&exe, &executable)
    })
    .await
    .map_err(|_| UpdateFailure::Install)??;
    info!(version = %request.version, "update installed; it runs after a restart");
    Ok(())
}

pub(crate) fn restart(exe: &Path) -> std::io::Result<()> {
    let args: Vec<OsString> = std::env::args_os()
        .skip(1)
        .filter(|arg| arg != AFTER_UPDATE)
        .collect();
    std::process::Command::new(exe)
        .args(args)
        .arg(AFTER_UPDATE)
        .spawn()
        .map(drop)
}

#[cfg(windows)]
fn replace_dir(new: &Path, dir: &Path) -> bool {
    if let Err(err) = std::fs::remove_dir_all(dir) {
        not_installed(&err, dir);
        return false;
    }
    match std::fs::rename(new, dir) {
        Ok(()) => true,
        Err(err) => {
            error!(%err, dir = %dir.display(), "the license texts were removed but not replaced");
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex, PoisonError};

    use super::*;

    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    fn logged<T>(run: impl FnOnce() -> T) -> (T, String) {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let writer = {
            let buffer = Arc::clone(&buffer);
            move || Captured(Arc::clone(&buffer))
        };
        let subscriber = tracing_subscriber::fmt().with_writer(writer).finish();
        let result = tracing::subscriber::with_default(subscriber, run);
        let text = String::from_utf8_lossy(&buffer.lock().unwrap_or_else(PoisonError::into_inner))
            .into_owned();
        (result, text)
    }

    #[cfg(target_os = "linux")]
    fn when_not_busy<T>(mut run: impl FnMut() -> std::io::Result<T>) -> T {
        for _ in 0..50 {
            match run() {
                Err(err) if err.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                result => return result.unwrap(),
            }
        }
        run().unwrap()
    }

    #[test]
    fn a_failed_restore_of_the_previous_executable_is_logged() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        std::fs::write(&exe, b"old").unwrap();
        let (swapped, log) = logged(|| {
            swap_with(&exe, b"new", |from, to| {
                if to.file_name() == Some(INSTALLED_NAME.as_ref()) {
                    Err(std::io::Error::other("disk full"))
                } else {
                    std::fs::rename(from, to)
                }
            })
        });
        assert_eq!(swapped, Err(UpdateFailure::Install));
        assert!(!exe.exists());
        assert_eq!(std::fs::read(beside(&exe, ".old")).unwrap(), b"old");
        assert!(log.contains("the update was not installed"), "{log}");
        assert!(
            log.contains("cannot restore the previous executable"),
            "{log}"
        );
    }

    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/update");

    fn fixture(name: &str) -> Vec<u8> {
        std::fs::read(Path::new(FIXTURES).join(name)).unwrap()
    }

    fn test_key() -> String {
        String::from_utf8(fixture("test.pub"))
            .unwrap()
            .lines()
            .nth(1)
            .unwrap()
            .to_owned()
    }

    #[test]
    fn checksums_signed_for_the_offered_version_verify() {
        let version = Version::new(999, 1, 0);
        let sums = fixture("SHA256SUMS");
        assert_eq!(
            verify_sums(&test_key(), &version, &sums, &fixture("SHA256SUMS.minisig")),
            Ok(())
        );
    }

    #[test]
    fn checksums_signed_for_another_version_or_key_or_changed_are_refused() {
        let version = Version::new(999, 1, 0);
        let sums = fixture("SHA256SUMS");
        let signature = fixture("SHA256SUMS.minisig");
        let refused = Err(UpdateFailure::Signature);
        assert_eq!(
            verify_sums(&test_key(), &version, &sums, &fixture("older.minisig")),
            refused
        );
        assert_eq!(
            verify_sums(&test_key(), &version, &sums, &fixture("other-key.minisig")),
            refused
        );
        let mut changed = sums.clone();
        changed[0] ^= 1;
        assert_eq!(
            verify_sums(&test_key(), &version, &changed, &signature),
            refused
        );
        assert_eq!(
            verify_sums(PUBLIC_KEY, &version, &sums, &signature),
            refused
        );
        assert_eq!(
            verify_sums(&test_key(), &version, &sums, b"not a signature"),
            refused
        );
    }

    #[test]
    fn a_file_must_match_its_line_in_the_checksums() {
        let sums = fixture("SHA256SUMS");
        assert_eq!(
            check_file(&sums, "cineo-x86_64-windows.exe", b"new executable"),
            Ok(())
        );
        assert_eq!(check_file(&sums, LICENSES, b"licenses zip"), Ok(()));
        assert_eq!(
            check_file(&sums, "cineo-x86_64-windows.exe", b"another executable"),
            Err(UpdateFailure::Checksum)
        );
        assert_eq!(
            check_file(&sums, "cineo-x86_64-linux", b"new executable"),
            Err(UpdateFailure::Checksum)
        );
    }

    fn gzip(bytes: &[u8]) -> Vec<u8> {
        use std::io::Write as _;
        let mut encoder = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
        encoder.write_all(bytes).unwrap();
        encoder.finish().unwrap()
    }

    #[test]
    fn the_downloaded_archive_unpacks_to_the_executable() {
        let executable = b"new executable".repeat(1000);
        assert_eq!(unpack(&gzip(&executable), MAX_EXECUTABLE), Ok(executable));
    }

    #[test]
    fn an_archive_that_does_not_unpack_or_is_too_big_is_not_installed() {
        let (unpacked, log) = logged(|| unpack(b"new executable", MAX_EXECUTABLE));
        assert_eq!(unpacked, Err(UpdateFailure::Install));
        assert!(log.contains("the update does not unpack"), "{log}");
        let mut cut = gzip(b"new executable");
        cut.truncate(cut.len() - 4);
        assert_eq!(unpack(&cut, MAX_EXECUTABLE), Err(UpdateFailure::Install));
        let big = gzip(&[0; 1025]);
        assert_eq!(unpack(&big, 1024), Err(UpdateFailure::Install));
        assert_eq!(unpack(&big, 1025), Ok(vec![0; 1025]));
    }

    #[test]
    fn the_new_executable_takes_the_old_ones_place() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        std::fs::write(&exe, b"old").unwrap();
        assert_eq!(swap(&exe, b"new"), Ok(()));
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
        assert_eq!(std::fs::read(beside(&exe, ".old")).unwrap(), b"old");
        assert!(!beside(&exe, ".new").exists());
        remove_leftover(&exe);
        assert!(!beside(&exe, ".old").exists());
    }

    #[test]
    fn progress_is_reported_once_per_percent_or_per_mebibyte() {
        let mut throttle = Throttle::default();
        let reported: Vec<u64> = [0, 1, 99, 100, 150, 199, 200, 10_000]
            .into_iter()
            .filter(|&received| throttle.due(received, Some(10_000)))
            .collect();
        assert_eq!(reported, [0, 100, 200, 10_000]);
        let mut throttle = Throttle::default();
        const MIB: u64 = 1024 * 1024;
        let reported: Vec<u64> = [1, MIB - 1, MIB, MIB + 5, 3 * MIB]
            .into_iter()
            .filter(|&received| throttle.due(received, None))
            .collect();
        assert_eq!(reported, [1, MIB, 3 * MIB]);
    }

    #[test]
    fn a_failed_swap_leaves_nothing_behind() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        let (swapped, log) = logged(|| swap(&exe, b"new"));
        assert_eq!(swapped, Err(UpdateFailure::Install));
        assert!(log.contains("the update was not installed"), "{log}");
        assert!(!exe.exists());
        assert!(!beside(&exe, ".new").exists());
    }

    #[test]
    fn only_a_writable_installed_cineo_updates_itself() {
        let dir = tempfile::tempdir().unwrap();
        assert!(can_update(&dir.path().join(INSTALLED_NAME)));
        assert!(!can_update(&dir.path().join("cineo-x86_64-windows.exe")));
        assert!(!can_update(&dir.path().join("cineo-desktop.exe")));
        assert!(!can_update(&dir.path().join("cineo-desktop")));
        assert!(!can_update(
            &dir.path().join("missing").join(INSTALLED_NAME)
        ));
        assert!(std::fs::read_dir(dir.path()).unwrap().next().is_none());
    }

    #[test]
    fn only_a_cineo_in_the_systems_folder_is_packaged() {
        assert_eq!(
            packaged(Path::new("/usr/bin/cineo")),
            cfg!(target_os = "linux")
        );
        for exe in [
            "/usr/local/bin/cineo",
            "/home/someone/.local/bin/cineo",
            "/opt/cineo/cineo",
            r"C:\Users\someone\AppData\Local\Programs\Cineo\cineo.exe",
        ] {
            assert!(!packaged(Path::new(exe)), "{exe}");
        }
    }

    #[cfg(unix)]
    #[test]
    fn the_new_executable_can_run() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        std::fs::write(&exe, b"old").unwrap();
        std::fs::write(beside(&exe, ".new"), b"stale").unwrap();
        assert_eq!(swap(&exe, b"new"), Ok(()));
        let mode = std::fs::metadata(&exe).unwrap().permissions().mode();
        assert_eq!(mode & 0o100, 0o100, "mode {mode:o}");
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_running_executable_can_be_swapped_on_linux() {
        if std::env::var_os("CINEO_SWAP_CHILD").is_some() {
            std::thread::sleep(Duration::from_secs(5));
            return;
        }
        let me = std::env::current_exe().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        std::fs::copy(&me, &exe).unwrap();
        let mut command = std::process::Command::new(&exe);
        command
            .args([
                "--exact",
                "self_update::tests::a_running_executable_can_be_swapped_on_linux",
            ])
            .env("CINEO_SWAP_CHILD", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let mut running = when_not_busy(|| command.spawn());
        std::thread::sleep(Duration::from_millis(300));
        let swapped = swap(&exe, &std::fs::read(&me).unwrap());
        let still_running = running.try_wait().unwrap().is_none();
        let _ = running.kill();
        let _ = running.wait();
        assert_eq!(swapped, Ok(()));
        assert!(still_running);
        let mut list = std::process::Command::new(&exe);
        list.arg("--list").stdout(std::process::Stdio::null());
        assert!(when_not_busy(|| list.status()).success());
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_swapped_copy_finds_itself_at_the_replaced_executable_on_linux() {
        if let Some(report) = std::env::var_os("CINEO_SWAP_REPORT") {
            std::thread::sleep(Duration::from_millis(1500));
            let me = std::env::current_exe().unwrap();
            std::fs::write(report, me.as_os_str().as_encoded_bytes()).unwrap();
            return;
        }
        let me = std::env::current_exe().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        let report = dir.path().join("report");
        std::fs::copy(&me, &exe).unwrap();
        let mut command = std::process::Command::new(&exe);
        command
            .args([
                "--exact",
                "self_update::tests::a_swapped_copy_finds_itself_at_the_replaced_executable_on_linux",
            ])
            .env("CINEO_SWAP_REPORT", &report)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null());
        let mut running = when_not_busy(|| command.spawn());
        std::thread::sleep(Duration::from_millis(300));
        let swapped = swap(&exe, &std::fs::read(&me).unwrap());
        let exited = running.wait().unwrap();
        assert_eq!(swapped, Ok(()));
        assert!(exited.success());
        assert_eq!(
            PathBuf::from(std::fs::read_to_string(&report).unwrap()),
            beside(
                &dir.path().canonicalize().unwrap().join(INSTALLED_NAME),
                ".old"
            ),
            "a restart must start the path taken before the update, not current_exe()"
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_running_executable_can_be_swapped() {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join(INSTALLED_NAME);
        let system = std::env::var_os("SystemRoot")
            .map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from);
        std::fs::copy(system.join(r"System32\ping.exe"), &exe).unwrap();
        let mut running = std::process::Command::new(&exe)
            .args(["-n", "5", "127.0.0.1"])
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert!(
            std::fs::write(&exe, b"new").is_err(),
            "a running executable cannot be overwritten"
        );
        let swapped = swap(&exe, b"new");
        let _ = running.kill();
        let _ = running.wait();
        assert_eq!(swapped, Ok(()));
        assert_eq!(std::fs::read(&exe).unwrap(), b"new");
    }

    #[cfg(windows)]
    #[test]
    fn the_license_texts_come_from_the_zip() {
        let dir = tempfile::tempdir().unwrap();
        let source = tempfile::tempdir().unwrap();
        std::fs::create_dir(source.path().join("cineo-licenses")).unwrap();
        std::fs::write(source.path().join("cineo-licenses").join("NEW.txt"), b"new").unwrap();
        let zip = source.path().join("licenses.zip");
        let status = std::process::Command::new(system_tar())
            .arg("-a")
            .arg("-cf")
            .arg(&zip)
            .arg("-C")
            .arg(source.path())
            .arg("cineo-licenses")
            .status()
            .unwrap();
        assert!(status.success());
        std::fs::create_dir(dir.path().join("licenses")).unwrap();
        std::fs::write(dir.path().join("licenses").join("OLD.txt"), b"old").unwrap();
        assert_eq!(
            replace_licenses(dir.path(), &std::fs::read(&zip).unwrap()),
            Ok(())
        );
        assert!(dir.path().join("licenses").join("NEW.txt").is_file());
        assert!(!dir.path().join("licenses").join("OLD.txt").exists());
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        left.sort();
        assert_eq!(left, ["licenses"]);
    }
}
