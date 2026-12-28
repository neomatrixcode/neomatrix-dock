//! What rustyfiles' own alerts need beside a running Explorer (the Dock off; the idea and the window's marks from ModernFlyouts, MIT):
//!
//! * [`hide_native`]: Windows 10's own volume / media / airplane mode box is put away each time it comes up. Nothing lasting is done to
//!   it: when the subscription ends, or this process dies, the next key press shows Windows' box again by itself.
//! * [`airplane`]: airplane mode went on or off (a registry value Windows' radio service keeps; it is waited for, never polled).
//!
//! Each is one thread that sleeps until Windows calls it.

use crate::sysstatus::Subscription;

/// The window band Windows 10 draws its volume box in (`ZBID_ABOVELOCK_UX`): other `NativeHWNDHost` windows (Control Panel's) are not in it.
const BAND_ABOVE_LOCK_UX: u32 = 18;

/// Whether a window that came up is Windows' own box: its class, the class of its child and its band. Pure.
pub fn is_native_box(class: &str, has_direct_ui: bool, band: Option<u32>) -> bool {
    class == "NativeHWNDHost" && has_direct_ui && band == Some(BAND_ABOVE_LOCK_UX)
}

/// Whether this Windows shows the box as a `NativeHWNDHost` window (Windows 10, and Windows 11 before 22H2). Pure.
pub fn has_native_box(build: u32) -> bool {
    build < 22620
}

/// Puts Windows' own box away whenever it shows, until the subscription is dropped. `None` where the box is another kind of window.
#[cfg(windows)]
pub fn hide_native() -> Option<Subscription> {
    has_native_box(crate::osver::build()).then(|| win::shell_thread("rf-nativebox", win::HIDE_BOX))
}

/// Where Windows' own taskbar of the main screen is, in device px.
#[cfg(windows)]
pub fn taskbar_rect() -> Option<crate::dock::layout::Rect> {
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, GetWindowRect};
    let mut r = windows::Win32::Foundation::RECT::default();
    let bar = unsafe { FindWindowW(windows::core::w!("Shell_TrayWnd"), None) }.ok()?;
    unsafe { GetWindowRect(bar, &mut r) }.ok()?;
    Some(crate::dock::layout::Rect::new(r.left, r.top, r.right, r.bottom))
}

/// Tells `callback` of every change of airplane mode (true: on), on a thread of its own. The state at the start is not told.
#[cfg(windows)]
pub fn airplane(callback: impl Fn(bool) + Send + 'static) -> Subscription {
    win::airplane(Box::new(callback))
}

#[cfg(windows)]
mod win {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicIsize, Ordering};

    use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND, LPARAM, LRESULT, WAIT_OBJECT_0, WPARAM};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Registry::{
        HKEY, HKEY_LOCAL_MACHINE, KEY_NOTIFY, KEY_QUERY_VALUE, REG_NOTIFY_CHANGE_LAST_SET, RegCloseKey, RegNotifyChangeKeyValue, RegOpenKeyExW, RegQueryValueExW,
    };
    use windows::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForMultipleObjects};
    use windows::Win32::UI::Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{s, w};

    use super::Subscription;

    /// What a shell thread does with a window of the shell that shows.
    pub type OnShow = fn(HWND);
    pub const HIDE_BOX: OnShow = hide_box;

    fn class_of(h: HWND) -> String {
        let mut b = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut b) };
        String::from_utf16_lossy(&b[..n.max(0) as usize])
    }

    /// The window's band. (`GetWindowBand` is exported by user32 but not in its import library.)
    fn band_of(h: HWND) -> Option<u32> {
        type GetWindowBand = unsafe extern "system" fn(HWND, *mut u32) -> i32;
        unsafe {
            let f = GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, s!("GetWindowBand"))?;
            let f: GetWindowBand = std::mem::transmute(f);
            let mut band = 0;
            (f(h, &mut band) != 0).then_some(band)
        }
    }

    fn hide_box(h: HWND) {
        let class = class_of(h);
        if class != "NativeHWNDHost" {
            return;
        }
        let direct_ui = unsafe { FindWindowExW(Some(h), None, w!("DirectUIHWND"), None) }.is_ok_and(|c| !c.0.is_null());
        if super::is_native_box(&class, direct_ui, band_of(h)) {
            // (Async: the box belongs to Explorer's thread, which this one must never wait for)
            let _ = unsafe { ShowWindowAsync(h, SW_HIDE) };
        }
    }

    thread_local! {
        static ON_SHOW: std::cell::Cell<Option<OnShow>> = const { std::cell::Cell::new(None) };
        static HOOK: std::cell::Cell<isize> = const { std::cell::Cell::new(0) };
        static RESTARTED: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
    }

    unsafe extern "system" fn on_event(_: HWINEVENTHOOK, _: u32, h: HWND, object: i32, child: i32, _: u32, _: u32) {
        if object == OBJID_WINDOW.0 && child == 0 && let Some(f) = ON_SHOW.get() {
            f(h);
        }
    }

    /// Listens to the windows of the Explorer that runs now, and of no other program.
    fn listen() {
        let old = HOOK.replace(0);
        if old != 0 {
            let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(old as *mut _)) };
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(GetShellWindow(), Some(&mut pid)) };
        if pid == 0 {
            // (no Explorer at this moment: its "TaskbarCreated" brings us back here)
            return;
        }
        let hook = unsafe { SetWinEventHook(EVENT_OBJECT_SHOW, EVENT_OBJECT_SHOW, None, Some(on_event), pid, 0, WINEVENT_OUTOFCONTEXT) };
        if hook.is_invalid() {
            log::warn!("flyouts: Explorer's windows cannot be watched");
        }
        HOOK.set(hook.0 as isize);
    }

    unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_CLOSE => {
                let _ = unsafe { DestroyWindow(h) };
                LRESULT(0)
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                LRESULT(0)
            }
            m if m != 0 && m == RESTARTED.get() => {
                listen();
                LRESULT(0)
            }
            _ => unsafe { DefWindowProcW(h, msg, wp, lp) },
        }
    }

    /// A thread that calls `f` for each window of Explorer's that shows, and finds Explorer again when it restarts.
    pub fn shell_thread(name: &str, f: OnShow) -> Subscription {
        let cell = Arc::new(AtomicIsize::new(0));
        let out = cell.clone();
        let spawned = std::thread::Builder::new().name(name.into()).spawn(move || unsafe {
            ON_SHOW.set(Some(f));
            RESTARTED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: w!("rf-flyouts"), ..Default::default() };
            RegisterClassW(&class);
            // (a hidden top-level window: a message-only one is not sent "TaskbarCreated")
            let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("rf-flyouts"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance.into()), None) else {
                log::warn!("flyouts: no window");
                return;
            };
            if out.compare_exchange(0, h.0 as isize, Ordering::AcqRel, Ordering::Acquire).is_err() {
                let _ = DestroyWindow(h);
                return;
            }
            listen();
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
            let hook = HOOK.replace(0);
            if hook != 0 {
                let _ = UnhookWinEvent(HWINEVENTHOOK(hook as *mut _));
            }
        });
        if let Err(e) = spawned {
            log::warn!("flyouts: the thread did not start: {e}");
        }
        Subscription::new(move || {
            let h = cell.swap(-1, Ordering::AcqRel);
            if h > 0 {
                let _ = unsafe { PostMessageW(Some(HWND(h as *mut _)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
            }
        })
    }

    /// Airplane mode now: the key's default value, 1 while it is on.
    fn airplane_on(key: HKEY) -> Option<bool> {
        let (mut v, mut size) = (0u32, 4u32);
        let r = unsafe { RegQueryValueExW(key, None, None, None, Some(&mut v as *mut u32 as *mut u8), Some(&mut size)) };
        (r == ERROR_SUCCESS && size == 4).then_some(v == 1)
    }

    pub fn airplane(callback: Box<dyn Fn(bool) + Send>) -> Subscription {
        let Ok(stop) = (unsafe { CreateEventW(None, true, false, None) }) else { return Subscription::new(|| ()) };
        let raw = stop.0 as isize;
        let spawned = std::thread::Builder::new().name("rf-airplane".into()).spawn(move || unsafe {
            let stop = HANDLE(raw as *mut _);
            let mut key = HKEY::default();
            let path = w!("SYSTEM\\CurrentControlSet\\Control\\RadioManagement\\SystemRadioState");
            if RegOpenKeyExW(HKEY_LOCAL_MACHINE, path, None, KEY_NOTIFY | KEY_QUERY_VALUE, &mut key) == ERROR_SUCCESS {
                if let Ok(changed) = CreateEventW(None, false, false, None) {
                    let mut last = airplane_on(key);
                    while RegNotifyChangeKeyValue(key, false, REG_NOTIFY_CHANGE_LAST_SET, Some(changed), true) == ERROR_SUCCESS {
                        // (read again after asking to be told: a change in between is not lost)
                        let now = airplane_on(key);
                        if let Some(on) = now
                            && last.is_some_and(|l| l != on)
                        {
                            callback(on);
                        }
                        last = now.or(last);
                        if WaitForMultipleObjects(&[stop, changed], false, INFINITE).0 != WAIT_OBJECT_0.0 + 1 {
                            break;
                        }
                    }
                    let _ = CloseHandle(changed);
                }
                let _ = RegCloseKey(key);
            }
            // (a PC with no radio has no such key: the thread only waits for its end, to close the event it owns)
            WaitForMultipleObjects(&[stop], false, INFINITE);
            let _ = CloseHandle(stop);
        });
        if let Err(e) = spawned {
            log::warn!("flyouts: airplane mode is not watched: {e}");
        }
        Subscription::new(move || {
            let _ = unsafe { SetEvent(HANDLE(raw as *mut _)) };
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{has_native_box, is_native_box};

    #[test]
    fn only_windows_own_box_is_put_away() {
        assert!(is_native_box("NativeHWNDHost", true, Some(18)));
        assert!(!is_native_box("NativeHWNDHost", true, Some(1)), "a Control Panel window");
        assert!(!is_native_box("NativeHWNDHost", true, None), "a band that cannot be read: left alone");
        assert!(!is_native_box("NativeHWNDHost", false, Some(18)));
        assert!(!is_native_box("Shell_TrayWnd", true, Some(18)));
    }

    #[test]
    fn windows_10_has_the_box_and_windows_11_22h2_does_not() {
        assert!(has_native_box(19045));
        assert!(!has_native_box(22621));
    }
}
