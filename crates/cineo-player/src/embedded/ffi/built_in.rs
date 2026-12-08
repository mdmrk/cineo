use std::ffi::{CStr, c_char, c_int, c_ulong, c_void};
use std::fs::File;
use std::path::Path;
use std::sync::OnceLock;

use libloading::Library;
use tracing::{debug, info};

use super::{
    Handle, Lib, OpenGlDrmParams, RawEvent, RenderContext, RenderParam, UpdateFn, describe,
};
use crate::embedded::system::{self, System};

unsafe extern "C" {
    fn mpv_client_api_version() -> c_ulong;
    fn mpv_error_string(error: c_int) -> *const c_char;
    fn mpv_create() -> *mut Handle;
    fn mpv_initialize(handle: *mut Handle) -> c_int;
    fn mpv_terminate_destroy(handle: *mut Handle);
    fn mpv_set_option_string(
        handle: *mut Handle,
        name: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn mpv_set_property_string(
        handle: *mut Handle,
        name: *const c_char,
        value: *const c_char,
    ) -> c_int;
    fn mpv_set_property_async(
        handle: *mut Handle,
        id: u64,
        name: *const c_char,
        format: c_int,
        data: *mut c_void,
    ) -> c_int;
    fn mpv_command(handle: *mut Handle, args: *mut *const c_char) -> c_int;
    fn mpv_command_async(handle: *mut Handle, id: u64, args: *mut *const c_char) -> c_int;
    fn mpv_observe_property(
        handle: *mut Handle,
        id: u64,
        name: *const c_char,
        format: c_int,
    ) -> c_int;
    fn mpv_request_log_messages(handle: *mut Handle, level: *const c_char) -> c_int;
    fn mpv_wait_event(handle: *mut Handle, timeout: f64) -> *mut RawEvent;
    fn mpv_render_context_create(
        context: *mut *mut RenderContext,
        handle: *mut Handle,
        params: *mut RenderParam,
    ) -> c_int;
    fn mpv_render_context_set_update_callback(
        context: *mut RenderContext,
        callback: Option<UpdateFn>,
        data: *mut c_void,
    );
    fn mpv_render_context_update(context: *mut RenderContext) -> u64;
    fn mpv_render_context_render(context: *mut RenderContext, params: *mut RenderParam) -> c_int;
    fn mpv_render_context_free(context: *mut RenderContext);
}

pub(super) fn lib() -> Lib {
    let version = unsafe { mpv_client_api_version() };
    info!(api = %format!("{}.{}", version >> 16, version & 0xffff), "built-in libmpv");
    Lib {
        error_string: mpv_error_string,
        create: mpv_create,
        initialize: mpv_initialize,
        terminate_destroy: mpv_terminate_destroy,
        set_option_string: mpv_set_option_string,
        set_property_string: mpv_set_property_string,
        set_property_async: mpv_set_property_async,
        command: mpv_command,
        command_async: mpv_command_async,
        observe_property: mpv_observe_property,
        request_log_messages: mpv_request_log_messages,
        wait_event: mpv_wait_event,
        render_context_create: mpv_render_context_create,
        render_context_set_update_callback: mpv_render_context_set_update_callback,
        render_context_update: mpv_render_context_update,
        render_context_render: mpv_render_context_render,
        render_context_free: mpv_render_context_free,
        _library: None,
    }
}

pub(super) fn options() -> &'static [(&'static str, String)] {
    static OPTIONS: OnceLock<Vec<(&str, String)>> = OnceLock::new();
    OPTIONS.get_or_init(|| {
        let system = System {
            pulse: loads("libpulse.so.0"),
            alsa: loads("libasound.so.2"),
            vaapi: loads("libEGL.so.1") && loads("libva.so.2") && loads("libva-drm.so.2"),
            fontconfig: loads("libfontconfig.so.1"),
        };
        let ca_file = system::ca_file(std::env::var("SSL_CERT_FILE").ok(), |path| {
            Path::new(path).is_file()
        });
        info!(?system, ca_file, "system libraries for playback");
        system::options(system, ca_file)
    })
}

fn loads(name: &str) -> bool {
    match unsafe { Library::new(name) } {
        Ok(_) => true,
        Err(err) => {
            debug!(library = name, err = %describe(&err), "not available");
            false
        }
    }
}

#[derive(Debug)]
pub(crate) struct RenderNode {
    params: OpenGlDrmParams,
    _file: File,
}

impl RenderNode {
    pub(crate) fn of_current_display() -> Option<Self> {
        use std::os::fd::AsRawFd;

        let path = node_path()?;
        match File::options().read(true).write(true).open(&path) {
            Ok(file) => Some(Self {
                params: OpenGlDrmParams {
                    fd: -1,
                    crtc_id: 0,
                    connector_id: 0,
                    atomic_request: std::ptr::null_mut(),
                    render_fd: file.as_raw_fd(),
                },
                _file: file,
            }),
            Err(err) => {
                debug!(path, %err, "render node not opened");
                None
            }
        }
    }

    pub(crate) fn params(&mut self) -> *mut c_void {
        std::ptr::from_mut(&mut self.params).cast()
    }
}

fn node_path() -> Option<String> {
    type GetProcAddress = unsafe extern "C" fn(*const c_char) -> *mut c_void;
    type GetCurrentDisplay = unsafe extern "C" fn() -> *mut c_void;
    type QueryDisplayAttrib = unsafe extern "C" fn(*mut c_void, c_int, *mut isize) -> u32;
    type QueryDeviceString = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
    const DEVICE: c_int = 0x322C;
    const DRM_RENDER_NODE_FILE: c_int = 0x3377;

    unsafe {
        let egl = Library::new("libEGL.so.1").ok()?;
        let current_display = egl
            .get::<GetCurrentDisplay>(b"eglGetCurrentDisplay\0")
            .ok()?;
        let proc_address = egl.get::<GetProcAddress>(b"eglGetProcAddress\0").ok()?;
        let display = current_display();
        if display.is_null() {
            return None;
        }
        let attrib = proc_address(c"eglQueryDisplayAttribEXT".as_ptr());
        let string = proc_address(c"eglQueryDeviceStringEXT".as_ptr());
        if attrib.is_null() || string.is_null() {
            return None;
        }
        let attrib = std::mem::transmute::<*mut c_void, QueryDisplayAttrib>(attrib);
        let string = std::mem::transmute::<*mut c_void, QueryDeviceString>(string);
        let mut device = 0_isize;
        if attrib(display, DEVICE, &raw mut device) == 0 || device == 0 {
            return None;
        }
        let path = string(
            std::ptr::with_exposed_provenance_mut(device.cast_unsigned()),
            DRM_RENDER_NODE_FILE,
        );
        if path.is_null() {
            return None;
        }
        CStr::from_ptr(path).to_str().ok().map(str::to_owned)
    }
}
