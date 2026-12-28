//! The widgets of the middle island (Settings › Dock › Middle island, all off): the track that plays, the clock with the weather, the PC's
//! load, what is left of the Claude plan, the GitHub contributions. They stand IN the row of icons, where the user drags them
//! (`rf_win::dock::widget::insert`), on the main monitor's dock.
//!
//! WHAT A WIDGET LOOKS LIKE is the user's choice for each one: a card, as high as the icons and in two lines, or one line. On the thin dock
//! both are one line. Its width comes from here (`length`) and is the item's own: the magnification passes it by.
//!
//! WHAT RUNS. A widget that is off has no thread, no timer and no request. The PC's load, the clock and the plan are read only while the
//! dock is on the screen ([`sync`] is told when it goes and comes); the track is told by Windows; the weather and GitHub are asked
//! twice an hour or less.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt as _;
use gpui::*;
use rf_ui::{FluentBuilder as _, Icon, IconName as L, h_flex, v_flex};
use rf_win::dock::clock::{self, ClockLines};
use rf_win::dock::meters::{Load, Meters, short_bytes};
use rf_win::dock::widget::{self, Day, PlanUse, WidgetKind};
use rf_win::dock::{DockItem, Place};
use rf_win::sysstatus::media::{self, Transport};
use rf_win::weather::Observation;
use rf_win::weather_location::LocatedWeather;

use super::host::{self, MonId};
use super::look::{self, Palette, Tint};
use super::middle::MiddleIsland;
use super::plan;
use crate::settings::{Settings, WidgetLook};
use crate::t;

/// How often the PC's load is read while it can be seen, and how soon after the first reading (which has no rates) the second one is.
const LOAD_EVERY: Duration = Duration::from_secs(2);
const LOAD_FIRST: Duration = Duration::from_millis(300);
const PLAN_EVERY: Duration = Duration::from_secs(60);
const GITHUB_EVERY: Duration = Duration::from_secs(30 * 60);
const GITHUB_RETRY: Duration = Duration::from_secs(3 * 60);
/// The contributions page is some 200 KB.
const GITHUB_BODY: usize = 2 << 20;
/// The weeks of contributions a card shows.
const WEEKS: usize = 15;

/// The program that plays, as its widget shows it.
struct Track {
    title: String,
    artist: String,
    aumid: String,
    playing: bool,
    can_previous: bool,
    can_next: bool,
    can_toggle: bool,
    cover: Option<(u64, Arc<RenderImage>)>,
}

#[derive(Default)]
pub struct Widgets {
    track: Option<Track>,
    clock: Option<ClockLines>,
    weather: Option<Observation>,
    load: Load,
    plan: Option<PlanUse>,
    plan_read: Option<std::time::SystemTime>,
    days: Vec<Day>,
    feeds: Feeds,
}

impl Global for Widgets {}

/// What runs now. Dropping one ends it.
#[derive(Default)]
struct Feeds {
    media: Option<(media::Media, Task<()>)>,
    clock: Option<Task<()>>,
    load: Option<Task<()>>,
    plan: Option<Task<()>>,
    weather: Option<((String, bool), Task<()>)>,
    github: Option<(String, Task<()>)>,
}

pub fn look_of(kind: WidgetKind, s: &Settings) -> WidgetLook {
    match kind {
        WidgetKind::Music => s.dock_widget_music,
        WidgetKind::Clock => s.dock_widget_clock,
        WidgetKind::Load => s.dock_widget_load,
        WidgetKind::Claude => s.dock_widget_claude,
        WidgetKind::GitHub => s.dock_widget_github,
    }
}

pub fn set_look(kind: WidgetKind, s: &mut Settings, look: WidgetLook) {
    *match kind {
        WidgetKind::Music => &mut s.dock_widget_music,
        WidgetKind::Clock => &mut s.dock_widget_clock,
        WidgetKind::Load => &mut s.dock_widget_load,
        WidgetKind::Claude => &mut s.dock_widget_claude,
        WidgetKind::GitHub => &mut s.dock_widget_github,
    } = look;
}

pub fn name(kind: WidgetKind) -> &'static str {
    match kind {
        WidgetKind::Music => t!("Music widget"),
        WidgetKind::Clock => t!("Clock and weather widget"),
        WidgetKind::Load => t!("Performance widget"),
        WidgetKind::Claude => t!("Claude limits widget"),
        WidgetKind::GitHub => t!("GitHub widget"),
    }
}

/// What of the settings the island's row follows.
pub fn shape_of(s: &Settings) -> ([WidgetLook; 5], Vec<String>) {
    (WidgetKind::ALL.map(|k| look_of(k, s)), s.dock_widget_places.clone())
}

/// The row with the widgets that are on.
pub fn with_widgets(items: Vec<DockItem>, mon: MonId, cx: &App) -> Vec<DockItem> {
    let Some(s) = cx.try_global::<Settings>() else { return items };
    // (the bar of task buttons is lower than a widget and its row is laid out by other rules)
    if !mon.is_home() || super::thin::window_titles() || WidgetKind::ALL.iter().all(|k| look_of(*k, s) == WidgetLook::Off) {
        return items;
    }
    let vertical = host::vertical(cx);
    let empty = Widgets::default();
    let data = cx.try_global::<Widgets>().unwrap_or(&empty);
    let widgets = WidgetKind::ALL
        .into_iter()
        .filter(|k| look_of(*k, s) != WidgetLook::Off)
        .map(|kind| {
            let thin = length(kind, false, vertical, data, s);
            let w = if look_of(kind, s) == WidgetLook::Card { length(kind, true, vertical, data, s) } else { thin };
            DockItem::Widget { kind, w: w.max(thin), thin }
        })
        .collect();
    widget::insert(items, widgets, &s.dock_widget_places)
}

// ---------------------------------------------------------------- what runs

fn set(cx: &mut App, f: impl FnOnce(&mut Widgets)) {
    f(cx.global_mut::<Widgets>());
}

/// Starts what the widgets that are on need and stops the rest. Told at the dock's start, when a setting changed and when the dock came or
/// went.
pub fn sync(mon: MonId, cx: &mut App) {
    if !mon.is_home() {
        return;
    }
    let Some(s) = cx.try_global::<Settings>() else { return };
    let on = |k| look_of(k, s) != WidgetLook::Off;
    let [music, clock, load, claude, github] = WidgetKind::ALL.map(on);
    if !cx.has_global::<Widgets>() {
        if ![music, clock, load, claude, github].contains(&true) {
            return;
        }
        cx.set_global(Widgets::default());
    }
    let s = cx.global::<Settings>();
    let seen = !host::dock_away_on(mon, cx);
    let place = clock.then(|| (s.dock_weather_city.trim().to_string(), s.dock_weather_location)).filter(|(c, here)| !c.is_empty() || *here);
    let user = github.then(|| widget::github_user(&s.dock_github_user).map(str::to_string)).flatten();
    let f = &cx.global::<Widgets>().feeds;
    // (what is different from what runs now)
    let media = f.media.is_some() != music;
    let ticks = [(f.clock.is_some(), clock && seen), (f.load.is_some(), load && seen), (f.plan.is_some(), claude && seen)].map(|(now, want)| (now != want).then_some(want));
    let weather = f.weather.as_ref().map(|w| &w.0) != place.as_ref();
    let git = f.github.as_ref().map(|g| &g.0) != user.as_ref();
    if media {
        let feed = music.then(|| music_feed(cx));
        let old = cx.global_mut::<Widgets>().track.take().and_then(|t| t.cover);
        super::tray_strip::retire(old.into_iter().map(|c| c.1).collect(), cx);
        set(cx, |w| w.feeds.media = feed);
    }
    if let Some(want) = ticks[0] {
        let task = want.then(|| clock_feed(cx));
        set(cx, |w| w.feeds.clock = task);
    }
    if let Some(want) = ticks[1] {
        let task = want.then(|| load_feed(cx));
        set(cx, |w| w.feeds.load = task);
    }
    if let Some(want) = ticks[2] {
        let task = want.then(|| plan_feed(cx));
        set(cx, |w| w.feeds.plan = task);
    }
    if weather {
        let feed = place.map(|p| (p.clone(), weather_feed(p, cx)));
        set(cx, |w| (w.weather, w.feeds.weather) = (None, feed));
    }
    if git {
        let feed = user.map(|u| (u.clone(), github_feed(u, cx)));
        set(cx, |w| (w.days, w.feeds.github) = (Vec::new(), feed));
    }
}

fn music_feed(cx: &mut App) -> (media::Media, Task<()>) {
    let (tx, mut rx) = futures::channel::mpsc::unbounded::<media::MediaSnapshot>();
    let watch = media::subscribe(move |snap| {
        let _ = tx.unbounded_send(snap.clone());
    });
    let pump = cx.spawn(async move |cx| {
        while let Some(snap) = rx.next().await {
            cx.update(|cx| take_track(snap, cx));
        }
    });
    (watch, pump)
}

fn take_track(snap: media::MediaSnapshot, cx: &mut App) {
    let old = cx.global_mut::<Widgets>().track.take().and_then(|t| t.cover);
    let mut dropped = None;
    let track = snap.session.map(|m| {
        let cover = m.artwork.as_ref().and_then(|a| match &old {
            Some(c) if c.0 == a.id => Some(c.clone()),
            _ => super::control_centre::art_image(a).map(|i| (a.id, i)),
        });
        Track {
            title: if m.title.is_empty() { m.app.clone() } else { m.title },
            artist: if m.artist.is_empty() { m.app } else { m.artist },
            aumid: snap.aumid,
            playing: m.playing,
            can_previous: m.can_previous,
            can_next: m.can_next,
            can_toggle: m.can_toggle,
            cover,
        }
    });
    if old.as_ref().map(|c| c.0) != track.as_ref().and_then(|t| t.cover.as_ref()).map(|c| c.0) {
        dropped = old;
    }
    set(cx, |w| w.track = track);
    super::tray_strip::retire(dropped.into_iter().map(|c| c.1).collect(), cx);
}

fn clock_feed(cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        loop {
            cx.update(|cx| set(cx, |w| w.clock = Some(clock::system_lines(false))));
            let wait = clock::ms_until_next_minute(&clock::local_time());
            cx.background_executor().timer(Duration::from_millis(u64::from(wait) + 20)).await;
        }
    })
}

fn load_feed(cx: &mut App) -> Task<()> {
    // (kept: the graphics card's library is loaded once)
    static METERS: Mutex<Option<Meters>> = Mutex::new(None);
    cx.spawn(async move |cx| {
        let mut first = true;
        loop {
            let now = cx
                .background_executor()
                .spawn(async move {
                    let mut kept = METERS.lock().unwrap_or_else(|e| e.into_inner());
                    let m = kept.get_or_insert_with(Meters::default);
                    if first {
                        m.restart();
                    }
                    m.read()
                })
                .await;
            // (the first reading has no rates: the last ones stay for the moment until the second)
            cx.update(|cx| {
                set(cx, |w| {
                    let old = w.load;
                    w.load = if first { Load { cpu: old.cpu, disk: old.disk, disk_busy: old.disk_busy, down: old.down, up: old.up, ..now } } else { now };
                })
            });
            cx.background_executor().timer(if first { LOAD_FIRST } else { LOAD_EVERY }).await;
            first = false;
        }
    })
}

fn plan_feed(cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        loop {
            let known = cx.update(|cx| cx.global::<Widgets>().plan_read);
            let news = cx
                .background_executor()
                .spawn(async move {
                    let (path, at) = widget::claude_history().filter(|(_, at)| Some(*at) != known)?;
                    Some((at, widget::plan_use(&std::fs::read_to_string(path).ok()?)?))
                })
                .await;
            // (told without news too: what is left changes when a limit's time is over)
            cx.update(|cx| {
                set(cx, |w| {
                    if let Some((at, plan)) = news {
                        (w.plan_read, w.plan) = (Some(at), Some(plan));
                    }
                })
            });
            cx.background_executor().timer(PLAN_EVERY).await;
        }
    })
}

fn weather_feed((city, here): (String, bool), cx: &mut App) -> Task<()> {
    cx.spawn(async move |cx| {
        let mut feed = LocatedWeather::new(&city, here);
        let mut failures = 0u32;
        let mut good_at: Option<Instant> = None;
        loop {
            let (back, outcome) = cx
                .background_executor()
                .spawn(async move {
                    let o = feed.poll();
                    (feed, o)
                })
                .await;
            feed = back;
            failures = if matches!(outcome, rf_win::weather::Outcome::Failed) { failures + 1 } else { 0 };
            let seen = outcome.observation();
            let keep = plan::keeps_last_reading(here, &outcome, good_at.map(|t| t.elapsed()));
            if seen.is_some() {
                good_at = Some(Instant::now());
            }
            if !keep {
                cx.update(|cx| set(cx, |w| w.weather = seen));
            }
            cx.background_executor().timer(plan::next_weather_refresh(&outcome, failures)).await;
        }
    })
}

fn github_feed(user: String, cx: &mut App) -> Task<()> {
    let url = widget::github_url(&user);
    cx.spawn(async move |cx| {
        loop {
            let ask = url.clone();
            let days = cx
                .background_executor()
                .spawn(async move {
                    match rf_win::weather::http_get_limited(&ask, 15_000, GITHUB_BODY) {
                        Ok(html) => widget::contributions(&html),
                        Err(e) => {
                            log::warn!("dock: the GitHub contributions were not read: {e:#}");
                            Vec::new()
                        }
                    }
                })
                .await;
            let wait = if days.is_empty() { GITHUB_RETRY } else { GITHUB_EVERY };
            // (a miss leaves what was read before)
            if !days.is_empty() {
                cx.update(|cx| set(cx, |w| w.days = days));
            }
            cx.background_executor().timer(wait).await;
        }
    })
}

// ---------------------------------------------------------------- the click

/// A click on a widget, beside its own buttons.
pub fn clicked(kind: WidgetKind, at: Option<f32>, mon: MonId, cx: &mut App) {
    match kind {
        WidgetKind::Music => {
            let Some(aumid) = cx.try_global::<Widgets>().and_then(|w| w.track.as_ref()).map(|t| t.aumid.clone()).filter(|a| !a.is_empty()) else { return };
            std::thread::spawn(move || media::open_player(&aumid));
        }
        // (after this click's own update: the panel asks the islands back)
        WidgetKind::Clock => cx.defer(move |cx| super::panel::toggle_calendar_beside(mon, at, cx)),
        WidgetKind::Load => super::actions::open_place(Place::TaskManager),
        WidgetKind::Claude => open_page("https://claude.ai/settings/usage".into()),
        WidgetKind::GitHub => match cx.try_global::<Settings>().and_then(|s| widget::github_user(&s.dock_github_user)) {
            Some(user) => open_page(format!("https://github.com/{user}")),
            None => super::actions::run_rustyfiles(vec!["--settings=dock".to_string()]),
        },
    }
}

fn open_page(url: String) {
    std::thread::spawn(move || {
        if let Err(e) = rf_win::shell::open(std::path::Path::new(&url)) {
            log::warn!("dock: a widget's page was not opened: {e:#}");
        }
    });
}

fn transport(t: Transport, cx: &mut App) {
    if let Some((m, _)) = cx.try_global::<Widgets>().and_then(|w| w.feeds.media.as_ref()) {
        m.transport(t);
    }
}

// ---------------------------------------------------------------- the size

/// About how wide a text is at this size: the widgets' widths must be known before anything is drawn.
fn wide(text: &str, size: f32) -> f32 {
    text.chars().map(|c| if matches!(c, '.' | ':' | ' ' | ',' | '/' | '\u{a0}' | '\u{202f}') { 0.3 } else if c.is_ascii_digit() { 0.56 } else { 0.58 }).sum::<f32>() * size
}

/// How long the widget is along the dock (dock units): as a card (`big`) or as one line.
fn length(kind: WidgetKind, big: bool, vertical: bool, d: &Widgets, s: &Settings) -> u16 {
    let v = match (kind, vertical) {
        (WidgetKind::Music, _) if d.track.is_none() => 34.0,
        (WidgetKind::Music, false) => if big { 226.0 } else { 158.0 },
        (WidgetKind::Music, true) => if big { 76.0 } else { 34.0 },
        (WidgetKind::Clock, false) => {
            let own = ClockLines { time: "00:00".into(), date: "00/00/0000".into() };
            let c = d.clock.as_ref().unwrap_or(&own);
            let weather = d.weather.map_or(0.0, |o| if big { 34.0 + wide(&o.text(), 14.0) } else { 26.0 + wide(&o.text(), 12.0) });
            16.0 + weather + if big { wide(&c.time, 17.0).max(wide(&c.date, 10.5)) } else { wide(&c.time, 13.0) }
        }
        (WidgetKind::Clock, true) => (if big { 42.0 } else { 24.0 }) + if d.clock.as_ref().is_some_and(|c| c.time.contains(char::is_whitespace)) { 11.0 } else { 0.0 } + if d.weather.is_some() { if big { 34.0 } else { 30.0 } } else { 0.0 },
        (WidgetKind::Load, false) => {
            let gpu = d.load.gpu.is_some();
            if big { tiles(&d.load).iter().map(|t| t.width).sum::<f32>() + if gpu { 58.0 } else { 48.0 } } else if gpu { 172.0 } else { 118.0 }
        }
        (WidgetKind::Load, true) => (if d.load.gpu.is_some() { 3.0 } else { 2.0 }) * if big { 46.0 } else { 25.0 } + 8.0,
        (WidgetKind::Claude, false) => if big { 146.0 } else { 108.0 },
        (WidgetKind::Claude, true) => if big { 100.0 } else { 58.0 },
        (WidgetKind::GitHub, false) if widget::github_user(&s.dock_github_user).is_none() => 118.0,
        (WidgetKind::GitHub, false) => if big { 22.0 + WEEKS as f32 * 6.0 + 34.0 } else { 104.0 },
        (WidgetKind::GitHub, true) => if big { 58.0 } else { 34.0 },
    };
    v.round() as u16
}

// ---------------------------------------------------------------- the picture

/// The tints of a widget that do not follow the dock's tone.
const CLAUDE: Tint = Tint::new(0xD9_77_57, 1.0);
const GITHUB: [(u32, f32); 5] = [(0x80_80_80, 0.22), (0x2E_A0_43, 0.40), (0x2E_A0_43, 0.65), (0x2E_A0_43, 0.90), (0x4A_D8_63, 1.0)];
const CPU: Tint = Tint::new(0x4C_9A_FF, 1.0);
const MEMORY: Tint = Tint::new(0xB0_7C_FF, 1.0);
const GPU: Tint = Tint::new(0x3C_C8_8A, 1.0);
/// From here on a load is drawn as an alarm.
const HIGH: f32 = 90.0;

/// What a widget is drawn with.
struct Pen {
    k: f32,
    pal: Palette,
    big: bool,
    vertical: bool,
}

impl Pen {
    fn u(&self, v: f32) -> Pixels {
        px(v * self.k)
    }

    fn text(&self, text: impl Into<SharedString>, size: f32, strong: bool) -> Div {
        div()
            .text_size(self.u(size))
            .line_height(self.u((size * 1.25).round()))
            .whitespace_nowrap()
            .text_color(if strong { self.pal.text() } else { self.pal.text_secondary() }.hsla())
            .when(strong, |d| d.font_weight(FontWeight::MEDIUM))
            .child(text.into())
    }

    fn icon(&self, l: L, size: f32) -> Icon {
        Icon::new(l).size(self.u(size)).text_color(self.pal.text().hsla())
    }

    /// Along the dock: a row, or a column on a side edge.
    fn along(&self, gap: f32) -> Div {
        if self.vertical { v_flex() } else { h_flex() }.items_center().justify_center().gap(self.u(gap))
    }

    /// A ring filled clockwise from the top to `part` of it (0 to 1), its number in it and its name under it.
    fn ring(&self, part: Option<f32>, tint: Tint, label: &'static str) -> Div {
        const SIDE: f32 = 33.0;
        const STROKE: f32 = 3.2;
        let (track, ink, k) = (self.pal.pressed_fill().hsla(), tint.hsla(), self.k);
        let shown = part.map_or("–".to_string(), |p| format!("{:.0}", p * 100.0));
        v_flex()
            .items_center()
            .w(self.u(36.0))
            .child(
                div()
                    .relative()
                    .size(self.u(SIDE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        canvas(
                            |_, _, _| (),
                            move |b, _, window, _| {
                                let c = b.center();
                                let r = (SIDE - STROKE) / 2.0 * k;
                                let mut arc = |to: f32, color: Hsla| {
                                    let steps = (to * 48.0).ceil().max(2.0) as usize;
                                    let points: Vec<Point<Pixels>> = (0..=steps)
                                        .map(|i| {
                                            let a = (to * i as f32 / steps as f32 - 0.25) * std::f32::consts::TAU;
                                            point(c.x + px(r * a.cos()), c.y + px(r * a.sin()))
                                        })
                                        .collect();
                                    let mut path = PathBuilder::stroke(px(STROKE * k));
                                    path.add_polygon(&points, false);
                                    if let Ok(path) = path.build() {
                                        window.paint_path(path, color);
                                    }
                                };
                                arc(1.0, track);
                                if let Some(p) = part.filter(|p| *p > 0.004) {
                                    arc(p.min(1.0), ink);
                                }
                            },
                        )
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full(),
                    )
                    .child(self.text(shown, 11.0, true)),
            )
            .child(self.text(label, 8.5, false))
    }

    /// One number with its name, for the one line.
    fn figure(&self, label: impl IntoElement, value: String) -> Div {
        if self.vertical { v_flex() } else { h_flex() }.items_center().gap(self.u(if self.vertical { 0.0 } else { 4.0 })).child(label).child(self.text(value, if self.vertical { 9.5 } else { 11.5 }, true))
    }
}

/// The inside of a widget. `big`: there is room for a card's two lines.
pub fn draw(kind: WidgetKind, big: bool, vertical: bool, pal: Palette, k: f32, cx: &mut Context<MiddleIsland>) -> AnyElement {
    let pen = Pen { k, pal, big, vertical };
    let buttons = if kind == WidgetKind::Music { music_buttons(&pen, cx) } else { Vec::new() };
    let Some(d) = cx.try_global::<Widgets>() else { return div().into_any_element() };
    match kind {
        WidgetKind::Music => music(&pen, d, buttons),
        WidgetKind::Clock => time(&pen, d),
        WidgetKind::Load => load(&pen, &d.load),
        WidgetKind::Claude => claude(&pen, d),
        WidgetKind::GitHub => github(&pen, d, cx.try_global::<Settings>().is_some_and(|s| widget::github_user(&s.dock_github_user).is_some())),
    }
    .into_any_element()
}

fn music_buttons(pen: &Pen, cx: &mut Context<MiddleIsland>) -> Vec<AnyElement> {
    let Some(t) = cx.try_global::<Widgets>().and_then(|w| w.track.as_ref()) else { return Vec::new() };
    let play = (Transport::PlayPause, if t.playing { L::Pause } else { L::Play }, t.can_toggle);
    let all = [(Transport::Previous, L::SkipBack, t.can_previous), play, (Transport::Next, L::SkipForward, t.can_next)];
    // (one line, or a side edge: only the middle one)
    let shown = if pen.big && !pen.vertical { &all[..] } else { &all[1..2] };
    let hover = pen.pal.hover_fill().hsla();
    shown
        .iter()
        .map(|&(what, icon, can)| {
            div()
                .id(("dock-widget-play", what as usize))
                .flex()
                .flex_shrink_0()
                .items_center()
                .justify_center()
                .size(pen.u(24.0))
                .rounded_full()
                .when(can, |d| d.hover(move |s| s.bg(hover)))
                .when(!can, |d| d.opacity(0.35))
                .on_click(cx.listener(move |me, _, _, cx| {
                    // (the widget under the button has a click of its own: not this one)
                    if me.widget_button() && can {
                        transport(what, cx);
                    }
                }))
                .child(pen.icon(icon, 14.0))
                .into_any_element()
        })
        .collect()
}

fn music(pen: &Pen, d: &Widgets, mut buttons: Vec<AnyElement>) -> Div {
    let Some(t) = &d.track else { return pen.along(0.0).size_full().child(div().opacity(0.6).child(pen.icon(L::Music, 16.0))) };
    let side = if pen.big { 38.0 } else { 26.0 };
    let cover = div().flex_shrink_0().size(pen.u(side)).rounded(pen.u(side * 0.18)).overflow_hidden().map(|c| match &t.cover {
        Some((_, img)) => c.child(gpui::img(img.clone()).size_full().rounded(pen.u(side * 0.18))),
        None => c.bg(pen.pal.pressed_fill().hsla()).flex().items_center().justify_center().child(pen.icon(L::Music, side * 0.45)),
    });
    if pen.vertical {
        return pen.along(4.0).size_full().child(cover).when(pen.big, |c| c.children(buttons.pop()));
    }
    let words = v_flex().flex_1().min_w_0().overflow_hidden().child(pen.text(t.title.clone(), 12.0, true).truncate()).when(pen.big, |c| c.child(pen.text(t.artist.clone(), 10.5, false).truncate()));
    pen.along(8.0).size_full().pl(pen.u(if pen.big { 7.0 } else { 4.0 })).pr(pen.u(4.0)).child(cover).child(words).child(h_flex().flex_shrink_0().children(buttons))
}

fn time(pen: &Pen, d: &Widgets) -> Div {
    let Some(c) = &d.clock else { return pen.along(0.0).size_full() };
    let sizes = match (pen.vertical, pen.big) {
        (false, true) => (17.0, 10.5, 22.0, 14.0),
        (false, false) => (13.0, 0.0, 15.0, 12.0),
        (true, true) => (13.5, 8.5, 17.0, 10.5),
        (true, false) => (11.0, 0.0, 13.0, 9.5),
    };
    let weather = d.weather.map(|o| {
        let icon = pen.icon(super::left::picture_icon(plan::weather_picture(o.code, o.is_day)), sizes.2);
        if pen.vertical { v_flex() } else { h_flex() }.items_center().gap(pen.u(if pen.vertical { 0.0 } else { 4.0 })).child(icon).child(pen.text(o.text(), sizes.3, true))
    });
    // (a side edge is too narrow for "12:45 p. m.": the half of the day goes under the hour)
    let (hour, half) = match c.time.split_once(char::is_whitespace).filter(|_| pen.vertical) {
        Some((hour, half)) => (hour.to_string(), Some(half.to_string())),
        None => (c.time.clone(), None),
    };
    let clock = v_flex().items_center().child(pen.text(hour, sizes.0, true)).children(half.map(|h| pen.text(h, 8.5, false))).when(pen.big, |v| v.child(pen.text(c.date.clone(), sizes.1, false)));
    pen.along(if pen.big && !pen.vertical { 10.0 } else { 6.0 }).size_full().children(weather).child(clock)
}

fn load(pen: &Pen, l: &Load) -> Div {
    let parts = [(t!("CPU"), l.cpu, CPU), (t!("RAM"), Some(l.memory), MEMORY), (t!("GPU"), l.gpu, GPU)];
    // (no graphics card that can be asked: no place for it)
    let parts = parts.into_iter().enumerate().filter(|(i, p)| *i < 2 || p.1.is_some()).map(|(_, p)| p);
    let tint = |v: Option<f32>, own: Tint| if v.is_some_and(|v| v >= HIGH) { look::failed_dot() } else { own };
    if !pen.big {
        return pen.along(if pen.vertical { 1.0 } else { 9.0 }).size_full().children(parts.map(|(name, v, own)| {
            let label = pen.text(name, 8.5, false).text_color(tint(v, own).hsla());
            pen.figure(label, v.map_or("–".to_string(), |v| format!("{v:.0} %")))
        }));
    }
    if pen.vertical {
        return pen.along(0.0).size_full().child(pen.along(4.0).flex_shrink_0().children(parts.map(|(name, v, own)| pen.ring(v.map(|v| v / 100.0), tint(v, own), name))));
    }
    pen.along(10.0).size_full().children(tiles(l).into_iter().map(|t| {
        let color = match t.part {
            Some(p) if p >= HIGH => look::failed_dot(),
            Some(p) if p >= WARM => WARN,
            _ => t.tint,
        };
        let filled = t.part.map_or(0.0, |p| (p / 100.0).clamp(0.0, 1.0));
        v_flex()
            .flex_shrink_0()
            .w(pen.u(t.width))
            .child(h_flex().items_center().gap(pen.u(3.5)).child(Icon::new(t.icon).size(pen.u(9.5)).text_color(color.hsla())).child(pen.text(t.name, 8.5, false)))
            .child(
                h_flex()
                    .items_baseline()
                    .gap(pen.u(4.0))
                    .child(pen.text(t.value, 13.5, true).when(t.part.is_some_and(|p| p >= WARM), |d| d.text_color(color.hsla())))
                    .children(t.note.map(|n| pen.text(n, 9.0, false))),
            )
            .child(div().mt(pen.u(2.0)).w_full().h(pen.u(3.0)).rounded_full().bg(pen.pal.pressed_fill().hsla()).child(div().h_full().w(relative(filled)).rounded_full().bg(color.hsla())))
    }))
}

/// From here on a load is drawn as a warning.
const WARM: f32 = 75.0;
const WARN: Tint = Tint::new(0xE9_B1_4A, 1.0);
const DISK: Tint = Tint::new(0x35_C4_CF, 1.0);
const NETWORK: Tint = Tint::new(0xF0_82_B4, 1.0);

/// One figure of the load's card: what it is, the number, a word more about it, and how much of what there is that number is (per cent).
struct Tile {
    icon: L,
    name: &'static str,
    value: String,
    note: Option<String>,
    part: Option<f32>,
    tint: Tint,
    width: f32,
}

fn tiles(l: &Load) -> Vec<Tile> {
    let percent = |v: Option<f32>| v.map_or("–".to_string(), |v| format!("{v:.0} %"));
    let bytes = |v: Option<f32>| v.map_or("–".to_string(), short_bytes);
    let gb = l.memory_used as f32 / (1u64 << 30) as f32;
    let mut all = vec![
        Tile { icon: L::Cpu, name: t!("CPU"), value: percent(l.cpu), note: None, part: l.cpu, tint: CPU, width: 44.0 },
        Tile { icon: L::Layers, name: t!("RAM"), value: percent(Some(l.memory)), note: Some(format!("{gb:.0} GB")), part: Some(l.memory), tint: MEMORY, width: 70.0 },
    ];
    if l.gpu.is_some() {
        all.push(Tile { icon: L::Monitor, name: t!("GPU"), value: percent(l.gpu), note: l.gpu_heat.map(|t| format!("{t}°")), part: l.gpu, tint: GPU, width: 62.0 });
    }
    // (the bars: how long the busiest disk was at work, and the network against the speed of its link)
    all.push(Tile { icon: L::HardDrive, name: t!("DISK"), value: bytes(l.disk), note: None, part: l.disk_busy, tint: DISK, width: 46.0 });
    all.push(Tile { icon: L::Network, name: t!("NET"), value: format!("↓ {}", bytes(l.down)), note: Some(format!("↑ {}", bytes(l.up))), part: l.network(), tint: NETWORK, width: 100.0 });
    all
}

fn claude(pen: &Pen, d: &Widgets) -> Div {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs() as i64);
    let left = d.plan.map(|p| p.left(now));
    let parts = [(t!("5 h"), left.map(|l| l.0)), (t!("7 d"), left.map(|l| l.1))];
    // (little left is what matters here)
    let tint = |v: Option<f32>| if v.is_some_and(|v| v <= 100.0 - HIGH) { look::failed_dot() } else { CLAUDE };
    if !pen.big {
        return pen.along(if pen.vertical { 2.0 } else { 9.0 }).size_full().children(parts.map(|(name, v)| {
            pen.figure(pen.text(name, 8.5, false).text_color(tint(v).hsla()), v.map_or("–".to_string(), |v| format!("{v:.0} %")))
        }));
    }
    let rings = pen.along(4.0).flex_shrink_0().children(parts.map(|(name, v)| pen.ring(v.map(|v| v / 100.0), tint(v), name)));
    let words = v_flex().child(pen.text("Claude", 12.0, true)).child(pen.text(if left.is_some() { t!("% left") } else { t!("no data") }, 10.0, false));
    pen.along(8.0).size_full().child(rings).when(!pen.vertical, |c| c.child(words))
}

fn github(pen: &Pen, d: &Widgets, named: bool) -> Div {
    if !named && !pen.vertical {
        return pen.along(0.0).size_full().child(v_flex().items_center().child(pen.text("GitHub", 12.0, true)).when(pen.big, |c| c.child(pen.text(t!("Add your user name"), 10.0, false))));
    }
    let square = |day: &Day, side: f32| {
        let (rgb, alpha) = GITHUB[usize::from(day.level.min(4))];
        div().flex_shrink_0().size(pen.u(side)).rounded(pen.u(1.2)).bg(Tint::new(rgb, alpha).hsla())
    };
    let today = d.days.last().map_or("–".to_string(), |d| d.count.to_string());
    let week = |side: f32| h_flex().gap(pen.u(2.0)).children(d.days.iter().rev().take(7).rev().map(|d| square(d, side)));
    match (pen.vertical, pen.big) {
        (true, true) => pen.along(3.0).size_full().child(pen.text(today, 14.0, true)).child(pen.text(t!("today"), 8.5, false)).child(week(4.0)),
        (true, false) => pen.along(0.0).size_full().child(pen.text(today, 11.0, true)).child(pen.text(t!("today"), 8.0, false)),
        (false, false) => pen.along(8.0).size_full().child(week(8.0)).child(pen.text(today, 12.0, true)),
        (false, true) => {
            // (the calendar's columns are weeks from Sunday on; the last one ends today, so it is counted from the end of the list)
            let last = (d.days.len() + 6) % 7 + 1;
            let shown = d.days.len().min((WEEKS - 1) * 7 + last);
            let weeks = d.days[d.days.len() - shown..].chunks(7).map(|w| v_flex().gap(pen.u(1.0)).children(w.iter().map(|d| square(d, 5.0))));
            let words = v_flex().items_center().child(pen.text(today, 15.0, true)).child(pen.text(t!("today"), 10.0, false));
            pen.along(8.0).size_full().child(h_flex().items_start().gap(pen.u(1.0)).children(weeks)).child(words)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{ClockLines, Observation, Settings, WidgetKind, WidgetLook, Widgets, length, look_of, set_look, shape_of};

    #[test]
    fn a_line_is_never_longer_than_the_card_and_each_look_is_its_own_setting() {
        let mut s = Settings { dock_github_user: "someone".into(), ..Default::default() };
        let d = Widgets { clock: Some(ClockLines { time: "12:45 p. m.".into(), date: "28/12/2026".into() }), weather: Some(Observation { temp_c: 21.0, code: 0, is_day: true }), ..Default::default() };
        for kind in WidgetKind::ALL {
            assert_eq!(look_of(kind, &s), WidgetLook::Off, "{kind:?} is off until it is asked for");
            for vertical in [false, true] {
                let (line, card) = (length(kind, false, vertical, &d, &s), length(kind, true, vertical, &d, &s));
                assert!(line >= 24 && line <= card && card <= 390, "{kind:?} {vertical}: {line} {card}");
            }
        }
        for (i, kind) in WidgetKind::ALL.into_iter().enumerate() {
            set_look(kind, &mut s, WidgetLook::Card);
            assert_eq!(shape_of(&s).0.iter().filter(|l| **l == WidgetLook::Card).count(), i + 1);
        }
    }
}
