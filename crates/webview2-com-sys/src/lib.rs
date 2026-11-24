#[allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code,
    clippy::all
)]
use std::ffi::{c_char, c_void, CString};
use std::fs;
use std::sync::OnceLock;

#[cfg(target_arch = "x86_64")]
const EMBEDDED_WEBVIEW2_LOADER_DLL: &[u8] = include_bytes!("../x64/WebView2Loader.dll");
#[cfg(target_arch = "x86")]
const EMBEDDED_WEBVIEW2_LOADER_DLL: &[u8] = include_bytes!("../x86/WebView2Loader.dll");
#[cfg(target_arch = "aarch64")]
const EMBEDDED_WEBVIEW2_LOADER_DLL: &[u8] = include_bytes!("../arm64/WebView2Loader.dll");

#[link(name = "kernel32")]
extern "system" {
    fn LoadLibraryW(lpLibFileName: *const u16) -> *mut c_void;
    fn GetProcAddress(hModule: *mut c_void, lpProcName: *const c_char) -> *mut c_void;
}

fn ensure_webview2_module() -> usize {
    static MODULE_HANDLE: OnceLock<usize> = OnceLock::new();
    *MODULE_HANDLE.get_or_init(|| unsafe {
        // 1. Try loading WebView2Loader.dll from current directory / PATH first
        let default_name: Vec<u16> = "WebView2Loader.dll\0".encode_utf16().collect();
        let handle = LoadLibraryW(default_name.as_ptr());
        if !handle.is_null() {
            return handle as usize;
        }

        // 2. Self-extract embedded WebView2Loader.dll to %TEMP% and load it dynamically
        let dll_path = std::env::temp_dir().join(format!(
            "BossHelper_WebView2Loader_0391_{}.dll",
            std::env::consts::ARCH
        ));
        let needs_write = match fs::metadata(&dll_path) {
            Ok(meta) => meta.len() != EMBEDDED_WEBVIEW2_LOADER_DLL.len() as u64,
            Err(_) => true,
        };
        if needs_write {
            let tmp_write = dll_path.with_extension("dll.tmp");
            if fs::write(&tmp_write, EMBEDDED_WEBVIEW2_LOADER_DLL).is_ok() {
                let _ = fs::rename(&tmp_write, &dll_path);
            } else {
                let _ = fs::write(&dll_path, EMBEDDED_WEBVIEW2_LOADER_DLL);
            }
        }

        let wide_path: Vec<u16> = dll_path
            .as_os_str()
            .to_string_lossy()
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let extracted_handle = LoadLibraryW(wide_path.as_ptr());
        assert!(
            !extracted_handle.is_null(),
            "Failed to load embedded WebView2Loader.dll from {}",
            dll_path.display()
        );
        extracted_handle as usize
    })
}

pub(crate) fn load_webview2_proc(proc_name: &str) -> *mut c_void {
    let module = ensure_webview2_module() as *mut c_void;
    let c_name = CString::new(proc_name).expect("invalid proc name");
    let addr = unsafe { GetProcAddress(module, c_name.as_ptr()) };
    assert!(
        !addr.is_null(),
        "Failed to resolve proc {proc_name} from WebView2Loader.dll"
    );
    addr
}

#[allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code,
    clippy::all
)]
pub mod Microsoft {
    pub mod Web {
        pub mod WebView2 {
            pub mod Win32 {
                mod windows_core {
                    macro_rules! link_webview2 {
                        ($library:literal $abi:literal fn $name:ident($($arg:ident : $argty:ty),*) -> $retty:ty) => (
                            unsafe fn $name($($arg: $argty),*) -> $retty {
                                type FnPtr = unsafe extern $abi fn($($argty),*) -> $retty;
                                static FN_PTR: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
                                let addr = *FN_PTR.get_or_init(|| {
                                    crate::load_webview2_proc(stringify!($name)) as usize
                                });
                                let f: FnPtr = unsafe { std::mem::transmute(addr) };
                                unsafe { f($($arg),*) }
                            }
                        )
                    }

                    pub(crate) use ::windows_core::*;
                    pub(crate) use link_webview2 as link;
                }

                include!("bindings.rs");
            }
        }
    }
}

pub mod declared_interfaces;

#[cfg(test)]
mod test {
    use windows_core::w;

    use crate::Microsoft::Web::WebView2::Win32::*;

    #[test]
    fn compare_eq() {
        let mut result = 1;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.0"), &mut result) }.unwrap();
        assert_eq!(0, result);
    }

    #[test]
    fn compare_lt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(-1, result);
    }

    #[test]
    fn compare_gt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("2.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(1, result);
    }
}
