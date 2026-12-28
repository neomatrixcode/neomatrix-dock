//! Two processes of the program that look after each other (the main one and the dock's capsule): each finds the other by a hidden
//! window, waits for its end without using the processor, and learns how it ended.

use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, WaitForSingleObject};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, FindWindowExW, GetSystemMetrics, GetWindowThreadProcessId, HWND_MESSAGE, RegisterClassW, SM_SHUTTINGDOWN, WINDOW_EX_STYLE, WINDOW_STYLE, WNDCLASSW,
};
use windows::core::{PCWSTR, w};

use crate::wide::wide;

const CLASS: PCWSTR = w!("rustyfiles-pair");

/// The sign of `app` (with the user's name and the settings folder in it, as the single-instance groups have).
fn sign(app: &str) -> Vec<u16> {
    wide(&format!("{}-pair", crate::single_instance::names_for(app).0))
}

unsafe extern "system" fn proc(h: windows::Win32::Foundation::HWND, m: u32, wp: windows::Win32::Foundation::WPARAM, lp: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(h, m, wp, lp) }
}

/// Shows the other process that `app` is this one, for as long as the calling thread lives. A message-only window: nothing is sent to it.
pub fn show(app: &str) {
    let title = sign(app);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap_or_default();
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: CLASS, ..Default::default() });
        if let Err(e) = CreateWindowExW(WINDOW_EX_STYLE(0), CLASS, PCWSTR(title.as_ptr()), WINDOW_STYLE(0), 0, 0, 0, 0, Some(HWND_MESSAGE), None, Some(instance.into()), None) {
            log::warn!("pair: no window: {e}");
        }
    }
}

/// The process that shows itself as `app`.
pub fn find(app: &str) -> Option<u32> {
    let title = sign(app);
    let mut pid = 0;
    unsafe {
        let h = FindWindowExW(Some(HWND_MESSAGE), None, CLASS, PCWSTR(title.as_ptr())).ok()?;
        GetWindowThreadProcessId(h, Some(&mut pid));
    }
    (pid != 0).then_some(pid)
}

/// Blocks until the process ends and gives its exit code. `None`: it could not be opened.
pub fn wait(pid: u32) -> Option<u32> {
    unsafe {
        let h = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        WaitForSingleObject(h, INFINITE);
        let mut code = 0;
        let got = GetExitCodeProcess(h, &mut code);
        let _ = CloseHandle(h);
        got.ok().map(|_| code)
    }
}

/// Whether the exit code is a crash's: an NTSTATUS error (a panic of a program that aborts is one too). Not Ctrl+C, and not what Task
/// Manager's "End task" (1) and PowerShell's Stop-Process (-1) leave: who ends it wants it ended.
pub fn crashed(code: u32) -> bool {
    const CONTROL_C_EXIT: u32 = 0xC000_013A;
    (0xC000_0000..0xF000_0000).contains(&code) && code != CONTROL_C_EXIT
}

/// The session is ending: every process goes, and none is started again.
pub fn session_ends() -> bool {
    unsafe { GetSystemMetrics(SM_SHUTTINGDOWN) != 0 }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_crash_is_told_from_an_end() {
        for code in [0xC000_0005, 0xC000_0409, 0xC000_0374, 0xE06D_7363] {
            assert!(super::crashed(code), "{code:#x}");
        }
        for code in [0, 1, 77, 0xC000_013A, 0x4001_0004, u32::MAX] {
            assert!(!super::crashed(code), "{code:#x}");
        }
    }

    #[test]
    fn a_process_that_shows_itself_is_found() {
        assert_eq!(super::find("pair-test-nobody"), None);
        super::show("pair-test");
        assert_eq!(super::find("pair-test"), Some(std::process::id()));
    }
}
