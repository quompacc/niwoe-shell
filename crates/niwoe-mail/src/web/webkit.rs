//! The functions of WebKit and GTK that are needed, found when the program
//! in the sandbox starts. So the mail program itself neither loads them nor
//! has to be built with them.

use std::ffi::{c_char, c_double, c_int, c_uchar, c_uint, c_ulong, c_void};

type Any = *mut c_void;
pub type Ready = unsafe extern "C" fn(Any, Any, Any);

macro_rules! functions {
    ($($name:ident($($arg:ty),*) $(-> $ret:ty)?;)*) => {
        #[allow(non_snake_case)]
        pub struct WebKit { $(pub $name: unsafe extern "C" fn($($arg),*) $(-> $ret)?,)* }

        impl WebKit {
            pub fn load() -> Option<WebKit> {
                // SAFETY: a system library by its versioned name; every
                // function has the type its header gives it.
                unsafe {
                    let library = libc::dlopen(LIBRARY.as_ptr(), libc::RTLD_NOW);
                    if library.is_null() {
                        return None;
                    }
                    Some(WebKit { $($name: {
                        let name = concat!(stringify!($name), "\0");
                        let at = libc::dlsym(library, name.as_ptr().cast());
                        if at.is_null() {
                            return None;
                        }
                        std::mem::transmute::<Any, unsafe extern "C" fn($($arg),*) $(-> $ret)?>(at)
                    },)* })
                }
            }
        }
    };
}

pub const LIBRARY: &std::ffi::CStr = c"libwebkit2gtk-4.1.so.0";

// What the libraries below WebKit offer is found through it as well.
functions! {
    gtk_init_check(*mut c_int, Any) -> c_int;
    gtk_offscreen_window_new() -> Any;
    gtk_window_set_default_size(Any, c_int, c_int);
    gtk_container_add(Any, Any);
    gtk_widget_show_all(Any);
    gtk_main();
    g_signal_connect_data(Any, *const c_char, Any, Any, Any, c_uint) -> c_ulong;
    webkit_web_context_new_ephemeral() -> Any;
    webkit_web_view_new_with_context(Any) -> Any;
    webkit_web_view_get_settings(Any) -> Any;
    webkit_settings_set_enable_javascript_markup(Any, c_int);
    webkit_settings_set_hardware_acceleration_policy(Any, c_uint);
    webkit_web_view_set_background_color(Any, *const [c_double; 4]);
    webkit_web_view_set_zoom_level(Any, c_double);
    webkit_web_view_load_html(Any, *const c_char, *const c_char);
    webkit_web_view_evaluate_javascript(Any, *const c_char, isize, *const c_char, *const c_char, Any, Ready, Any);
    webkit_web_view_evaluate_javascript_finish(Any, Any, Any) -> Any;
    jsc_value_to_string(Any) -> *const c_char;
    webkit_web_view_get_snapshot(Any, c_uint, c_uint, Any, Ready, Any);
    webkit_web_view_get_snapshot_finish(Any, Any, Any) -> Any;
    cairo_surface_flush(Any);
    cairo_image_surface_get_data(Any) -> *const c_uchar;
    cairo_image_surface_get_width(Any) -> c_int;
    cairo_image_surface_get_height(Any) -> c_int;
    cairo_image_surface_get_stride(Any) -> c_int;
}
