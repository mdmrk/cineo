use std::ffi::{CStr, c_char, c_int, c_void};
use std::fs::File;

use libloading::Library;
use tracing::debug;

use super::OpenGlDrmParams;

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
