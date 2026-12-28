//! The shape of Windows' own taskbar (`rf_win::taskbar_look`) follows its settings, in the main process: rounded corners, margins,
//! pieces and the buttons in the middle, while the Dock is off or a capsule beside it.

use std::time::Duration;

use gpui::{App, AppContext as _, Global};
use rf_win::taskbar_look::{Look, Shaper};

use crate::settings::Settings;

#[derive(Default)]
struct Shape {
    /// Started with the first look and kept: see [`Shaper`].
    shaper: Option<Shaper>,
    look: Option<Look>,
}

impl Global for Shape {}

/// What the settings ask for (`None`: Windows' own look). Pure.
fn wanted(s: &Settings) -> Option<Look> {
    (s.taskbar_look && (!s.dock_enabled || (s.dock_capsule && !s.dock_capsule_tray))).then(|| Look {
        radius: s.taskbar_radius.into(),
        margin_ends: s.taskbar_margin_ends.into(),
        margin_edge: s.taskbar_margin_edge.into(),
        margin_inner: s.taskbar_margin_inner.into(),
        split: s.taskbar_split,
        tray_on_hover: s.taskbar_tray_hover,
        fill_maximized: s.taskbar_fill_maximized,
        fill_switching: s.taskbar_fill_switching,
        center: s.taskbar_center,
        clear: s.taskbar_clear,
        clock_only: s.taskbar_clock_only,
    })
}

/// From now on the taskbar has the look of the settings, until the program ends: it is put back then.
pub(crate) fn follow(cx: &mut App) {
    cx.set_global(Shape::default());
    sync(cx);
    cx.observe_global::<Settings>(sync).detach();
    cx.on_app_quit(|cx| {
        let shaper = cx.global_mut::<Shape>().shaper.take();
        cx.background_spawn(async move {
            if let Some(s) = shaper {
                s.finish(Duration::from_millis(800));
            }
        })
    })
    .detach();
}

fn sync(cx: &mut App) {
    let s = cx.global::<Settings>();
    if s.dock_enabled && s.dock_capsule {
        crate::pair::watch(crate::pair::Who::Main);
    }
    let want = wanted(cx.global::<Settings>());
    // (every settings change comes here: the global is touched only when it is about the taskbar)
    if cx.global::<Shape>().look == want {
        return;
    }
    let shape = cx.global_mut::<Shape>();
    shape.look = want;
    match (&shape.shaper, want) {
        (Some(s), look) => s.set(look),
        (None, Some(look)) => shape.shaper = Some(Shaper::start(look)),
        (None, None) => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_while_its_switch_is_on_and_the_dock_is_off() {
        let on = Settings { taskbar_look: true, dock_enabled: false, taskbar_radius: 12, taskbar_center: true, taskbar_clear: 15, ..Default::default() };
        assert_eq!(wanted(&Settings::default()), None);
        assert_eq!(wanted(&Settings { dock_enabled: true, ..on.clone() }), None);
        assert_eq!(wanted(&Settings { dock_enabled: true, dock_capsule: true, ..on.clone() }), wanted(&on), "the capsule leaves Windows' taskbar");
        assert_eq!(wanted(&Settings { dock_enabled: true, dock_capsule: true, dock_capsule_tray: true, ..on.clone() }), None, "the taskbar is hidden then");
        assert_eq!(wanted(&on), Some(Look { radius: 12, fill_maximized: true, fill_switching: true, center: true, clear: 15, ..Default::default() }));
    }
}
