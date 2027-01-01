//! Windows functions that only some features need. Their libraries load the
//! first time one is used, which keeps the memory for everyday editing low.
use super::*;
use windows_sys::{
    core::{BOOL, GUID, HRESULT, PCSTR, PCWSTR},
    Win32::{
        Graphics::{
            Gdi::{DEVMODEW, HDC},
            Printing::PRINTER_HANDLE,
        },
        Security::Cryptography::BCRYPT_ALG_HANDLE,
        System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32},
        UI::HiDpi::DPI_AWARENESS_CONTEXT,
    },
};

unsafe fn find(library: &str, name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    // Only from the Windows folder, never from the folder of a document.
    let module = LoadLibraryExW(
        w(library).as_ptr(),
        null_mut(),
        LOAD_LIBRARY_SEARCH_SYSTEM32,
    );
    if module.is_null() {
        return None;
    }
    GetProcAddress(module, name)
}
/// Declares functions that return `$none` when Windows doesn't have them.
macro_rules! late {
    ($($library:literal: fn $name:ident($($arg:ident: $kind:ty),*) -> $out:ty, $none:expr;)*) => {$(
        #[allow(non_snake_case, clippy::too_many_arguments)]
        pub unsafe fn $name($($arg: $kind),*) -> $out {
            type Function = unsafe extern "system" fn($($kind),*) -> $out;
            match find($library, concat!(stringify!($name), "\0").as_ptr()) {
                Some(f) => std::mem::transmute::<unsafe extern "system" fn() -> isize, Function>(f)($($arg),*),
                None => $none,
            }
        }
    )*};
}
const FAILED: HRESULT = E_FAIL;
#[cfg(not(feature = "offline"))]
late! {
    "winhttp.dll": fn WinHttpOpen(agent: PCWSTR, access: u32, proxy: PCWSTR, without: PCWSTR, flags: u32) -> *mut core::ffi::c_void, null_mut();
    "winhttp.dll": fn WinHttpSetTimeouts(h: *mut core::ffi::c_void, find: i32, connect: i32, send: i32, receive: i32) -> BOOL, 0;
    "winhttp.dll": fn WinHttpConnect(h: *mut core::ffi::c_void, host: PCWSTR, port: u16, zero: u32) -> *mut core::ffi::c_void, null_mut();
    "winhttp.dll": fn WinHttpOpenRequest(h: *mut core::ffi::c_void, verb: PCWSTR, path: PCWSTR, version: PCWSTR, from: PCWSTR, accept: *const PCWSTR, flags: u32) -> *mut core::ffi::c_void, null_mut();
    "winhttp.dll": fn WinHttpSetOption(h: *mut core::ffi::c_void, what: u32, value: *const core::ffi::c_void, n: u32) -> BOOL, 0;
    "winhttp.dll": fn WinHttpSendRequest(h: *mut core::ffi::c_void, headers: PCWSTR, n: u32, data: *const core::ffi::c_void, len: u32, total: u32, context: usize) -> BOOL, 0;
    "winhttp.dll": fn WinHttpReceiveResponse(h: *mut core::ffi::c_void, zero: *mut core::ffi::c_void) -> BOOL, 0;
    "winhttp.dll": fn WinHttpQueryHeaders(h: *mut core::ffi::c_void, what: u32, name: PCWSTR, to: *mut core::ffi::c_void, n: *mut u32, index: *mut u32) -> BOOL, 0;
    "winhttp.dll": fn WinHttpReadData(h: *mut core::ffi::c_void, to: *mut core::ffi::c_void, n: u32, done: *mut u32) -> BOOL, 0;
    "winhttp.dll": fn WinHttpCloseHandle(h: *mut core::ffi::c_void) -> BOOL, 0;
}
#[cfg(feature = "setup")]
late! {
    "cabinet.dll": fn CreateDecompressor(kind: u32, a: *const core::ffi::c_void, out: *mut isize) -> BOOL, 0;
    "cabinet.dll": fn Decompress(h: isize, from: *const core::ffi::c_void, n: usize, to: *mut core::ffi::c_void, size: usize, out: *mut usize) -> BOOL, 0;
    "cabinet.dll": fn CloseDecompressor(h: isize) -> BOOL, 0;
}
late! {
    "user32.dll": fn SetProcessDpiAwarenessContext(kind: DPI_AWARENESS_CONTEXT) -> BOOL, 0;
    "comdlg32.dll": fn GetOpenFileNameW(a: *mut OPENFILENAMEW) -> BOOL, 0;
    "comdlg32.dll": fn GetSaveFileNameW(a: *mut OPENFILENAMEW) -> BOOL, 0;
    "winspool.drv": fn ClosePrinter(h: PRINTER_HANDLE) -> BOOL, 0;
    "winspool.drv": fn OpenPrinterW(name: PCWSTR, h: *mut PRINTER_HANDLE, d: *const core::ffi::c_void) -> BOOL, 0;
    "winspool.drv": fn GetDefaultPrinterW(name: *mut u16, n: *mut u32) -> BOOL, 0;
    "winspool.drv": fn EnumPrintersW(flags: u32, name: PCWSTR, level: u32, to: *mut u8, size: u32, need: *mut u32, count: *mut u32) -> BOOL, 0;
    "winspool.drv": fn DeviceCapabilitiesW(name: PCWSTR, port: PCWSTR, what: u16, out: *mut u16, mode: *const DEVMODEW) -> i32, -1;
    "winspool.drv": fn DocumentPropertiesW(owner: HWND, h: PRINTER_HANDLE, name: PCWSTR, out: *mut DEVMODEW, from: *const DEVMODEW, mode: u32) -> i32, -1;
    "bcrypt.dll": fn BCryptHash(kind: BCRYPT_ALG_HANDLE, secret: *const u8, n: u32, data: *const u8, len: u32, out: *mut u8, size: u32) -> NTSTATUS, -1;
    "combase.dll": fn CoInitializeEx(a: *const core::ffi::c_void, kind: u32) -> HRESULT, FAILED;
    "ole32.dll": fn OleInitialize(a: *const core::ffi::c_void) -> HRESULT, FAILED;
    "combase.dll": fn CoTaskMemFree(p: *const core::ffi::c_void) -> (), ();
    "combase.dll": fn CoCreateInstance(class: *const GUID, outer: *mut core::ffi::c_void, scope: u32, id: *const GUID, out: *mut *mut core::ffi::c_void) -> HRESULT, FAILED;
    "shell32.dll": fn DragQueryFileW(drop: HDROP, i: u32, to: *mut u16, n: u32) -> u32, 0;
    "shell32.dll": fn DragFinish(drop: HDROP) -> (), ();
    "shell32.dll": fn SHChangeNotify(event: i32, flags: u32, a: *const core::ffi::c_void, b: *const core::ffi::c_void) -> (), ();
    "shell32.dll": fn ShellExecuteW(h: HWND, verb: PCWSTR, file: PCWSTR, args: PCWSTR, dir: PCWSTR, show: i32) -> HINSTANCE, null_mut();
    "msimg32.dll": fn TransparentBlt(dc: HDC, x: i32, y: i32, w: i32, h: i32, from: HDC, a: i32, b: i32, c: i32, d: i32, clear: u32) -> BOOL, 0;
    "dwmapi.dll": fn DwmSetWindowAttribute(h: HWND, what: u32, value: *const core::ffi::c_void, n: u32) -> HRESULT, FAILED;
}
