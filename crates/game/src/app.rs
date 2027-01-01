//! The game as a whole: its window, and the other mods loaded into it.

use windows_sys::Win32::Foundation::{HWND, LPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindowThreadProcessId, IsWindowVisible};
use windows_sys::core::BOOL;

/// Whether the game has a visible window yet.
pub fn has_window() -> bool {
    unsafe extern "system" fn visit(window: HWND, found: LPARAM) -> BOOL {
        let mut pid = 0;
        // SAFETY: `pid` is valid for writes, and a stale handle just fails. `found` is the address of the bool
        // below, alive for the whole enumeration.
        unsafe {
            let ours = GetWindowThreadProcessId(window, &mut pid) != 0 && pid == GetCurrentProcessId();
            if ours && IsWindowVisible(window) != 0 {
                *(found as *mut bool) = true;
                return 0;
            }
        }
        1
    }
    let mut found = false;
    // SAFETY: `visit` matches the expected signature and `found` outlives the call.
    unsafe { EnumWindows(Some(visit), &raw mut found as LPARAM) };
    found
}

/// Whether a DLL of this name is loaded.
pub fn has_library(name: &str) -> bool {
    let name: Vec<_> = name.encode_utf16().chain([0]).collect();
    // SAFETY: `name` is null-terminated.
    !unsafe { GetModuleHandleW(name.as_ptr()) }.is_null()
}
