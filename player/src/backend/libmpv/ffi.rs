#![allow(non_camel_case_types, dead_code)]

use libloading::Library;
use std::ffi::{c_char, c_int, c_void};

pub enum MpvHandle {}
pub enum MpvRenderContext {}

pub type MpvFormat = c_int;
pub const MPV_FORMAT_STRING: MpvFormat = 1;
pub const MPV_FORMAT_FLAG: MpvFormat = 3;
pub const MPV_FORMAT_INT64: MpvFormat = 4;
pub const MPV_FORMAT_DOUBLE: MpvFormat = 5;

pub type MpvEventId = c_int;
pub const MPV_EVENT_NONE: MpvEventId = 0;
pub const MPV_EVENT_SHUTDOWN: MpvEventId = 1;
pub const MPV_EVENT_LOG_MESSAGE: MpvEventId = 2;
pub const MPV_EVENT_COMMAND_REPLY: MpvEventId = 5;
pub const MPV_EVENT_END_FILE: MpvEventId = 7;
pub const MPV_EVENT_FILE_LOADED: MpvEventId = 8;
pub const MPV_EVENT_PROPERTY_CHANGE: MpvEventId = 22;

pub type MpvRenderParamType = c_int;
pub const MPV_RENDER_PARAM_INVALID: MpvRenderParamType = 0;
pub const MPV_RENDER_PARAM_API_TYPE: MpvRenderParamType = 1;
pub const MPV_RENDER_PARAM_OPENGL_INIT_PARAMS: MpvRenderParamType = 2;
pub const MPV_RENDER_PARAM_OPENGL_FBO: MpvRenderParamType = 3;
pub const MPV_RENDER_PARAM_FLIP_Y: MpvRenderParamType = 4;
pub const MPV_RENDER_PARAM_BLOCK_FOR_TARGET_TIME: MpvRenderParamType = 12;

#[repr(C)]
pub struct MpvEvent { pub event_id: MpvEventId, pub error: c_int, pub reply_userdata: u64, pub data: *mut c_void }

#[repr(C)]
pub struct MpvEventProperty { pub name: *const c_char, pub format: MpvFormat, pub data: *mut c_void }

#[repr(C)]
pub struct MpvEventEndFile {
    pub reason: c_int, pub error: c_int, pub playlist_entry_id: i64,
    pub playlist_insert_id: i64, pub playlist_insert_num_entries: c_int,
}

/// `reason` of `MpvEventEndFile` when the file could not be played.
pub const MPV_END_FILE_REASON_ERROR: c_int = 4;

#[repr(C)]
pub struct MpvEventLogMessage {
    pub prefix: *const c_char, pub level: *const c_char, pub text: *const c_char, pub log_level: c_int,
}

#[repr(C)]
pub struct MpvRenderParam { pub type_: MpvRenderParamType, pub data: *mut c_void }

#[repr(C)]
pub struct MpvOpenglInitParams {
    pub get_proc_address: Option<unsafe extern "C" fn(*mut c_void, *const c_char) -> *mut c_void>,
    pub get_proc_address_ctx: *mut c_void,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct MpvOpenglFbo { pub fbo: c_int, pub w: c_int, pub h: c_int, pub internal_format: c_int }

pub type RenderUpdateFn = Option<unsafe extern "C" fn(*mut c_void)>;

/// The client calls Soon Player uses. Sync `mpv_get_property`/`mpv_command` are left
/// out on purpose: they block the caller on the mpv core.
#[derive(Clone, Copy)]
pub struct Api {
    pub create: unsafe extern "C" fn() -> *mut MpvHandle,
    pub initialize: unsafe extern "C" fn(*mut MpvHandle) -> c_int,
    pub terminate_destroy: unsafe extern "C" fn(*mut MpvHandle),
    pub set_option_string: unsafe extern "C" fn(*mut MpvHandle, *const c_char, *const c_char) -> c_int,
    pub command_async: unsafe extern "C" fn(*mut MpvHandle, u64, *const *const c_char) -> c_int,
    pub observe_property:
        unsafe extern "C" fn(*mut MpvHandle, u64, *const c_char, MpvFormat) -> c_int,
    pub wait_event: unsafe extern "C" fn(*mut MpvHandle, f64) -> *mut MpvEvent,
    pub wakeup: unsafe extern "C" fn(*mut MpvHandle),
    pub request_log_messages: unsafe extern "C" fn(*mut MpvHandle, *const c_char) -> c_int,
    pub error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    pub render_context_create:
        unsafe extern "C" fn(*mut *mut MpvRenderContext, *mut MpvHandle, *mut MpvRenderParam) -> c_int,
    pub render_context_set_update_callback:
        unsafe extern "C" fn(*mut MpvRenderContext, RenderUpdateFn, *mut c_void),
    pub render_context_render:
        unsafe extern "C" fn(*mut MpvRenderContext, *mut MpvRenderParam) -> c_int,
    pub render_context_report_swap: unsafe extern "C" fn(*mut MpvRenderContext),
    pub render_context_free: unsafe extern "C" fn(*mut MpvRenderContext),
}

impl Api {
    pub unsafe fn load() -> Result<(Self, Library), String> {
        let mut candidates: Vec<&str> = Vec::new();
        #[cfg(target_os = "linux")]
        candidates.extend(["libmpv.so.2", "libmpv.so.1", "libmpv.so"]);
        #[cfg(target_os = "macos")]
        candidates.extend([
            "libmpv.dylib",
            "libmpv.2.dylib",
            "/opt/homebrew/lib/libmpv.dylib",
            "/usr/local/lib/libmpv.dylib",
        ]);
        #[cfg(target_os = "windows")]
        candidates.extend(["mpv-2.dll", "libmpv-2.dll", "libmpv.dll", "mpv.dll"]);

        let mut last_error = String::new();
        for candidate in candidates {
            match unsafe { Library::new(candidate) } {
                Ok(lib) => match unsafe { Self::from_library(&lib) } {
                    Ok(api) => return Ok((api, lib)),
                    Err(error) => last_error = error,
                },
                Err(error) => last_error = error.to_string(),
            }
        }
        #[cfg(target_os = "windows")]
        return Err(format!(
            "无法加载 libmpv（未找到 mpv-2.dll / libmpv-2.dll）。\n请将官方 mpv Windows 构建中的 mpv-2.dll 或 libmpv-2.dll 放在程序同目录或系统 PATH 中。\n最后错误：{last_error}"
        ));
        #[cfg(not(target_os = "windows"))]
        Err(format!(
            "无法加载 libmpv（尝试了 Linux: libmpv.so.2 / macOS: libmpv.dylib）。\n最后错误：{last_error}"
        ))
    }

    unsafe fn from_library(lib: &Library) -> Result<Self, String> {
        macro_rules! sym {
            ($name:literal) => {
                unsafe {
                    lib.get(concat!($name, "\0").as_bytes())
                        .map(|s| *s)
                        .map_err(|e| format!("缺少符号 {}: {e}", $name))?
                }
            };
        }
        Ok(Self {
            create: sym!("mpv_create"),
            initialize: sym!("mpv_initialize"),
            terminate_destroy: sym!("mpv_terminate_destroy"),
            set_option_string: sym!("mpv_set_option_string"),
            command_async: sym!("mpv_command_async"),
            observe_property: sym!("mpv_observe_property"),
            wait_event: sym!("mpv_wait_event"),
            wakeup: sym!("mpv_wakeup"),
            request_log_messages: sym!("mpv_request_log_messages"),
            error_string: sym!("mpv_error_string"),
            render_context_create: sym!("mpv_render_context_create"),
            render_context_set_update_callback: sym!("mpv_render_context_set_update_callback"),
            render_context_render: sym!("mpv_render_context_render"),
            render_context_report_swap: sym!("mpv_render_context_report_swap"),
            render_context_free: sym!("mpv_render_context_free"),
        })
    }

    pub unsafe fn error_text(&self, code: c_int) -> String {
        let ptr = unsafe { (self.error_string)(code) };
        if ptr.is_null() {
            format!("mpv error {code}")
        } else {
            unsafe { std::ffi::CStr::from_ptr(ptr) }
                .to_string_lossy()
                .into_owned()
        }
    }
}
