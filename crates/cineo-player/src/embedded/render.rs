#![expect(unsafe_code, reason = "FFI to libmpv; ADR-0014, docs/SECURITY.md")]

use std::ffi::{CStr, c_char, c_int, c_void};
use std::ptr::NonNull;
use std::sync::Arc;

use tracing::debug;

use super::ffi::{self, Core, Lib, OpenGlFbo, OpenGlInitParams, RenderContext, RenderParam};
use crate::PlayerError;

pub type ProcAddress = Arc<dyn Fn(&CStr) -> *const c_void + Send + Sync>;

pub type OnFrame = Box<dyn Fn() + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Display {
    Wayland(NonNull<c_void>),
    X11(NonNull<c_void>),
}

unsafe impl Send for Display {}
unsafe impl Sync for Display {}

pub struct Renderer {
    context: *mut RenderContext,
    core: Arc<Core>,
    _proc: Box<ProcAddress>,
    _on_frame: Box<OnFrame>,
    offscreen: Option<Offscreen>,
    #[cfg(target_os = "linux")]
    _render_node: Option<ffi::linux::RenderNode>,
}

impl std::fmt::Debug for Renderer {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renderer").finish_non_exhaustive()
    }
}

unsafe impl Send for Renderer {}
unsafe impl Sync for Renderer {}

unsafe extern "C" fn proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    unsafe {
        let resolve = &*ctx.cast::<ProcAddress>();
        resolve(CStr::from_ptr(name)).cast_mut()
    }
}

unsafe extern "C" fn frame_ready(ctx: *mut c_void) {
    unsafe { (*ctx.cast::<OnFrame>())() };
}

const GL_VERSION: u32 = 0x1F02;
const GL_TEXTURE_2D: u32 = 0x0DE1;
const GL_TEXTURE_BINDING_2D: u32 = 0x8069;
const GL_TEXTURE_MIN_FILTER: u32 = 0x2801;
const GL_TEXTURE_MAG_FILTER: u32 = 0x2800;
const GL_NEAREST: u32 = 0x2600;
const GL_RGBA: u32 = 0x1908;
const GL_RGBA8: u32 = 0x8058;
const GL_UNSIGNED_BYTE: u32 = 0x1401;
const GL_PIXEL_UNPACK_BUFFER: u32 = 0x88EC;
const GL_PIXEL_UNPACK_BUFFER_BINDING: u32 = 0x88EF;
const GL_FRAMEBUFFER: u32 = 0x8D40;
const GL_READ_FRAMEBUFFER: u32 = 0x8CA8;
const GL_DRAW_FRAMEBUFFER: u32 = 0x8CA9;
const GL_FRAMEBUFFER_BINDING: u32 = 0x8CA6;
const GL_COLOR_ATTACHMENT0: u32 = 0x8CE0;
const GL_FRAMEBUFFER_COMPLETE: u32 = 0x8CD5;
const GL_COLOR_BUFFER_BIT: u32 = 0x4000;
const GL_SCISSOR_TEST: u32 = 0x0C11;

type GenNames = unsafe extern "system" fn(c_int, *mut u32);
type DeleteNames = unsafe extern "system" fn(c_int, *const u32);
type BindName = unsafe extern "system" fn(u32, u32);
type FramebufferTexture2d = unsafe extern "system" fn(u32, u32, u32, u32, c_int);
type CheckFramebufferStatus = unsafe extern "system" fn(u32) -> u32;
type TexImage2d =
    unsafe extern "system" fn(u32, c_int, c_int, c_int, c_int, c_int, u32, u32, *const c_void);
type TexParameteri = unsafe extern "system" fn(u32, u32, c_int);
type BlitFramebuffer =
    unsafe extern "system" fn(c_int, c_int, c_int, c_int, c_int, c_int, c_int, c_int, u32, u32);
type GetIntegerv = unsafe extern "system" fn(u32, *mut c_int);
type GetString = unsafe extern "system" fn(u32) -> *const c_char;
type IsEnabled = unsafe extern "system" fn(u32) -> u8;
type Capability = unsafe extern "system" fn(u32);

struct Gl {
    gen_framebuffers: GenNames,
    delete_framebuffers: DeleteNames,
    bind_framebuffer: BindName,
    framebuffer_texture_2d: FramebufferTexture2d,
    check_framebuffer_status: CheckFramebufferStatus,
    gen_textures: GenNames,
    delete_textures: DeleteNames,
    bind_texture: BindName,
    bind_buffer: BindName,
    tex_image_2d: TexImage2d,
    tex_parameteri: TexParameteri,
    blit_framebuffer: BlitFramebuffer,
    get_integerv: GetIntegerv,
    is_enabled: IsEnabled,
    enable: Capability,
    disable: Capability,
}

fn gl_major(version: &str) -> Option<u32> {
    let version = version.strip_prefix("OpenGL ES ").unwrap_or(version);
    version.split('.').next()?.trim().parse().ok()
}

impl Gl {
    unsafe fn load(resolve: &ProcAddress) -> Option<Self> {
        macro_rules! gl {
            ($name:literal, $kind:ty) => {{
                let address = resolve($name);
                if address.is_null() {
                    return None;
                }
                unsafe { std::mem::transmute::<*const c_void, $kind>(address) }
            }};
        }
        let get_string = gl!(c"glGetString", GetString);
        let version = unsafe { get_string(GL_VERSION) };
        if version.is_null() {
            return None;
        }
        let version = unsafe { CStr::from_ptr(version) }.to_string_lossy();
        if gl_major(&version).is_none_or(|major| major < 3) {
            debug!(%version, "OpenGL has no framebuffer blit; video draws on every repaint");
            return None;
        }
        Some(Self {
            gen_framebuffers: gl!(c"glGenFramebuffers", GenNames),
            delete_framebuffers: gl!(c"glDeleteFramebuffers", DeleteNames),
            bind_framebuffer: gl!(c"glBindFramebuffer", BindName),
            framebuffer_texture_2d: gl!(c"glFramebufferTexture2D", FramebufferTexture2d),
            check_framebuffer_status: gl!(c"glCheckFramebufferStatus", CheckFramebufferStatus),
            gen_textures: gl!(c"glGenTextures", GenNames),
            delete_textures: gl!(c"glDeleteTextures", DeleteNames),
            bind_texture: gl!(c"glBindTexture", BindName),
            bind_buffer: gl!(c"glBindBuffer", BindName),
            tex_image_2d: gl!(c"glTexImage2D", TexImage2d),
            tex_parameteri: gl!(c"glTexParameteri", TexParameteri),
            blit_framebuffer: gl!(c"glBlitFramebuffer", BlitFramebuffer),
            get_integerv: gl!(c"glGetIntegerv", GetIntegerv),
            is_enabled: gl!(c"glIsEnabled", IsEnabled),
            enable: gl!(c"glEnable", Capability),
            disable: gl!(c"glDisable", Capability),
        })
    }

    fn binding(&self, name: u32) -> u32 {
        let mut value: c_int = 0;
        unsafe { (self.get_integerv)(name, &raw mut value) };
        value.cast_unsigned()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Paint {
    Reuse,
    Render,
    Resize,
}

fn paint(cached: Option<(c_int, c_int)>, size: (c_int, c_int), flags: u64) -> Paint {
    match cached {
        Some(cached) if cached == size => {
            if flags & ffi::RENDER_UPDATE_FRAME == 0 {
                Paint::Reuse
            } else {
                Paint::Render
            }
        }
        _ => Paint::Resize,
    }
}

struct Target {
    fbo: u32,
    texture: u32,
    size: (c_int, c_int),
}

struct Offscreen {
    gl: Gl,
    target: Option<Target>,
}

impl Offscreen {
    fn size(&self) -> Option<(c_int, c_int)> {
        self.target.as_ref().map(|target| target.size)
    }

    fn fbo(&self) -> Option<u32> {
        self.target.as_ref().map(|target| target.fbo)
    }

    fn resize(&mut self, width: c_int, height: c_int) -> Option<u32> {
        self.release();
        let gl = &self.gl;
        let (mut texture, mut fbo) = (0, 0);
        let complete = unsafe {
            let previous_texture = gl.binding(GL_TEXTURE_BINDING_2D);
            let previous_unpack = gl.binding(GL_PIXEL_UNPACK_BUFFER_BINDING);
            let previous_fbo = gl.binding(GL_FRAMEBUFFER_BINDING);
            (gl.gen_textures)(1, &raw mut texture);
            (gl.bind_texture)(GL_TEXTURE_2D, texture);
            (gl.tex_parameteri)(
                GL_TEXTURE_2D,
                GL_TEXTURE_MIN_FILTER,
                GL_NEAREST.cast_signed(),
            );
            (gl.tex_parameteri)(
                GL_TEXTURE_2D,
                GL_TEXTURE_MAG_FILTER,
                GL_NEAREST.cast_signed(),
            );
            (gl.bind_buffer)(GL_PIXEL_UNPACK_BUFFER, 0);
            (gl.tex_image_2d)(
                GL_TEXTURE_2D,
                0,
                GL_RGBA8.cast_signed(),
                width,
                height,
                0,
                GL_RGBA,
                GL_UNSIGNED_BYTE,
                std::ptr::null(),
            );
            (gl.bind_buffer)(GL_PIXEL_UNPACK_BUFFER, previous_unpack);
            (gl.bind_texture)(GL_TEXTURE_2D, previous_texture);
            (gl.gen_framebuffers)(1, &raw mut fbo);
            (gl.bind_framebuffer)(GL_FRAMEBUFFER, fbo);
            (gl.framebuffer_texture_2d)(
                GL_FRAMEBUFFER,
                GL_COLOR_ATTACHMENT0,
                GL_TEXTURE_2D,
                texture,
                0,
            );
            let status = (gl.check_framebuffer_status)(GL_FRAMEBUFFER);
            (gl.bind_framebuffer)(GL_FRAMEBUFFER, previous_fbo);
            status == GL_FRAMEBUFFER_COMPLETE
        };
        self.target = Some(Target {
            fbo,
            texture,
            size: (width, height),
        });
        if complete {
            Some(fbo)
        } else {
            self.release();
            None
        }
    }

    fn blit(&self, to: u32) {
        let Some(target) = &self.target else {
            return;
        };
        let gl = &self.gl;
        let (width, height) = target.size;
        unsafe {
            let scissor = (gl.is_enabled)(GL_SCISSOR_TEST) != 0;
            if scissor {
                (gl.disable)(GL_SCISSOR_TEST);
            }
            (gl.bind_framebuffer)(GL_READ_FRAMEBUFFER, target.fbo);
            (gl.bind_framebuffer)(GL_DRAW_FRAMEBUFFER, to);
            (gl.blit_framebuffer)(
                0,
                0,
                width,
                height,
                0,
                0,
                width,
                height,
                GL_COLOR_BUFFER_BIT,
                GL_NEAREST,
            );
            (gl.bind_framebuffer)(GL_FRAMEBUFFER, to);
            if scissor {
                (gl.enable)(GL_SCISSOR_TEST);
            }
        }
    }

    fn release(&mut self) {
        if let Some(target) = self.target.take() {
            unsafe {
                (self.gl.delete_framebuffers)(1, &raw const target.fbo);
                (self.gl.delete_textures)(1, &raw const target.texture);
            }
        }
    }
}

impl Drop for Offscreen {
    fn drop(&mut self) {
        self.release();
    }
}

fn render(lib: &Lib, context: *mut RenderContext, fbo: OpenGlFbo, flip: bool) {
    let mut target = fbo;
    let mut flip = c_int::from(flip);
    let mut block: c_int = 0;
    let mut params = [
        RenderParam {
            kind: ffi::RENDER_PARAM_OPENGL_FBO,
            data: std::ptr::from_mut(&mut target).cast(),
        },
        RenderParam {
            kind: ffi::RENDER_PARAM_FLIP_Y,
            data: std::ptr::from_mut(&mut flip).cast(),
        },
        RenderParam {
            kind: ffi::RENDER_PARAM_BLOCK_FOR_TARGET_TIME,
            data: std::ptr::from_mut(&mut block).cast(),
        },
        RenderParam {
            kind: ffi::RENDER_PARAM_INVALID,
            data: std::ptr::null_mut(),
        },
    ];
    unsafe { (lib.render_context_render)(context, params.as_mut_ptr()) };
}

impl Renderer {
    pub(crate) fn new(
        core: Arc<Core>,
        get_proc_address: ProcAddress,
        on_frame: OnFrame,
        display: Option<Display>,
    ) -> Result<Self, PlayerError> {
        let lib = core.lib();
        let proc = Box::new(get_proc_address);
        let on_frame = Box::new(on_frame);
        let mut init = OpenGlInitParams {
            get_proc_address: Some(proc_address),
            get_proc_address_ctx: std::ptr::from_ref::<ProcAddress>(&proc).cast_mut().cast(),
        };
        #[cfg(target_os = "linux")]
        let mut render_node = lib
            .is_built_in()
            .then(ffi::linux::RenderNode::of_current_display)
            .flatten();
        let mut params = [
            RenderParam {
                kind: ffi::RENDER_PARAM_API_TYPE,
                data: ffi::RENDER_API_TYPE_OPENGL.as_ptr().cast_mut().cast(),
            },
            RenderParam {
                kind: ffi::RENDER_PARAM_OPENGL_INIT_PARAMS,
                data: std::ptr::from_mut(&mut init).cast(),
            },
            match display {
                Some(Display::Wayland(display)) => RenderParam {
                    kind: ffi::RENDER_PARAM_WL_DISPLAY,
                    data: display.as_ptr(),
                },
                Some(Display::X11(display)) => RenderParam {
                    kind: ffi::RENDER_PARAM_X11_DISPLAY,
                    data: display.as_ptr(),
                },
                None => RenderParam {
                    kind: ffi::RENDER_PARAM_INVALID,
                    data: std::ptr::null_mut(),
                },
            },
            RenderParam {
                kind: ffi::RENDER_PARAM_INVALID,
                data: std::ptr::null_mut(),
            },
        ];
        #[cfg(target_os = "linux")]
        if let Some(node) = &mut render_node {
            params[2] = RenderParam {
                kind: ffi::RENDER_PARAM_DRM_DISPLAY_V2,
                data: node.params(),
            };
        }
        let offscreen = unsafe { Gl::load(&proc) }.map(|gl| Offscreen { gl, target: None });
        let mut context = std::ptr::null_mut();
        let code = unsafe {
            (lib.render_context_create)(&raw mut context, core.handle(), params.as_mut_ptr())
        };
        if code < 0 || context.is_null() {
            return Err(PlayerError::Render(format!(
                "mpv could not draw with this OpenGL context (error {code})"
            )));
        }
        unsafe {
            (lib.render_context_set_update_callback)(
                context,
                Some(frame_ready),
                std::ptr::from_ref::<OnFrame>(&on_frame).cast_mut().cast(),
            );
        }
        Ok(Self {
            context,
            core,
            _proc: proc,
            _on_frame: on_frame,
            offscreen,
            #[cfg(target_os = "linux")]
            _render_node: render_node,
        })
    }

    pub fn draw(&mut self, fbo: u32, width: u32, height: u32) {
        let lib = self.core.lib();
        let (Ok(target), Ok(w), Ok(h)) = (
            c_int::try_from(fbo),
            c_int::try_from(width),
            c_int::try_from(height),
        ) else {
            return;
        };
        if w == 0 || h == 0 {
            return;
        }
        let flags = unsafe { (lib.render_context_update)(self.context) };
        let flip = fbo == 0;
        if let Some(offscreen) = &mut self.offscreen {
            let into = match paint(offscreen.size(), (w, h), flags) {
                Paint::Reuse => None,
                Paint::Render => offscreen.fbo(),
                Paint::Resize => offscreen.resize(w, h),
            };
            if offscreen.size().is_some() {
                if let Some(into) = into.and_then(|into| c_int::try_from(into).ok()) {
                    render(lib, self.context, fbo_target(into, w, h, GL_RGBA8), flip);
                }
                offscreen.blit(fbo);
                return;
            }
            debug!("the video framebuffer is incomplete; video draws on every repaint");
            self.offscreen = None;
        }
        render(lib, self.context, fbo_target(target, w, h, 0), flip);
    }
}

fn fbo_target(fbo: c_int, w: c_int, h: c_int, internal_format: u32) -> OpenGlFbo {
    OpenGlFbo {
        fbo,
        w,
        h,
        internal_format: internal_format.cast_signed(),
    }
}

impl Drop for Renderer {
    fn drop(&mut self) {
        unsafe { (self.core.lib().render_context_free)(self.context) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cached_frame_is_reused_until_mpv_has_a_new_one() {
        let size = (1920, 1080);
        assert_eq!(paint(Some(size), size, 0), Paint::Reuse);
        assert_eq!(
            paint(Some(size), size, ffi::RENDER_UPDATE_FRAME),
            Paint::Render
        );
        assert_eq!(paint(Some(size), size, 2), Paint::Reuse);
    }

    #[test]
    fn a_missing_or_resized_cache_is_rebuilt_and_drawn() {
        assert_eq!(paint(None, (1280, 720), 0), Paint::Resize);
        assert_eq!(paint(Some((1280, 720)), (1920, 1080), 0), Paint::Resize);
        assert_eq!(
            paint(Some((1280, 720)), (1280, 721), ffi::RENDER_UPDATE_FRAME),
            Paint::Resize
        );
    }

    #[test]
    fn the_major_opengl_version_is_read_from_desktop_and_es_strings() {
        assert_eq!(gl_major("4.6 (Core Profile) Mesa 26.1.2"), Some(4));
        assert_eq!(gl_major("3.0 Mesa 25.0"), Some(3));
        assert_eq!(gl_major("OpenGL ES 3.2 Mesa 26.1.2"), Some(3));
        assert_eq!(gl_major("2.1 Metal - 89.3"), Some(2));
        assert_eq!(gl_major("OpenGL ES-CM 1.1"), None);
        assert_eq!(gl_major(""), None);
    }
}
