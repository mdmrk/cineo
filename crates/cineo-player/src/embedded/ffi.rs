#![expect(unsafe_code, reason = "FFI to libmpv; ADR-0014, docs/SECURITY.md")]

use std::ffi::{CStr, CString, c_char, c_int, c_ulong, c_void};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use tracing::{debug, info};

#[cfg(feature = "static-libmpv")]
pub(crate) mod built_in;

#[repr(C)]
pub(crate) struct Handle {
    _private: [u8; 0],
}

#[repr(C)]
pub(crate) struct RenderContext {
    _private: [u8; 0],
}

#[repr(C)]
struct RawEvent {
    event_id: c_int,
    error: c_int,
    reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawProperty {
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct RawLogMessage {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    log_level: c_int,
}

#[repr(C)]
pub(crate) struct RenderParam {
    pub(crate) kind: c_int,
    pub(crate) data: *mut c_void,
}

#[repr(C)]
pub(crate) struct OpenGlInitParams {
    pub(crate) get_proc_address:
        Option<unsafe extern "C" fn(ctx: *mut c_void, name: *const c_char) -> *mut c_void>,
    pub(crate) get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
pub(crate) struct OpenGlFbo {
    pub(crate) fbo: c_int,
    pub(crate) w: c_int,
    pub(crate) h: c_int,
    pub(crate) internal_format: c_int,
}

#[cfg(feature = "static-libmpv")]
#[repr(C)]
#[derive(Debug)]
pub(crate) struct OpenGlDrmParams {
    fd: c_int,
    crtc_id: c_int,
    connector_id: c_int,
    atomic_request: *mut *mut c_void,
    render_fd: c_int,
}

const EVENT_NONE: c_int = 0;
const EVENT_SHUTDOWN: c_int = 1;
const EVENT_LOG_MESSAGE: c_int = 2;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const EVENT_PLAYBACK_RESTART: c_int = 21;
const EVENT_PROPERTY_CHANGE: c_int = 22;

pub(crate) const FORMAT_STRING: c_int = 1;
pub(crate) const FORMAT_FLAG: c_int = 3;
pub(crate) const FORMAT_DOUBLE: c_int = 5;

const END_FILE_EOF: c_int = 0;
const END_FILE_ERROR: c_int = 4;

pub(crate) const RENDER_PARAM_INVALID: c_int = 0;
pub(crate) const RENDER_PARAM_API_TYPE: c_int = 1;
pub(crate) const RENDER_PARAM_OPENGL_INIT_PARAMS: c_int = 2;
pub(crate) const RENDER_PARAM_OPENGL_FBO: c_int = 3;
pub(crate) const RENDER_PARAM_FLIP_Y: c_int = 4;
pub(crate) const RENDER_PARAM_X11_DISPLAY: c_int = 8;
pub(crate) const RENDER_PARAM_WL_DISPLAY: c_int = 9;
#[cfg(feature = "static-libmpv")]
pub(crate) const RENDER_PARAM_DRM_DISPLAY_V2: c_int = 16;
pub(crate) const RENDER_PARAM_BLOCK_FOR_TARGET_TIME: c_int = 12;

pub(crate) const RENDER_API_TYPE_OPENGL: &CStr = c"opengl";

const API_MAJOR: c_ulong = 2;

type UpdateFn = unsafe extern "C" fn(*mut c_void);

pub(crate) struct Lib {
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    create: unsafe extern "C" fn() -> *mut Handle,
    initialize: unsafe extern "C" fn(*mut Handle) -> c_int,
    terminate_destroy: unsafe extern "C" fn(*mut Handle),
    set_option_string: unsafe extern "C" fn(*mut Handle, *const c_char, *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(*mut Handle, *const c_char, *const c_char) -> c_int,
    set_property_async:
        unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int, *mut c_void) -> c_int,
    command: unsafe extern "C" fn(*mut Handle, *mut *const c_char) -> c_int,
    command_async: unsafe extern "C" fn(*mut Handle, u64, *mut *const c_char) -> c_int,
    observe_property: unsafe extern "C" fn(*mut Handle, u64, *const c_char, c_int) -> c_int,
    request_log_messages: unsafe extern "C" fn(*mut Handle, *const c_char) -> c_int,
    wait_event: unsafe extern "C" fn(*mut Handle, f64) -> *mut RawEvent,
    pub(crate) render_context_create:
        unsafe extern "C" fn(*mut *mut RenderContext, *mut Handle, *mut RenderParam) -> c_int,
    pub(crate) render_context_set_update_callback:
        unsafe extern "C" fn(*mut RenderContext, Option<UpdateFn>, *mut c_void),
    pub(crate) render_context_update: unsafe extern "C" fn(*mut RenderContext) -> u64,
    pub(crate) render_context_render:
        unsafe extern "C" fn(*mut RenderContext, *mut RenderParam) -> c_int,
    pub(crate) render_context_free: unsafe extern "C" fn(*mut RenderContext),
    _library: Option<libloading::Library>,
}

impl Lib {
    #[cfg(feature = "static-libmpv")]
    pub(crate) fn is_built_in(&self) -> bool {
        self._library.is_none()
    }

    pub(crate) fn system_options(&self) -> &'static [(&'static str, String)] {
        #[cfg(feature = "static-libmpv")]
        if self.is_built_in() {
            return built_in::options();
        }
        &[]
    }
}

pub(crate) fn lib() -> Result<&'static Lib, String> {
    static LIB: OnceLock<Result<Lib, String>> = OnceLock::new();
    LIB.get_or_init(load).as_ref().map_err(Clone::clone)
}

#[cfg(all(not(windows), not(target_os = "macos")))]
const NAMES: &[&str] = &["libmpv.so.2", "libmpv.so"];
#[cfg(windows)]
const NAMES: &[&str] = &["libmpv-2.dll", "mpv-2.dll"];
#[cfg(target_os = "macos")]
const NAMES: &[&str] = &["libmpv.2.dylib", "libmpv.dylib"];

#[cfg(target_os = "macos")]
const SYSTEM_DIRS: &[&str] = &["/opt/homebrew/lib", "/usr/local/lib"];
#[cfg(not(target_os = "macos"))]
const SYSTEM_DIRS: &[&str] = &[];

static BUNDLED: OnceLock<PathBuf> = OnceLock::new();

pub(crate) fn set_bundled(path: PathBuf) {
    let _ = BUNDLED.set(path);
}

fn candidates() -> Vec<PathBuf> {
    let dirs = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(library_dirs_from))
        .unwrap_or_default();
    let mut paths = candidates_from(&dirs, BUNDLED.get().map(PathBuf::as_path));
    if cfg!(feature = "static-libmpv") {
        paths.retain(|path| path.is_absolute());
    }
    paths
}

fn library_dirs_from(exe_dir: &Path) -> Vec<PathBuf> {
    let mut dirs = vec![exe_dir.to_path_buf()];
    if cfg!(target_os = "macos")
        && let Some(contents) = exe_dir.parent()
    {
        dirs.push(contents.join("Frameworks"));
    }
    dirs
}

fn candidates_from(dirs: &[PathBuf], bundled: Option<&Path>) -> Vec<PathBuf> {
    let in_dirs = |dirs: Vec<PathBuf>| {
        dirs.into_iter()
            .flat_map(|dir| NAMES.iter().map(move |name| dir.join(name)))
            .collect::<Vec<_>>()
    };
    let mut paths = in_dirs(dirs.to_vec());
    paths.extend(bundled.map(Path::to_path_buf));
    paths.extend(NAMES.iter().map(PathBuf::from));
    paths.extend(in_dirs(SYSTEM_DIRS.iter().map(PathBuf::from).collect()));
    paths
}

fn load() -> Result<Lib, String> {
    let mut last = String::from("libmpv not found");
    for path in candidates() {
        if path.components().count() > 1 && !path.exists() {
            continue;
        }
        match unsafe { libloading::Library::new(&path) } {
            Ok(library) => {
                let lib = resolve(library).map_err(|err| format!("{}: {err}", path.display()))?;
                info!(library = %path.display(), "libmpv loaded");
                return Ok(lib);
            }
            Err(err) => {
                last = describe(&err);
                debug!(library = %path.display(), err = %last, "libmpv not loaded");
            }
        }
    }
    #[cfg(feature = "static-libmpv")]
    {
        debug!(%last, "no libmpv next to the executable");
        Ok(built_in::lib())
    }
    #[cfg(not(feature = "static-libmpv"))]
    Err(format!("libmpv was not found ({last})"))
}

#[cfg(target_os = "android")]
pub(crate) fn set_java_vm(vm: std::ptr::NonNull<c_void>) -> Result<(), String> {
    type SetJavaVm = unsafe extern "C" fn(*mut c_void, *mut c_void) -> c_int;
    static AVCODEC: OnceLock<Result<libloading::Library, String>> = OnceLock::new();
    let library = AVCODEC
        .get_or_init(|| {
            unsafe { libloading::Library::new("libavcodec.so") }.map_err(|err| describe(&err))
        })
        .as_ref()
        .map_err(Clone::clone)?;
    let set: libloading::Symbol<'_, SetJavaVm> =
        unsafe { library.get(b"av_jni_set_java_vm\0") }.map_err(|err| describe(&err))?;
    match unsafe { set(vm.as_ptr(), std::ptr::null_mut()) } {
        0 => Ok(()),
        code => Err(format!("av_jni_set_java_vm failed ({code})")),
    }
}

fn describe(err: &libloading::Error) -> String {
    match std::error::Error::source(err) {
        Some(source) => format!("{err}: {source}"),
        None => err.to_string(),
    }
}

fn resolve(library: libloading::Library) -> Result<Lib, String> {
    macro_rules! sym {
        ($name:literal) => {
            *unsafe { library.get($name) }.map_err(|err| describe(&err))?
        };
    }
    let version: unsafe extern "C" fn() -> c_ulong = sym!(b"mpv_client_api_version\0");
    let version = unsafe { version() };
    if version >> 16 != API_MAJOR {
        return Err(format!(
            "libmpv client API {}.{} is not supported (need {API_MAJOR}.x, mpv 0.35 or newer)",
            version >> 16,
            version & 0xffff
        ));
    }
    info!(api = %format!("{}.{}", version >> 16, version & 0xffff), "libmpv client API");
    Ok(Lib {
        error_string: sym!(b"mpv_error_string\0"),
        create: sym!(b"mpv_create\0"),
        initialize: sym!(b"mpv_initialize\0"),
        terminate_destroy: sym!(b"mpv_terminate_destroy\0"),
        set_option_string: sym!(b"mpv_set_option_string\0"),
        set_property_string: sym!(b"mpv_set_property_string\0"),
        set_property_async: sym!(b"mpv_set_property_async\0"),
        command: sym!(b"mpv_command\0"),
        command_async: sym!(b"mpv_command_async\0"),
        observe_property: sym!(b"mpv_observe_property\0"),
        request_log_messages: sym!(b"mpv_request_log_messages\0"),
        wait_event: sym!(b"mpv_wait_event\0"),
        render_context_create: sym!(b"mpv_render_context_create\0"),
        render_context_set_update_callback: sym!(b"mpv_render_context_set_update_callback\0"),
        render_context_update: sym!(b"mpv_render_context_update\0"),
        render_context_render: sym!(b"mpv_render_context_render\0"),
        render_context_free: sym!(b"mpv_render_context_free\0"),
        _library: Some(library),
    })
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub(crate) struct MpvError {
    pub(crate) message: String,
    pub(crate) code: Option<c_int>,
}

const ERROR_OPTION_NOT_FOUND: c_int = -5;

impl MpvError {
    fn uncoded(message: &str) -> Self {
        Self {
            message: message.to_owned(),
            code: None,
        }
    }

    pub(crate) fn is_option_not_found(&self) -> bool {
        self.code == Some(ERROR_OPTION_NOT_FOUND)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    None,
    Flag(bool),
    Double(f64),
    Text(String),
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Event {
    None,
    Shutdown,
    Log {
        level: String,
        prefix: String,
        text: String,
    },
    FileLoaded,
    PlaybackRestart,
    EndFile {
        eof: Result<bool, String>,
    },
    Property {
        id: u64,
        value: Value,
    },
    Other,
}

pub(crate) struct Core {
    lib: &'static Lib,
    handle: *mut Handle,
    waiting: Mutex<()>,
}

impl std::fmt::Debug for Core {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Core").finish_non_exhaustive()
    }
}

unsafe impl Send for Core {}
unsafe impl Sync for Core {}

impl Drop for Core {
    fn drop(&mut self) {
        unsafe { (self.lib.terminate_destroy)(self.handle) };
    }
}

fn cstring(text: &str) -> Result<CString, MpvError> {
    CString::new(text).map_err(|_| MpvError::uncoded("an argument contains a NUL byte"))
}

unsafe fn text(ptr: *const c_char) -> String {
    if ptr.is_null() {
        String::new()
    } else {
        unsafe { CStr::from_ptr(ptr) }
            .to_string_lossy()
            .into_owned()
    }
}

impl Core {
    pub(crate) fn create(lib: &'static Lib) -> Result<Self, MpvError> {
        let handle = unsafe { (lib.create)() };
        if handle.is_null() {
            return Err(MpvError::uncoded("mpv_create failed"));
        }
        Ok(Self {
            lib,
            handle,
            waiting: Mutex::new(()),
        })
    }

    pub(crate) fn lib(&self) -> &'static Lib {
        self.lib
    }

    pub(crate) fn handle(&self) -> *mut Handle {
        self.handle
    }

    fn check(&self, code: c_int) -> Result<(), MpvError> {
        if code >= 0 {
            return Ok(());
        }
        Err(MpvError {
            message: unsafe { text((self.lib.error_string)(code)) },
            code: Some(code),
        })
    }

    pub(crate) fn set_option(&self, name: &str, value: &str) -> Result<(), MpvError> {
        let (name, value) = (cstring(name)?, cstring(value)?);
        self.check(unsafe {
            (self.lib.set_option_string)(self.handle, name.as_ptr(), value.as_ptr())
        })
    }

    pub(crate) fn initialize(&self) -> Result<(), MpvError> {
        self.check(unsafe { (self.lib.initialize)(self.handle) })
    }

    pub(crate) fn set_property(&self, name: &str, value: &str) -> Result<(), MpvError> {
        let (name, value) = (cstring(name)?, cstring(value)?);
        self.check(unsafe {
            (self.lib.set_property_string)(self.handle, name.as_ptr(), value.as_ptr())
        })
    }

    pub(crate) fn set_property_async(&self, name: &str, value: &str) -> Result<(), MpvError> {
        let (name, value) = (cstring(name)?, cstring(value)?);
        let mut data = value.as_ptr();
        self.check(unsafe {
            (self.lib.set_property_async)(
                self.handle,
                0,
                name.as_ptr(),
                FORMAT_STRING,
                (&raw mut data).cast(),
            )
        })
    }

    pub(crate) fn command(&self, args: &[&str]) -> Result<(), MpvError> {
        let (_owned, mut argv) = argv(args)?;
        self.check(unsafe { (self.lib.command)(self.handle, argv.as_mut_ptr()) })
    }

    pub(crate) fn command_async(&self, args: &[&str]) -> Result<(), MpvError> {
        let (_owned, mut argv) = argv(args)?;
        self.check(unsafe { (self.lib.command_async)(self.handle, 0, argv.as_mut_ptr()) })
    }

    pub(crate) fn observe(&self, id: u64, name: &str, format: c_int) -> Result<(), MpvError> {
        let name = cstring(name)?;
        self.check(unsafe { (self.lib.observe_property)(self.handle, id, name.as_ptr(), format) })
    }

    pub(crate) fn request_log_messages(&self, level: &str) -> Result<(), MpvError> {
        let level = cstring(level)?;
        self.check(unsafe { (self.lib.request_log_messages)(self.handle, level.as_ptr()) })
    }

    pub(crate) fn wait_event(&self, timeout: f64) -> Event {
        let _guard = self
            .waiting
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        unsafe {
            let event = &*(self.lib.wait_event)(self.handle, timeout);
            decode(self.lib, event)
        }
    }
}

type Argv = (Vec<CString>, Vec<*const c_char>);

fn argv(args: &[&str]) -> Result<Argv, MpvError> {
    let owned = args
        .iter()
        .map(|arg| cstring(arg))
        .collect::<Result<Vec<_>, _>>()?;
    let mut pointers: Vec<*const c_char> = owned.iter().map(|s| s.as_ptr()).collect();
    pointers.push(std::ptr::null());
    Ok((owned, pointers))
}

unsafe fn decode(lib: &Lib, event: &RawEvent) -> Event {
    match event.event_id {
        EVENT_NONE => Event::None,
        EVENT_SHUTDOWN => Event::Shutdown,
        EVENT_FILE_LOADED => Event::FileLoaded,
        EVENT_PLAYBACK_RESTART => Event::PlaybackRestart,
        EVENT_LOG_MESSAGE if !event.data.is_null() => {
            let log = unsafe { &*event.data.cast::<RawLogMessage>() };
            unsafe {
                Event::Log {
                    level: text(log.level),
                    prefix: text(log.prefix),
                    text: text(log.text),
                }
            }
        }
        EVENT_END_FILE if !event.data.is_null() => {
            let end = unsafe { &*event.data.cast::<RawEndFile>() };
            let eof = match end.reason {
                END_FILE_EOF => Ok(true),
                END_FILE_ERROR => Err(unsafe { text((lib.error_string)(end.error)) }),
                _ => Ok(false),
            };
            Event::EndFile { eof }
        }
        EVENT_PROPERTY_CHANGE if !event.data.is_null() => {
            let property = unsafe { &*event.data.cast::<RawProperty>() };
            let value = unsafe { property_value(property) };
            Event::Property {
                id: event.reply_userdata,
                value,
            }
        }
        _ => Event::Other,
    }
}

unsafe fn property_value(property: &RawProperty) -> Value {
    if property.data.is_null() {
        return Value::None;
    }
    unsafe {
        match property.format {
            FORMAT_FLAG => Value::Flag(*property.data.cast::<c_int>() != 0),
            FORMAT_DOUBLE => Value::Double(*property.data.cast::<f64>()),
            FORMAT_STRING => Value::Text(text(*property.data.cast::<*const c_char>())),
            _ => Value::None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_with_nul_are_refused() {
        assert!(argv(&["loadfile", "a\0b"]).is_err());
        let (owned, pointers) = argv(&["stop"]).unwrap_or_default();
        assert_eq!(owned.len(), 1);
        assert_eq!(pointers.len(), 2, "NULL-terminated");
        assert!(pointers[1].is_null());
    }

    #[test]
    fn the_bundled_library_comes_after_the_executable_dir_and_before_the_system() {
        let exe_dir = PathBuf::from("/opt/cineo");
        let bundled = Path::new("/cache/libmpv/1.5.1/libmpv-2.dll");
        let paths = candidates_from(std::slice::from_ref(&exe_dir), Some(bundled));
        let system: Vec<PathBuf> = NAMES
            .iter()
            .map(PathBuf::from)
            .chain(
                SYSTEM_DIRS
                    .iter()
                    .flat_map(|dir| NAMES.iter().map(move |name| Path::new(dir).join(name))),
            )
            .collect();
        let mut expected: Vec<PathBuf> = NAMES.iter().map(|name| exe_dir.join(name)).collect();
        expected.push(bundled.to_path_buf());
        expected.extend(system.iter().cloned());
        assert_eq!(paths, expected);
        assert_eq!(candidates_from(&[], None), system);
    }

    #[test]
    fn the_executable_dir_is_searched_first() {
        let dirs = library_dirs_from(Path::new("/opt/cineo"));
        assert_eq!(dirs.first(), Some(&PathBuf::from("/opt/cineo")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn inside_an_app_bundle_the_frameworks_folder_is_searched_too() {
        let dirs = library_dirs_from(Path::new("/Applications/Cineo.app/Contents/MacOS"));
        assert_eq!(
            dirs,
            [
                PathBuf::from("/Applications/Cineo.app/Contents/MacOS"),
                PathBuf::from("/Applications/Cineo.app/Contents/Frameworks"),
            ]
        );
        assert!(NAMES.contains(&"libmpv.dylib"));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn homebrew_is_searched_on_apple_silicon_and_on_intel_after_the_system() {
        let paths = candidates_from(&[], None);
        let at = |path: &str| paths.iter().position(|p| p == Path::new(path));
        let system = at("libmpv.dylib").unwrap();
        let arm = at("/opt/homebrew/lib/libmpv.dylib").unwrap();
        let intel = at("/usr/local/lib/libmpv.dylib").unwrap();
        assert!(system < arm && arm < intel, "{paths:?}");
    }

    #[test]
    fn a_load_error_keeps_the_system_reason() {
        let Err(err) = (unsafe { libloading::Library::new("libcineo-missing.so") }) else {
            panic!("loaded a library that does not exist");
        };
        let reason = std::error::Error::source(&err).map(ToString::to_string);
        assert!(reason.is_some(), "{err}");
        let message = describe(&err);
        assert!(message.ends_with(&reason.unwrap_or_default()), "{message}");
    }
}
