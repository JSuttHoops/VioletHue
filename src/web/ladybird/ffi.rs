//! The subset of violet-ladybird/shim/violet_webview.h used by VioletHue.
//! Pointer/length strings here are byte spans, not NUL-terminated strings.
use std::ffi::{c_char, c_int, c_void};
pub type Handle = *mut c_void;
pub type State = *mut c_void;
pub type Text = unsafe extern "C" fn(State, *const c_char, usize);
pub type Paint = unsafe extern "C" fn(State, *const u8, u32, u32, u32);
pub type Keyboard = unsafe extern "C" fn(State, c_int);
pub type Notice = unsafe extern "C" fn(State, u32, *const c_char, usize);

#[repr(C)]
pub struct Callbacks {
    pub state: State,
    pub paint: Paint,
    pub url: Text,
    pub title: Text,
    pub start: Text,
    pub finish: Text,
}

pub const MEMORY_ONLY: u32 = 1;
#[repr(C)]
pub struct Config {
    pub size: u32,
    pub flags: u32,
    pub resources: *const c_char,
    pub libexec: *const c_char,
    pub data: *const c_char,
    pub fonts: *const c_char,
    pub ca_file: *const c_char,
    pub dns: *const c_char,
    pub args: *const *const c_char,
    pub arg_count: u32,
}

#[cfg(violet_guest)]
unsafe extern "C" {
    fn dlopen(path: *const c_char, flags: c_int) -> *mut c_void;
    fn dlsym(lib: *mut c_void, name: *const c_char) -> *mut c_void;
}

// Describe each ABI function once. The complete table must resolve before
// we invoke the first method. The immutable library stays loaded until exit,
// since both callbacks and Ladybird's event queues retain code pointers.
#[cfg(violet_guest)]
macro_rules! imports {
    ($(pub fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        struct Api { $($name: unsafe extern "C" fn($($ty),*) $(-> $ret)?,)* }
        static API: std::sync::OnceLock<Result<Api, &'static str>> = std::sync::OnceLock::new();

        pub fn attach() -> Result<(), &'static str> {
            API.get_or_init(|| {
                const RTLD_NOW: c_int = 2;
                // SAFETY: The absolute path is in the read-only app bundle.
                // No environment, website or user input selects the module.
                let lib = unsafe { dlopen(c"/apps/violethue/lib/libviolet_webview.so".as_ptr(), RTLD_NOW) };
                if lib.is_null() {
                    return Err("Couldn’t load Ladybird. Reinstall VioletHue.");
                }
                $(
                    let $name = unsafe { dlsym(lib, concat!(stringify!($name), "\0").as_ptr().cast()) };
                    if $name.is_null() {
                        return Err("Incompatible Ladybird. Reinstall VioletHue.");
                    }
                )*
                // SAFETY: POSIX dlsym returns a function address for each
                // checked export. The declarations mirror the pinned shim.
                Ok(Api { $($name: unsafe { std::mem::transmute::<
                    *mut c_void, unsafe extern "C" fn($($ty),*) $(-> $ret)?
                >($name) },)* })
            }).as_ref().map(|_| ()).map_err(|err| *err)
        }

        $(
            pub unsafe fn $name($($arg: $ty),*) $(-> $ret)? {
                let api = API.get().and_then(|result| result.as_ref().ok()).expect("LibWebView attached");
                // SAFETY: the caller enforces the corresponding shim contract.
                unsafe { (api.$name)($($arg),*) }
            }
        )*
    };
}

// Host callback tests never create a native view.
#[cfg(not(violet_guest))]
pub fn attach() -> Result<(), &'static str> {
    Err("LibWebView requires VioletOS")
}
#[cfg(not(violet_guest))]
macro_rules! imports {
    ($(pub fn $name:ident($($arg:ident: $ty:ty),* $(,)?) $(-> $ret:ty)?;)*) => {
        // Reading tests can own an empty WebView manager. An accidental
        // call across the native boundary must fail the test immediately.
        $(
            pub unsafe fn $name($(_: $ty),*) $(-> $ret)? {
                unreachable!(concat!(stringify!($name), " called outside VioletOS"))
            }
        )*
    };
}

imports! {
    pub fn hue_watch(
        view: Handle,
        found: unsafe extern "C" fn(State, usize, usize),
        icon: unsafe extern "C" fn(State, *const u32),
        link: Text,
        article: Text,
        blocked: unsafe extern "C" fn(usize),
    );
    pub fn hue_filters(rules: *const c_char, len: usize, hosts: *const c_char, hosts_len: usize) -> c_int;
    pub fn hue_article(view: Handle);
    pub fn hue_inspect_link(view: Handle, x: i32, y: i32);
    pub fn hue_find(view: Handle, query: *const c_char, len: usize, step: i32);
    pub fn hue_history(view: Handle) -> u32;
    pub fn hue_save_history(view: Handle, out: *mut u8, capacity: usize) -> usize;
    pub fn hue_restore_history(
        view: Handle, data: *const u8, len: usize, target: *const c_char, target_len: usize,
    ) -> c_int;
    pub fn hue_visible(view: Handle, visible: c_int);
    pub fn violet_webview_init_ex(config: *const Config) -> c_int;
    pub fn violet_webview_shutdown();
    pub fn violet_webview_pump(timeout: c_int);
    pub fn violet_webview_create(w: u32, h: u32, dpr: f32, cb: Callbacks) -> Handle;
    pub fn violet_webview_destroy(view: Handle);
    pub fn violet_webview_set_text_input_callback(view: Handle, cb: Option<Keyboard>);
    pub fn violet_webview_set_notice_callback(view: Handle, cb: Option<Notice>);
    pub fn violet_webview_set_focus(view: Handle, focused: c_int);
    pub fn violet_webview_redeliver_frame(view: Handle);
    pub fn violet_webview_load(view: Handle, url: *const c_char, len: usize);
    pub fn violet_webview_reload(view: Handle);
    pub fn violet_webview_back(view: Handle);
    pub fn violet_webview_forward(view: Handle);
    pub fn violet_webview_stop(view: Handle);
    pub fn violet_webview_resize(view: Handle, w: u32, h: u32);
    pub fn violet_webview_mouse_down(view: Handle, x: i32, y: i32);
    pub fn violet_webview_mouse_up(view: Handle, x: i32, y: i32);
    pub fn violet_webview_scroll(view: Handle, x: i32, y: i32, dx: i32, dy: i32);
    pub fn violet_webview_pinch(view: Handle, x: i32, y: i32, delta: f64);
    pub fn violet_webview_text_input(view: Handle, text: *const c_char, len: usize);
    pub fn violet_webview_key_special(view: Handle, code: u32);
}
