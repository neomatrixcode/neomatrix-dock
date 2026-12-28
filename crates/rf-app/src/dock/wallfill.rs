//! Settings › Dock › "Colours from the wallpaper": the solid background of the dock and of the right island in the colours of the
//! desktop's picture (`rf_win::dock::wallcolor`). Off: nothing runs. On: which picture is there is asked every [`EVERY`]; it is read
//! again only when it is another one.

use std::time::Duration;

use gpui::*;
use rf_win::dock::wallcolor::{self, Source};

use crate::settings::Settings;

const EVERY: Duration = Duration::from_secs(15);

#[derive(Default)]
struct WallFill {
    task: Option<Task<()>>,
    colours: Option<[u32; 2]>,
}

impl Global for WallFill {}

/// Follows the settings: at the dock's start and at each change.
pub fn sync(cx: &mut App) {
    let on = cx.try_global::<Settings>().is_some_and(|s| s.dock_fill_wallpaper);
    if !cx.has_global::<WallFill>() {
        if !on {
            return;
        }
        cx.set_global(WallFill::default());
    }
    if on != cx.global::<WallFill>().task.is_some() {
        let task = on.then(|| watch(cx));
        // (what was read stays for when it is on again: the same picture is most likely still there)
        cx.global_mut::<WallFill>().task = task;
    }
    give(cx);
}

/// Gives the islands the colours of the moment.
fn give(cx: &mut App) {
    let Some(s) = cx.try_global::<Settings>() else { return };
    let (on, same) = (s.dock_fill_wallpaper, s.dock_fill_same);
    let own = cx.global::<WallFill>().colours.filter(|_| on).map(|[dock, island]| [dock, if same { dock } else { island }]);
    if super::look::set_wall_fills(own) {
        cx.refresh_windows();
    }
}

fn watch(cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        let mut last: Option<Source> = None;
        loop {
            let known = last.clone();
            let (now, read) = cx
                .background_executor()
                .spawn(async move {
                    let now = wallcolor::source();
                    let read = now.as_ref().filter(|n| Some(*n) != known.as_ref()).map(wallcolor::colours);
                    (now, read)
                })
                .await;
            match read {
                Some(Ok(c)) => {
                    log::info!("dock: the wallpaper's colours are {:06X} and {:06X}", c[0], c[1]);
                    cx.update(|cx| {
                        cx.global_mut::<WallFill>().colours = Some(c);
                        give(cx);
                    });
                }
                // (a picture of a kind that is not read, or half written: the last colours stay)
                Some(Err(e)) => log::warn!("dock: the wallpaper's colours were not read: {e:#}"),
                None => {}
            }
            if now.is_some() {
                last = now;
            }
            cx.background_executor().timer(EVERY).await;
        }
    })
}
