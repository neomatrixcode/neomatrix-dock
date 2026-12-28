//! The shape of Windows' own taskbar (the Dock off): rounded corners, margins, the bar cut into pieces that hug the programs and the
//! notification area, and the programs' buttons in the middle. What RoundedTB and TaskbarX do for Windows 10, written anew for one
//! thread that sleeps until Explorer says that something on the taskbar changed (both of those look at it several times a second).
//!
//! What it does to Explorer: a window region on the taskbar, the place of the buttons' window inside it and, when asked for, a clear
//! background (`SetWindowCompositionAttribute`, as TaskbarX and TranslucentTB do on Windows 10). All of it goes back when the
//! switch goes off or the program ends ([`Shaper::finish`]), and Explorer makes them anew whenever it starts. (A program that is
//! killed leaves the shape behind: its next start, or Explorer's, puts that right.)
//!
//! The rules ([`pieces`], [`centred`]) are pure; `win` reads the windows and applies them.

use crate::dock::layout::Rect;

/// What is asked for. Lengths are logical px.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Look {
    pub radius: i32,
    /// The room left at the two ends, at the screen's edge and on the desktop's side.
    pub margin_ends: i32,
    pub margin_edge: i32,
    pub margin_inner: i32,
    /// Pieces that hug what is on the bar, instead of one bar.
    pub split: bool,
    /// The notification area's piece only while the pointer is on it (with `split`).
    pub tray_on_hover: bool,
    /// The whole bar while a window is maximised on its screen, and while Alt+Tab is open.
    pub fill_maximized: bool,
    pub fill_switching: bool,
    /// The programs' buttons in the middle of the screen.
    pub center: bool,
    /// The bar's background lets the desktop through, darkened by this many percent (0: the background Windows gives it).
    pub clear: u8,
    /// Only the notification area stays: Start, the search and the programs are put away.
    pub clock_only: bool,
}

/// What is on a horizontal bar, in device px from the bar's own left top corner.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Bar {
    pub size: (i32, i32),
    /// The bar is at the top of its screen.
    pub on_top: bool,
    pub scale: f32,
    /// Start, the search, the toolbars...: (left, right) of each.
    pub others: Vec<(i32, i32)>,
    /// From the first program's button to the last one's.
    pub apps: Option<(i32, i32)>,
    pub tray: Option<(i32, i32)>,
}

/// Two things on the bar closer than this (logical px) share a piece.
const JOIN: i32 = 12;

fn px(v: i32, scale: f32) -> i32 {
    (v as f32 * scale).round() as i32
}

/// The rounded rectangles of the bar and their corner radius, or `None` for the bar as Windows draws it. `tray`: its piece is shown.
pub fn pieces(bar: &Bar, look: &Look, filled: bool, tray: bool) -> Option<(Vec<Rect>, i32)> {
    let (w, h) = bar.size;
    let (ends, edge, inner) = (px(look.margin_ends, bar.scale), px(look.margin_edge, bar.scale), px(look.margin_inner, bar.scale));
    let (top, bottom) = if bar.on_top { (edge, h - inner) } else { (inner, h - edge) };
    // (a vertical bar, or margins that leave nothing: Windows' own look)
    if filled || w <= h || bottom - top < 8 || w - 2 * ends < 8 {
        return None;
    }
    let radius = px(look.radius, bar.scale).clamp(0, (bottom - top) / 2);
    if !look.split {
        return Some((vec![Rect::new(ends, top, w - ends, bottom)], radius));
    }
    let pad = px(4, bar.scale);
    let mut spans: Vec<(i32, i32)> = bar.others.iter().chain(&bar.apps).copied().chain(bar.tray.filter(|_| tray)).filter(|(l, r)| r > l).collect();
    spans.sort_unstable();
    let mut joined: Vec<(i32, i32)> = Vec::new();
    for (l, r) in spans {
        match joined.last_mut() {
            // (the notification area is a piece of its own even when the buttons reach it)
            Some(last) if l - last.1 <= px(JOIN, bar.scale) && Some((l, r)) != bar.tray => last.1 = last.1.max(r),
            _ => joined.push((l, r)),
        }
    }
    if joined.is_empty() {
        return Some((vec![Rect::new(ends, top, w - ends, bottom)], radius));
    }
    let rects = joined.into_iter().map(|(l, r)| Rect::new((l - pad).max(ends), top, (r + pad).min(w - ends), bottom)).filter(|r| r.width() > 0).collect();
    Some((rects, radius))
}

/// Where the buttons' window has to stand (its left edge, in the bar's px) for the buttons to be in the middle of the bar, kept
/// between what is left of them and the notification area. `list`: its left edge now; `apps`: the buttons now, `free`: the room there is.
pub fn centred(bar_width: i32, list: i32, apps: (i32, i32), free: (i32, i32)) -> i32 {
    let (lead, width) = (apps.0 - list, apps.1 - apps.0);
    let left = ((bar_width - width) / 2).min(free.1 - width).max(free.0);
    left - lead
}

/// The colour laid over the desktop under a clear bar, as Windows takes it (0xAABBGGRR): black, or white where Windows' own bar is light.
pub fn tint(percent: u8, light: bool) -> u32 {
    let alpha = u32::from(percent.min(100)) * 255 / 100;
    // (exactly 0 makes Windows leave the last colour standing in some builds)
    (alpha.max(1) << 24) | if light { 0x00FF_FFFF } else { 0 }
}

/// The thread that shapes the taskbars. It stays while the program runs: a new look is told to it, so that an old thread putting the
/// bar back can never undo the new one's work.
#[cfg(windows)]
pub struct Shaper {
    window: std::sync::Arc<std::sync::atomic::AtomicIsize>,
    ended: std::sync::mpsc::Receiver<()>,
}

#[cfg(windows)]
impl Shaper {
    pub fn start(look: Look) -> Shaper {
        win::start(look)
    }

    /// Another look, or (`None`) the bars as Windows has them.
    pub fn set(&self, look: Option<Look>) {
        win::tell(&self.window, look);
    }

    /// Puts the bars back and ends, waiting no longer than `wait` for it.
    pub fn finish(self, wait: std::time::Duration) {
        win::close(&self.window);
        let _ = self.ended.recv_timeout(wait);
    }
}

/// Puts the taskbars back after a program that shaped them crashed or was killed.
#[cfg(windows)]
pub fn rescue() {
    win::rescue();
}

#[cfg(windows)]
mod win {
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;
    use std::ffi::c_void;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicIsize, Ordering};

    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DwmGetWindowAttribute};
    use windows::Win32::Graphics::Gdi::{CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, RGN_OR, SetWindowRgn};
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::UI::Accessibility::{AccessibleObjectFromWindow, HWINEVENTHOOK, IAccessible, SetWinEventHook, UnhookWinEvent};
    use windows::Win32::UI::HiDpi::GetDpiForWindow;
    use windows::Win32::UI::WindowsAndMessaging::*;
    use windows::core::{BOOL, Interface, PCWSTR, w};

    use super::{Bar, Look, Rect, Shaper, centred, pieces};

    /// Several changes in a row are looked at once, this long after the last of them.
    const SETTLE: usize = 1;
    const SETTLE_MS: u32 = 40;
    /// And once more: a button that comes or goes slides to its width for a moment, and Explorer says nothing of that.
    const SLID_MS: u32 = 320;
    /// The pointer over the notification area: Windows tells nobody, so it is looked at, only while that switch is on.
    const HOVER: usize = 2;
    const HOVER_MS: u32 = 200;
    /// Another look: a `Box<Option<Look>>` in the message's second word.
    const WM_LOOK: u32 = WM_APP + 1;
    /// `WM_DWMCOLORIZATIONCOLORCHANGED`.
    const WM_DWM_COLOR: u32 = 0x0320;

    #[derive(Default)]
    struct State {
        /// `None`: nothing is shaped and nothing is listened to.
        look: Option<Look>,
        hooks: Vec<isize>,
        /// The hook on the program in front, and its window.
        front: (isize, isize),
        /// The region each bar has from us.
        shaped: HashMap<isize, (Vec<Rect>, i32)>,
        /// The buttons' window of each bar and where Explorer had it (its left edge in its parent).
        moved: HashMap<isize, i32>,
        tray_shown: bool,
        switching: bool,
        /// What we put away on the bars.
        hidden: Vec<isize>,
        /// The bars have our background.
        cleared: bool,
        /// The second look after a change is still to come.
        again: bool,
        window: isize,
    }

    thread_local! {
        static STATE: RefCell<State> = RefCell::new(State::default());
        /// Our window, and what came in while the state was in use: a question to Explorer lets other messages in meanwhile.
        static WINDOW: Cell<isize> = const { Cell::new(0) };
        static NEW_LOOK: Cell<Option<Option<Look>>> = const { Cell::new(None) };
        static NEW_EXPLORER: Cell<bool> = const { Cell::new(false) };
        static RESTARTED: Cell<u32> = const { Cell::new(0) };
    }

    fn hwnd(h: isize) -> HWND {
        HWND(h as *mut c_void)
    }

    fn class_of(h: HWND) -> String {
        let mut b = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut b) };
        String::from_utf16_lossy(&b[..n.max(0) as usize])
    }

    fn child(parent: HWND, class: PCWSTR) -> Option<HWND> {
        unsafe { FindWindowExW(Some(parent), None, class, None) }.ok().filter(|h| !h.0.is_null())
    }

    fn children(parent: HWND) -> Vec<HWND> {
        let mut v = Vec::new();
        let mut after = None;
        while let Ok(h) = unsafe { FindWindowExW(Some(parent), after, None, None) } {
            if h.0.is_null() || v.len() > 64 {
                break;
            }
            v.push(h);
            after = Some(h);
        }
        v
    }

    fn bars() -> Vec<HWND> {
        let mut v: Vec<HWND> = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) }.into_iter().collect();
        let mut after = None;
        while let Ok(h) = unsafe { FindWindowExW(None, after, w!("Shell_SecondaryTrayWnd"), None) } {
            if h.0.is_null() || v.len() > 16 {
                break;
            }
            v.push(h);
            after = Some(h);
        }
        v
    }

    fn rect_of(h: HWND) -> RECT {
        let mut r = RECT::default();
        let _ = unsafe { GetWindowRect(h, &mut r) };
        r
    }

    /// The first and the last program's button, screen px, from the accessibility information of their window.
    fn buttons(list: HWND) -> Option<(i32, i32)> {
        unsafe {
            let mut raw = std::ptr::null_mut();
            AccessibleObjectFromWindow(list, OBJID_CLIENT.0 as u32, &IAccessible::IID, &mut raw).ok()?;
            if raw.is_null() {
                return None;
            }
            let acc = IAccessible::from_raw(raw);
            let mut span: Option<(i32, i32)> = None;
            for i in 1..=acc.accChildCount().ok()?.min(512) {
                let (mut x, mut y, mut w, mut h) = (0, 0, 0, 0);
                if acc.accLocation(&mut x, &mut y, &mut w, &mut h, &VARIANT::from(i)).is_ok() && w > 0 && h > 0 {
                    let (l, r) = span.unwrap_or((x, x + w));
                    span = Some((l.min(x), r.max(x + w)));
                }
            }
            span
        }
    }

    /// What is on the bar now, with its buttons' window.
    fn read(bar: HWND, clock_only: bool) -> (Bar, Option<HWND>) {
        let r = rect_of(bar);
        let on = |s: (i32, i32)| (s.0 - r.left, s.1 - r.left);
        let span = |h: HWND| {
            let c = rect_of(h);
            on((c.left, c.right))
        };
        let visible = |h: &HWND| unsafe { IsWindowVisible(*h) }.as_bool() && rect_of(*h).right > rect_of(*h).left;
        let mut b = Bar { size: (r.right - r.left, r.bottom - r.top), scale: unsafe { GetDpiForWindow(bar) }.max(96) as f32 / 96.0, ..Default::default() };
        let mut mi = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if unsafe { GetMonitorInfoW(MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST), &mut mi) }.as_bool() {
            b.on_top = r.top + r.bottom < mi.rcMonitor.top + mi.rcMonitor.bottom;
        }
        let mut list = None;
        for h in children(bar).into_iter().filter(visible) {
            match class_of(h).as_str() {
                "TrayNotifyWnd" => b.tray = Some(span(h)),
                // (being put away: Explorer does it in its own time)
                _ if clock_only => {}
                "ReBarWindow32" | "WorkerW" => {
                    for band in children(h).into_iter().filter(visible) {
                        match class_of(band).as_str() {
                            "MSTaskSwWClass" => list = child(band, w!("MSTaskListWClass")),
                            "MSTaskListWClass" => list = Some(band),
                            _ => b.others.push(span(band)),
                        }
                    }
                }
                _ => b.others.push(span(h)),
            }
        }
        b.apps = list.and_then(buttons).map(on);
        (b, list)
    }

    /// The screens that have a maximised window on them, seen or behind others.
    fn maximized_on() -> Vec<isize> {
        unsafe extern "system" fn each(h: HWND, out: LPARAM) -> BOOL {
            unsafe {
                if IsWindowVisible(h).as_bool() && IsZoomed(h).as_bool() && !IsIconic(h).as_bool() {
                    let mut cloaked = 0u32;
                    let known = DwmGetWindowAttribute(h, DWMWA_CLOAKED, &mut cloaked as *mut u32 as *mut c_void, size_of::<u32>() as u32).is_ok();
                    if !known || cloaked == 0 {
                        let out = &mut *(out.0 as *mut Vec<isize>);
                        out.push(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST).0 as isize);
                    }
                }
            }
            true.into()
        }
        let mut v: Vec<isize> = Vec::new();
        let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut v as *mut Vec<isize> as isize)) };
        v
    }

    /// Gives `bar` the shape (`None`: Windows' own).
    fn shape(bar: HWND, shape: Option<&(Vec<Rect>, i32)>) {
        unsafe {
            let region = shape.map(|(rects, radius)| {
                let all = CreateRectRgn(0, 0, 0, 0);
                for r in rects {
                    // (the right and bottom edges are outside a region)
                    let one = CreateRoundRectRgn(r.left, r.top, r.right + 1, r.bottom + 1, radius * 2, radius * 2);
                    CombineRgn(Some(all), Some(all), Some(one), RGN_OR);
                    let _ = DeleteObject(one.into());
                }
                all
            });
            if SetWindowRgn(bar, region, true) == 0 && let Some(r) = region {
                let _ = DeleteObject(r.into());
            }
            // (TranslucentTB paints the bar's background anew when told: without it a grown piece keeps the old one)
            if let Ok(t) = FindWindowW(w!("TTB_WorkerWindow"), w!("TTB_WorkerWindow")) {
                let _ = PostMessageW(Some(t), RegisterWindowMessageW(w!("TTB_ForceRefreshTaskbar")), WPARAM(0), LPARAM(bar.0 as isize));
            }
        }
    }

    /// Lays our background on `bar`, or (`None`) asks Explorer to paint its own again.
    fn paint(bar: HWND, color: Option<u32>) {
        #[repr(C)]
        struct Accent {
            state: u32,
            flags: u32,
            color: u32,
            animation: u32,
        }
        #[repr(C)]
        struct Data {
            attribute: u32,
            value: *mut c_void,
            size: usize,
        }
        type Set = unsafe extern "system" fn(HWND, *mut Data) -> BOOL;
        /// `WCA_ACCENT_POLICY` and `ACCENT_ENABLE_TRANSPARENTGRADIENT`: in no header, the same since Windows 10 came out.
        const POLICY: u32 = 19;
        const CLEAR: u32 = 2;
        const WM_DWMCOMPOSITIONCHANGED: u32 = 0x031E;
        let Some(color) = color else {
            let _ = unsafe { PostMessageW(Some(bar), WM_DWMCOMPOSITIONCHANGED, WPARAM(1), LPARAM(0)) };
            return;
        };
        static SET: std::sync::OnceLock<Option<Set>> = std::sync::OnceLock::new();
        let set = *SET.get_or_init(|| unsafe {
            let f = GetProcAddress(GetModuleHandleW(w!("user32.dll")).ok()?, windows::core::s!("SetWindowCompositionAttribute"))?;
            Some(std::mem::transmute::<unsafe extern "system" fn() -> isize, Set>(f))
        });
        if let Some(set) = set {
            let mut accent = Accent { state: CLEAR, flags: 2, color, animation: 0 };
            let mut data = Data { attribute: POLICY, value: &mut accent as *mut Accent as *mut c_void, size: size_of::<Accent>() };
            let _ = unsafe { set(bar, &mut data) };
        }
    }

    /// The bars' background: Explorer lays its own again now and then (Start opens, the theme changes), so it is laid at every look.
    fn paint_all(s: &mut State) {
        let clear = s.look.map_or(0, |l| l.clear);
        if clear > 0 {
            let color = super::tint(clear, !crate::accent::system_is_dark());
            bars().into_iter().for_each(|b| paint(b, Some(color)));
        } else if s.cleared {
            bars().into_iter().for_each(|b| paint(b, None));
        }
        s.cleared = clear > 0;
    }

    fn move_list(list: HWND, x: i32) {
        // (Async: the window is Explorer's, this thread must not wait for it)
        let _ = unsafe { SetWindowPos(list, None, x, 0, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS) };
    }

    /// The mark on a window we put away. It is the window's own, so it outlives us: after a crash the next program knows what to bring back.
    const PUT_AWAY: PCWSTR = w!("rustyfiles-put-away");

    fn is_put_away(h: HWND) -> bool {
        !unsafe { GetPropW(h, PUT_AWAY) }.is_invalid()
    }

    fn bring_back(h: HWND) {
        unsafe {
            let _ = RemovePropW(h, PUT_AWAY);
            let _ = ShowWindowAsync(h, SW_SHOWNA);
        }
    }

    /// The bars as Windows has them, after a program that shaped them ended without putting them back (a crash).
    pub fn rescue() {
        for bar in bars() {
            shape(bar, None);
            children(bar).into_iter().filter(|h| is_put_away(*h)).for_each(bring_back);
            paint(bar, None);
        }
    }

    /// Puts away what stands beside the notification area.
    fn hide_others(s: &mut State, bar: HWND) {
        for h in children(bar) {
            let shown = unsafe { IsWindowVisible(h) }.as_bool();
            if !(shown || is_put_away(h)) || class_of(h) == "TrayNotifyWnd" {
                continue;
            }
            if !s.hidden.contains(&(h.0 as isize)) {
                s.hidden.push(h.0 as isize);
            }
            if shown {
                unsafe {
                    let _ = SetPropW(h, PUT_AWAY, Some(windows::Win32::Foundation::HANDLE(1 as *mut c_void)));
                    let _ = ShowWindowAsync(h, SW_HIDE);
                }
            }
        }
    }

    fn show_others(s: &mut State) {
        for h in s.hidden.drain(..) {
            bring_back(hwnd(h));
        }
    }

    /// Looks at every bar and applies what is asked for; a bar that has it already is not touched.
    fn apply(s: &mut State) {
        let Some(look) = s.look else { return };
        let full = if look.fill_maximized { maximized_on() } else { Vec::new() };
        let bars = bars();
        s.shaped.retain(|h, _| bars.iter().any(|b| b.0 as isize == *h));
        paint_all(s);
        for bar in bars {
            if look.clock_only {
                hide_others(s, bar);
            }
            let (mut b, list) = read(bar, look.clock_only);
            if look.center && let (Some(list), Some(apps)) = (list, b.apps) {
                let parent = unsafe { GetParent(list) }.map_or(0, |p| rect_of(p).left) - rect_of(bar).left;
                let left = rect_of(list).left - rect_of(bar).left;
                let free = (b.others.iter().filter(|o| o.1 <= b.size.0 / 2).map(|o| o.1).max().unwrap_or(0), b.tray.map_or(b.size.0, |t| t.0));
                let to = centred(b.size.0, left, apps, free);
                if (to - left).abs() > 1 {
                    s.moved.entry(list.0 as isize).or_insert(left - parent);
                    move_list(list, to - parent);
                    b.apps = Some((apps.0 + to - left, apps.1 + to - left));
                }
            }
            let mon: HMONITOR = unsafe { MonitorFromWindow(bar, MONITOR_DEFAULTTONEAREST) };
            let filled = (look.fill_switching && s.switching) || full.contains(&(mon.0 as isize));
            let want = pieces(&b, &look, filled, !look.tray_on_hover || s.tray_shown);
            if s.shaped.get(&(bar.0 as isize)) != want.as_ref() {
                shape(bar, want.as_ref());
                match want {
                    Some(w) => s.shaped.insert(bar.0 as isize, w),
                    None => s.shaped.remove(&(bar.0 as isize)),
                };
            }
        }
    }

    /// Everything as Windows has it.
    fn put_back(s: &mut State) {
        for bar in bars() {
            if s.shaped.remove(&(bar.0 as isize)).is_some() {
                shape(bar, None);
            }
        }
        put_back_buttons(s);
        show_others(s);
        s.look = None;
        paint_all(s);
    }

    fn put_back_buttons(s: &mut State) {
        for (list, x) in s.moved.drain() {
            move_list(hwnd(list), x);
        }
    }

    /// Whether the pointer is over a bar's notification area.
    fn over_tray() -> bool {
        let mut p = POINT::default();
        if unsafe { GetCursorPos(&mut p) }.is_err() {
            return false;
        }
        bars().into_iter().filter_map(|b| child(b, w!("TrayNotifyWnd"))).any(|t| {
            let r = rect_of(t);
            (r.left..r.right).contains(&p.x) && (r.top..r.bottom).contains(&p.y)
        })
    }

    fn unhook(h: isize) {
        if h != 0 {
            let _ = unsafe { UnhookWinEvent(HWINEVENTHOOK(h as *mut c_void)) };
        }
    }

    fn hook(from: u32, to: u32, pid: u32, tid: u32) -> isize {
        unsafe { SetWinEventHook(from, to, None, Some(on_event), pid, tid, WINEVENT_OUTOFCONTEXT) }.0 as isize
    }

    fn deafen(s: &mut State) {
        for h in s.hooks.drain(..) {
            unhook(h);
        }
        unhook(std::mem::take(&mut s.front).0);
    }

    /// Listens to the taskbar's thread and to which window is in front.
    fn listen(s: &mut State) {
        deafen(s);
        let Some(look) = s.look else { return };
        if let Ok(bar) = unsafe { FindWindowW(w!("Shell_TrayWnd"), None) } {
            let mut pid = 0;
            let tid = unsafe { GetWindowThreadProcessId(bar, Some(&mut pid)) };
            // (buttons come and go as CREATE and DESTROY of their window's client; the bar and its parts as SHOW, HIDE, LOCATIONCHANGE)
            s.hooks.push(hook(EVENT_OBJECT_CREATE, EVENT_OBJECT_HIDE, pid, tid));
            s.hooks.push(hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, pid, tid));
        }
        if look.fill_maximized || look.fill_switching || look.clear > 0 {
            s.hooks.push(hook(EVENT_SYSTEM_FOREGROUND, EVENT_SYSTEM_FOREGROUND, 0, 0));
            s.hooks.push(hook(EVENT_SYSTEM_MINIMIZESTART, EVENT_SYSTEM_MINIMIZEEND, 0, 0));
            front_changed(s, unsafe { GetForegroundWindow() });
        }
    }

    /// Takes the look: listens or stops listening, and shapes the bars or puts them back.
    fn take(s: &mut State, look: Option<Look>) {
        s.look = look;
        listen(s);
        let window = Some(hwnd(s.window));
        if look.is_some_and(|l| l.split && l.tray_on_hover) {
            unsafe { SetTimer(window, HOVER, HOVER_MS, None) };
        } else {
            let _ = unsafe { KillTimer(window, HOVER) };
            s.tray_shown = false;
        }
        match look {
            Some(l) => {
                if !l.center {
                    put_back_buttons(s);
                }
                if !l.clock_only {
                    show_others(s);
                }
                settle();
            }
            None => put_back(s),
        }
    }

    /// The window in front changed: Alt+Tab opened or closed, and the window whose maximising is heard from now on.
    fn front_changed(s: &mut State, h: HWND) {
        s.switching = matches!(class_of(h).as_str(), "MultitaskingViewFrame" | "TaskSwitcherWnd" | "XamlExplorerHostIslandWindow");
        unhook(s.front.0);
        let mut pid = 0;
        let tid = unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
        let hooked = if s.look.is_some_and(|l| l.fill_maximized) && tid != 0 { hook(EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_LOCATIONCHANGE, pid, tid) } else { 0 };
        s.front = (hooked, h.0 as isize);
    }

    /// The bars are looked at a moment from now (each call puts it off again).
    fn settle() {
        unsafe { SetTimer(Some(hwnd(WINDOW.get())), SETTLE, SETTLE_MS, None) };
    }

    /// The look at the bars that [`settle`] asked for, with what came in meanwhile first.
    fn settled(s: &mut State) {
        if NEW_EXPLORER.take() {
            // (new windows, nothing of ours on them)
            s.shaped.clear();
            s.moved.clear();
            s.hidden.clear();
            listen(s);
            s.again = true;
        }
        if let Some(look) = NEW_LOOK.take() {
            take(s, look);
        }
        if s.look.is_some_and(|l| l.fill_maximized || l.fill_switching) {
            let front = unsafe { GetForegroundWindow() };
            if front.0 as isize != s.front.1 {
                front_changed(s, front);
            }
        }
        apply(s);
        let window = Some(hwnd(s.window));
        if std::mem::take(&mut s.again) {
            unsafe { SetTimer(window, SETTLE, SLID_MS, None) };
        } else {
            let _ = unsafe { KillTimer(window, SETTLE) };
        }
    }

    unsafe extern "system" fn on_event(_: HWINEVENTHOOK, event: u32, h: HWND, object: i32, _: i32, _: u32, _: u32) {
        STATE.with(|s| {
            let Ok(mut s) = s.try_borrow_mut() else {
                settle();
                return;
            };
            let relevant = match event {
                EVENT_SYSTEM_FOREGROUND => {
                    front_changed(&mut s, h);
                    true
                }
                // (a window that moves tells of every step: only the one in front, and only itself, not its caret or its parts)
                EVENT_OBJECT_LOCATIONCHANGE if h.0 as isize == s.front.1 => object == OBJID_WINDOW.0,
                EVENT_OBJECT_LOCATIONCHANGE => object == OBJID_WINDOW.0 && matches!(class_of(h).as_str(), "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "MSTaskListWClass" | "MSTaskSwWClass" | "TrayNotifyWnd" | "ReBarWindow32"),
                EVENT_OBJECT_CREATE | EVENT_OBJECT_DESTROY => object == OBJID_CLIENT.0,
                _ => object == OBJID_WINDOW.0,
            };
            if relevant {
                s.again = true;
                settle();
            }
        });
    }

    unsafe extern "system" fn proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        match msg {
            WM_CLOSE => {
                let _ = unsafe { DestroyWindow(h) };
                return LRESULT(0);
            }
            WM_DESTROY => {
                unsafe { PostQuitMessage(0) };
                return LRESULT(0);
            }
            WM_TIMER => {
                STATE.with(|s| {
                    // (in use: the timer comes again)
                    let Ok(mut s) = s.try_borrow_mut() else { return };
                    if wp.0 == SETTLE {
                        settled(&mut s);
                    } else if over_tray() != s.tray_shown {
                        s.tray_shown = !s.tray_shown;
                        apply(&mut s);
                    }
                });
                return LRESULT(0);
            }
            WM_LOOK => {
                NEW_LOOK.set(Some(*unsafe { Box::from_raw(lp.0 as *mut Option<Look>) }));
                settle();
                return LRESULT(0);
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE | WM_THEMECHANGED | WM_DWM_COLOR => settle(),
            m if m != 0 && m == RESTARTED.get() => {
                NEW_EXPLORER.set(true);
                settle();
            }
            _ => {}
        }
        unsafe { DefWindowProcW(h, msg, wp, lp) }
    }

    pub fn tell(window: &AtomicIsize, look: Option<Look>) {
        let h = window.load(Ordering::Acquire);
        if h > 0 {
            let look = Box::into_raw(Box::new(look));
            if unsafe { PostMessageW(Some(hwnd(h)), WM_LOOK, WPARAM(0), LPARAM(look as isize)) }.is_err() {
                drop(unsafe { Box::from_raw(look) });
            }
        }
    }

    pub fn close(window: &AtomicIsize) {
        let h = window.swap(-1, Ordering::AcqRel);
        if h > 0 {
            let _ = unsafe { PostMessageW(Some(hwnd(h)), WM_CLOSE, WPARAM(0), LPARAM(0)) };
        }
    }

    /// Starts the thread and waits for its window (a moment: nothing of Explorer's is asked before that), so that no look told to it is lost.
    pub fn start(look: Look) -> Shaper {
        let window = Arc::new(AtomicIsize::new(0));
        let (ready_tx, ready) = std::sync::mpsc::channel();
        let (ended_tx, ended) = std::sync::mpsc::channel();
        let out = window.clone();
        let spawned = std::thread::Builder::new().name("rf-taskbarlook".into()).spawn(move || {
            run(look, &out, ready_tx);
            let _ = ended_tx.send(());
        });
        match spawned {
            Ok(_) => {
                let _ = ready.recv_timeout(std::time::Duration::from_secs(2));
            }
            Err(e) => log::warn!("taskbar look: the thread did not start: {e}"),
        }
        Shaper { window, ended }
    }

    fn run(look: Look, out: &AtomicIsize, ready: std::sync::mpsc::Sender<()>) {
        unsafe {
            let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
            let instance = GetModuleHandleW(None).unwrap_or_default();
            let class = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: instance.into(), lpszClassName: w!("rf-taskbarlook"), ..Default::default() };
            RegisterClassW(&class);
            // (a hidden top-level window: a message-only one is not sent "TaskbarCreated" nor WM_DISPLAYCHANGE)
            let Ok(h) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("rf-taskbarlook"), w!(""), WS_POPUP, 0, 0, 0, 0, None, None, Some(instance.into()), None) else {
                log::warn!("taskbar look: no window");
                return;
            };
            if out.compare_exchange(0, h.0 as isize, Ordering::AcqRel, Ordering::Acquire).is_err() {
                let _ = DestroyWindow(h);
                return;
            }
            WINDOW.set(h.0 as isize);
            RESTARTED.set(RegisterWindowMessageW(w!("TaskbarCreated")));
            let _ = ready.send(());
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                *s = State { window: h.0 as isize, ..Default::default() };
                take(&mut s, Some(look));
            });
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                DispatchMessageW(&msg);
            }
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                deafen(&mut s);
                put_back(&mut s);
            });
            if com {
                CoUninitialize();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This PC's bar: at the top of a 4K screen at 125 %, Start, 18 buttons, the notification area.
    fn bar() -> Bar {
        Bar { size: (3840, 50), on_top: true, scale: 1.25, others: vec![(0, 60)], apps: Some((64, 870)), tray: Some((3247, 3840)) }
    }

    #[test]
    fn a_clear_bar_is_darkened_or_on_a_light_theme_lightened() {
        assert_eq!([tint(1, false), tint(15, false), tint(100, false)], [0x0200_0000, 0x2600_0000, 0xFF00_0000]);
        assert_eq!((tint(50, true), tint(0, false), tint(200, false)), (0x7FFF_FFFF, 0x0100_0000, 0xFF00_0000));
    }

    #[test]
    fn one_piece_keeps_its_margins_on_the_right_sides() {
        let look = Look { radius: 10, margin_ends: 4, margin_edge: 2, margin_inner: 4, ..Default::default() };
        assert_eq!(pieces(&bar(), &look, false, true), Some((vec![Rect::new(5, 3, 3835, 45)], 13)));
        let below = Bar { on_top: false, ..bar() };
        assert_eq!(pieces(&below, &look, false, true), Some((vec![Rect::new(5, 5, 3835, 47)], 13)));
    }

    #[test]
    fn split_hugs_the_buttons_and_leaves_the_notification_area_apart() {
        let look = Look { radius: 10, split: true, ..Default::default() };
        let (r, _) = pieces(&bar(), &look, false, true).unwrap();
        assert_eq!(r, [Rect::new(0, 0, 875, 50), Rect::new(3242, 0, 3840, 50)], "Start and the buttons are one piece");
        let (r, _) = pieces(&bar(), &look, false, false).unwrap();
        assert_eq!(r.len(), 1, "the notification area only under the pointer");
        let centred = Bar { apps: Some((1517, 2323)), ..bar() };
        assert_eq!(pieces(&centred, &look, false, true).unwrap().0.len(), 3, "Start, the buttons, the notification area");
        let crowded = Bar { apps: Some((64, 3247)), ..bar() };
        assert_eq!(pieces(&crowded, &look, false, true).unwrap().0.len(), 2);
        let empty = Bar { others: vec![], apps: None, tray: None, ..bar() };
        assert_eq!(pieces(&empty, &look, false, true).unwrap().0, [Rect::new(0, 0, 3840, 50)], "nothing could be read: one whole piece");
    }

    #[test]
    fn windows_own_look_when_filled_vertical_or_too_thin() {
        let look = Look { radius: 10, ..Default::default() };
        assert_eq!(pieces(&bar(), &look, true, true), None);
        assert_eq!(pieces(&Bar { size: (78, 2160), ..bar() }, &look, false, true), None);
        assert_eq!(pieces(&bar(), &Look { margin_edge: 20, margin_inner: 20, ..look }, false, true), None);
        assert_eq!(pieces(&bar(), &Look { radius: 90, ..look }, false, true).unwrap().1, 25, "never rounder than half its height");
    }

    #[test]
    fn the_buttons_go_to_the_middle_and_never_over_their_neighbours() {
        // 806 px of buttons that begin 4 px into their window
        let to = centred(3840, 60, (64, 870), (60, 3247));
        assert_eq!(to + 4 + 806 / 2, 1920);
        assert_eq!(centred(3840, to, (to + 4, to + 810), (60, 3247)), to, "already there: it stays");
        let wide = centred(3840, 60, (64, 3064), (60, 3247));
        assert_eq!(wide + 4 + 3000, 3247, "pushed left by the notification area");
        assert_eq!(centred(3840, 60, (64, 3840), (60, 3247)) + 4, 60, "more than there is room for: from the start");
    }
}
