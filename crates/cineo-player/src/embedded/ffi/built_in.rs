use std::ffi::{c_char, c_int, c_ulong, c_void};

use tracing::info;

use super::{Handle, Lib, RawEvent, RenderContext, RenderParam, UpdateFn};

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
