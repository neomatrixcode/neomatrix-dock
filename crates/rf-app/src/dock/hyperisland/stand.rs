//! Where HyperIsland stands: on the Dock's middle island, or, with the Dock off ("alerts beside Windows' taskbar"), at an edge of the
//! screen's work area, so right above Windows' own taskbar. Everything the capsule asks of the Dock's host goes through here.

use std::cell::RefCell;
use std::rc::Rc;

use gpui::{App, Global};
use rf_win::dock::hyperisland::{Form, FULL_SCREEN_LIFT, GAP};
use rf_win::dock::layout::Rect;

use crate::dock::backdrop::{self, IslandGlass};
use crate::dock::host::{self, Kind, MonId};
use crate::settings::{FlyoutsMonitor, FlyoutsPlace, Settings};

/// The alerts' own place while the Dock is off. The monitors are read when an alert comes up, never watched.
pub(super) struct Solo {
    glass: Rc<RefCell<IslandGlass>>,
    monitors: Vec<Monitor>,
    active: MonId,
    place: FlyoutsPlace,
    /// Only for as long as the alerts run: Windows' own box comes back with the next key press after it.
    _native: Option<rf_win::sysstatus::Subscription>,
}

impl Global for Solo {}

#[derive(Clone, Copy)]
struct Monitor {
    rect: Rect,
    work: Rect,
    scale: f32,
}

fn rect_of(r: rf_core::desktop::geom::Rect) -> Rect {
    Rect::new(r.left, r.top, r.right, r.bottom)
}

fn read_monitors() -> Vec<Monitor> {
    rf_win::desktop::monitors::list().iter().map(|m| Monitor { rect: rect_of(m.rect), work: rect_of(m.work), scale: m.dpi as f32 / 96.0 }).collect()
}

/// Whether Windows' taskbar is at the top: it takes its room from the top of the main screen (the first of the list), or, on a screen
/// it keeps no room on (it hides by itself), it stands there. Pure but for that last look.
fn taskbar_on_top(monitors: &[Monitor]) -> bool {
    let Some(m) = monitors.first() else { return false };
    if m.work != m.rect {
        return m.work.top > m.rect.top;
    }
    rf_win::flyouts::taskbar_rect().is_some_and(|b| b.width() > b.height() && (b.top + b.bottom) / 2 < (m.rect.top + m.rect.bottom) / 2)
}

pub(super) fn begin_solo(cx: &mut App) {
    let native = rf_win::flyouts::hide_native();
    cx.set_global(Solo { glass: Rc::new(RefCell::new(IslandGlass::new())), monitors: read_monitors(), active: MonId::HOME, place: FlyoutsPlace::default(), _native: native });
    look_again(cx);
}

pub(super) fn end_solo(cx: &mut App) {
    if cx.has_global::<Solo>() {
        cx.remove_global::<Solo>();
    }
}

pub(super) fn is_solo(cx: &App) -> bool {
    cx.has_global::<Solo>()
}

/// Before an alert is placed: the monitors, the taskbar's colour and the chosen place as they are now.
pub(super) fn look_again(cx: &mut App) {
    if !is_solo(cx) {
        return;
    }
    let place = cx.try_global::<Settings>().map(|s| s.flyouts_place).unwrap_or_default();
    let solo = cx.global_mut::<Solo>();
    solo.monitors = read_monitors();
    solo.place = place.at_edge(taskbar_on_top(&solo.monitors));
    solo.glass.borrow_mut().set_backdrop_dark(Some(rf_win::accent::system_is_dark()), backdrop::now_ms());
}

pub(super) fn monitors(cx: &App) -> Vec<(MonId, Rect)> {
    match cx.try_global::<Solo>() {
        Some(s) => s.monitors.iter().enumerate().map(|(i, m)| (MonId(i as u32), m.rect)).collect(),
        None => host::dock_monitors(cx).into_iter().map(|(m, info)| (m, info.rect)).collect(),
    }
}

/// Whether the alerts stay on the main screen wherever the user works.
pub(super) fn main_screen_only(cx: &App) -> bool {
    is_solo(cx) && cx.try_global::<Settings>().is_some_and(|s| s.flyouts_monitor == FlyoutsMonitor::Main)
}

pub(super) fn claim(mon: MonId, cx: &mut App) {
    if is_solo(cx) {
        cx.global_mut::<Solo>().active = mon;
    } else {
        host::claim_active(mon, cx);
    }
}

pub(super) fn active(cx: &App) -> MonId {
    cx.try_global::<Solo>().map_or_else(|| host::active(cx), |s| s.active)
}

fn solo_monitor(s: &Solo) -> Option<&Monitor> {
    s.monitors.get(s.active.0 as usize).or(s.monitors.first())
}

pub(super) fn full_screen(mon: MonId, cx: &App) -> bool {
    match cx.try_global::<Solo>() {
        Some(s) => solo_monitor(s).is_some_and(|m| rf_win::dock::fullscreen::on_monitor(m.rect)),
        None => host::is_fullscreen_on(mon, cx),
    }
}

pub(super) fn scale(cx: &App) -> Option<f32> {
    match cx.try_global::<Solo>() {
        Some(s) => solo_monitor(s).map(|m| m.scale),
        None => host::monitor_work(cx).map(|(scale, _)| scale),
    }
}

/// What the capsule stands on. Beside Windows' taskbar that is the work area's edge itself.
pub(super) fn anchor(cx: &App) -> Option<Rect> {
    match cx.try_global::<Solo>() {
        Some(s) => solo_monitor(s).map(|m| m.work),
        None => host::visible_glass_rect(Kind::Middle, cx),
    }
}

pub(super) fn glass(cx: &App) -> Option<Rc<RefCell<IslandGlass>>> {
    match cx.try_global::<Solo>() {
        Some(s) => Some(s.glass.clone()),
        None => host::island_glass(Kind::Middle, cx),
    }
}

/// The place chosen for the alerts beside Windows' taskbar (`None`: they stand on the Dock).
pub(super) fn place(cx: &App) -> Option<FlyoutsPlace> {
    cx.try_global::<Solo>().map(|s| s.place)
}

/// How opaque the capsule is asked to be (`None`: the glass as it is).
pub(super) fn opacity(cx: &App) -> Option<f32> {
    if !is_solo(cx) {
        return None;
    }
    cx.try_global::<Settings>().map(|s| s.flyouts_opacity.min(100)).filter(|v| *v > 0).map(|v| f32::from(v) / 100.0)
}

/// Whether nothing behind the capsule can be seen.
pub(super) fn solid(cx: &App) -> bool {
    opacity(cx).is_some_and(|o| o >= 1.0)
}

/// The capsule of `size` (w, h) at `place` of the work area `work` (device px). Pure.
pub(super) fn rect_at(place: FlyoutsPlace, size: (i32, i32), work: Rect, unit: f32) -> Rect {
    let (w, h) = size;
    let (gap, side) = ((GAP * unit).round() as i32, (FULL_SCREEN_LIFT * unit).round() as i32);
    use FlyoutsPlace::*;
    let left = match place {
        BottomLeft | TopLeft => work.left + side,
        Taskbar | BottomCenter | TopCenter => (work.left + work.right) / 2 - w / 2,
        BottomRight | TopRight => work.right - side - w,
    };
    let top = if place.at_top() { work.top + gap } else { work.bottom - gap - h };
    Rect::new(left, top, left + w, top + h)
}

/// The monitor's work area is what an alert in full screen stands on too: the game's or the video's window covers the taskbar, and the
/// capsule keeps the place the user knows.
pub(super) fn target(form: Form, dock_rect: Rect, cx: &App, unit: f32) -> Rect {
    match (place(cx), anchor(cx)) {
        (Some(p), Some(work)) if form != Form::Hidden => rect_at(p, (dock_rect.width(), dock_rect.height()), work, unit),
        _ => dock_rect,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_capsule_keeps_inside_the_work_area_at_every_place() {
        // a second 4K monitor at 150 %, left of the main one, with a taskbar of 60 px
        let work = Rect::new(-3840, 0, 0, 2100);
        for p in FlyoutsPlace::ALL {
            let r = rect_at(p, (330, 54), work, 1.5);
            assert!(r.left >= work.left && r.right <= work.right && r.top >= work.top && r.bottom <= work.bottom, "{p:?}: {r:?}");
            assert_eq!((r.width(), r.height()), (330, 54));
        }
        assert_eq!(rect_at(FlyoutsPlace::BottomCenter, (330, 54), work, 1.5), Rect::new(-2085, 2034, -1755, 2088));
        assert_eq!(rect_at(FlyoutsPlace::TopRight, (330, 54), work, 1.5), Rect::new(-366, 12, -36, 66));
    }

    #[test]
    fn at_the_taskbar_is_the_edge_the_taskbar_keeps_its_room_at() {
        let screen = Rect::new(0, 0, 3840, 2160);
        let with = |work| [Monitor { rect: screen, work, scale: 1.25 }];
        assert!(taskbar_on_top(&with(Rect::new(0, 50, 3840, 2160))));
        assert!(!taskbar_on_top(&with(Rect::new(0, 0, 3840, 2110))));
        assert!(!taskbar_on_top(&with(Rect::new(62, 0, 3840, 2160))), "at the left: the alerts stand at the bottom");
        assert!(!taskbar_on_top(&[]));
        assert_eq!(FlyoutsPlace::Taskbar.at_edge(true), FlyoutsPlace::TopCenter);
        assert_eq!(FlyoutsPlace::Taskbar.at_edge(false), FlyoutsPlace::BottomCenter);
        assert_eq!(FlyoutsPlace::BottomLeft.at_edge(true), FlyoutsPlace::BottomLeft, "a chosen place stays");
    }
}
