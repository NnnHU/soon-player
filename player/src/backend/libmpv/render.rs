use std::ffi::{c_char, c_void, CStr};
use std::sync::Arc;

use glutin::display::{Display, GlDisplay};

use super::ffi::*;

pub type Notify = Arc<dyn Fn() + Send + Sync + 'static>;

struct ProcCtx(Arc<Display>);
struct NotifyCtx(Notify);

unsafe extern "C" fn gl_proc_address(ctx: *mut c_void, name: *const c_char) -> *mut c_void {
    if ctx.is_null() || name.is_null() {
        return std::ptr::null_mut();
    }
    let ctx = unsafe { &*(ctx as *const ProcCtx) };
    ctx.0.get_proc_address(unsafe { CStr::from_ptr(name) }).cast_mut().cast()
}

unsafe extern "C" fn update_callback(ctx: *mut c_void) {
    if !ctx.is_null() {
        (unsafe { &*(ctx as *const NotifyCtx) }.0)();
    }
}

pub struct GlRenderContext {
    ctx: *mut MpvRenderContext,
    set_update_callback: unsafe extern "C" fn(*mut MpvRenderContext, RenderUpdateFn, *mut c_void),
    free: unsafe extern "C" fn(*mut MpvRenderContext),
    proc_ctx: Box<ProcCtx>,
    update_ctx: Box<NotifyCtx>,
}

impl GlRenderContext {
    pub unsafe fn new(
        api: &Api,
        handle: *mut MpvHandle,
        display: Arc<Display>,
        notify: Notify,
    ) -> Result<Self, String> {
        let mut proc_ctx = Box::new(ProcCtx(display));
        let update_ctx = Box::new(NotifyCtx(notify));
        let mut init = MpvOpenglInitParams {
            get_proc_address: Some(gl_proc_address),
            get_proc_address_ctx: (&mut *proc_ctx as *mut ProcCtx).cast(),
        };
        let api_type = b"opengl\0";
        let mut params = [
            MpvRenderParam { type_: MPV_RENDER_PARAM_API_TYPE, data: api_type.as_ptr().cast_mut().cast() },
            MpvRenderParam { type_: MPV_RENDER_PARAM_OPENGL_INIT_PARAMS, data: (&mut init as *mut MpvOpenglInitParams).cast() },
            MpvRenderParam { type_: MPV_RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        let mut ctx = std::ptr::null_mut();
        let code = unsafe { (api.render_context_create)(&mut ctx, handle, params.as_mut_ptr()) };
        if code < 0 {
            return Err(format!("创建 libmpv OpenGL render context 失败：{}", unsafe { api.error_text(code) }));
        }
        let render = Self {
            ctx,
            set_update_callback: api.render_context_set_update_callback,
            free: api.render_context_free,
            proc_ctx,
            update_ctx,
        };
        unsafe {
            (render.set_update_callback)(
                render.ctx,
                Some(update_callback),
                (&*render.update_ctx as *const NotifyCtx).cast_mut().cast(),
            );
        }
        Ok(render)
    }

    pub unsafe fn render(&self, api: &Api, fbo: i32, width: i32, height: i32) -> Result<(), String> {
        let mut fbo = MpvOpenglFbo { fbo, w: width.max(1), h: height.max(1), internal_format: 0 };
        let (mut flip_y, mut block_for_target_time) = (1i32, 0i32);
        let mut params = [
            MpvRenderParam { type_: MPV_RENDER_PARAM_OPENGL_FBO, data: (&mut fbo as *mut MpvOpenglFbo).cast() },
            MpvRenderParam { type_: MPV_RENDER_PARAM_FLIP_Y, data: (&mut flip_y as *mut i32).cast() },
            MpvRenderParam { type_: MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME, data: (&mut block_for_target_time as *mut i32).cast() },
            MpvRenderParam { type_: MPV_RENDER_PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        let code = unsafe { (api.render_context_render)(self.ctx, params.as_mut_ptr()) };
        if code < 0 { Err(unsafe { api.error_text(code) }) } else { Ok(()) }
    }

    pub unsafe fn report_swap(&self, api: &Api) {
        unsafe { (api.render_context_report_swap)(self.ctx) };
    }
}

impl Drop for GlRenderContext {
    fn drop(&mut self) {
        unsafe {
            (self.set_update_callback)(self.ctx, None, std::ptr::null_mut());
            (self.free)(self.ctx);
        }
        let _ = (&self.proc_ctx, &self.update_ctx);
    }
}
