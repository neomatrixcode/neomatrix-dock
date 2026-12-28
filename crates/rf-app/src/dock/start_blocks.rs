//! The Start panel laid out in groups and blocks (`Settings::dock_start_layout`), drawn over the same view as the classic layout: a bar
//! at the left (the account, the folders, Settings, dark mode, restart, power), a large search field with a strip of recent apps and four
//! tools under it, the pinned apps in groups the user names and arranges, the categories of the installed apps and the recent documents.
//! The groups, the categories, the measures and the arrow keys' rules are `rf_win::dock::startblocks`.
//!
//! WHERE THINGS ARE. Everything that can be reached or dropped on notes its box while it is laid out ([`StartView::probe`]); the arrow
//! keys and a drag read the boxes of the last frame, so neither needs a second copy of the layout.
//!
//! THE SEARCH IS LOCAL. It is the classic layout's without its web row, with the answer to a sum in front. Each tool filters a list of
//! its own (`Tool`), and so does choosing the apps of a group.

use rf_win::dock::startblocks::{self as sb, Category, Dir};
use rf_win::dock::startrecent::Source;
use rf_win::settingscat::Launch;

use super::*;
use crate::settings::StartLayout;

const FIELD_H: f32 = 54.0;
const STRIP_H: f32 = 30.0;
const LIST_ROW: f32 = 40.0;
const TILE_ICON: f32 = 34.0;
const RECENT_APPS: usize = 3;
const RECENT_FILES: usize = 3;
const AVATAR: f32 = 28.0;
/// The panel's corners.
const RADIUS: f32 = 16.0;

/// The panel uses this layout.
pub(in crate::dock) fn wanted(cx: &App) -> bool {
    cx.try_global::<Settings>().is_some_and(|s| s.dock_start_layout == StartLayout::Blocks)
}

/// The Dock's own colour as the panel's, when the Dock is painted in one.
pub(in crate::dock) fn on_dock_colour(pal: Palette) -> Palette {
    pal.on_fill(true, false)
}

/// The first group's name until the user gives it one.
fn first() -> &'static str {
    t!("Favorites")
}

fn category_look(c: Option<Category>) -> (L, &'static str) {
    match c {
        None => (L::LayoutGrid, t!("All apps (A–Z)")),
        Some(Category::Dev) => (L::Code, t!("Development")),
        Some(Category::Design) => (L::Palette, t!("Graphics and design")),
        Some(Category::Office) => (L::Briefcase, t!("Office and finance")),
        Some(Category::System) => (L::Wrench, t!("System tools")),
        Some(Category::Media) => (L::Music, t!("Media and audio")),
        Some(Category::Games) => (L::Gamepad2, t!("Games")),
        Some(Category::Internet) => (L::Globe, t!("Internet and network")),
    }
}

// ---------------------------------------------------------------- the tools under the field

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tool {
    Sum,
    Actions,
    Commands,
    System,
}

impl Tool {
    const ALL: [Tool; 4] = [Tool::Sum, Tool::Actions, Tool::Commands, Tool::System];

    fn look(self) -> (L, &'static str) {
        match self {
            Tool::Sum => (L::Calculator, t!("Calculator")),
            Tool::Actions => (L::Zap, t!("Actions")),
            Tool::Commands => (L::Terminal, t!("Commands")),
            Tool::System => (L::Monitor, t!("System")),
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Tool::Sum => t!("Type a sum: 12 * (3 + 4)"),
            Tool::Actions => t!("Search actions…"),
            Tool::Commands => t!("Search tools or type a command…"),
            Tool::System => t!("Search settings…"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Run {
    Power(PowerAction),
    Dark,
    EmptyBin,
    TaskManager,
    DockSettings,
    Copy(String),
    Open(Launch),
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Quick {
    icon: L,
    title: SharedString,
    run: Run,
}

fn quick(icon: L, title: &'static str, run: Run) -> Quick {
    Quick { icon, title: title.into(), run }
}

fn actions() -> Vec<Quick> {
    let power = |a| quick(power_icon(a), power_label(a), Run::Power(a));
    vec![
        power(PowerAction::Lock),
        power(PowerAction::Sleep),
        power(PowerAction::SignOut),
        power(PowerAction::Restart),
        power(PowerAction::Shutdown),
        quick(L::Moon, t!("Koyu tema"), Run::Dark),
        quick(L::Camera, t!("Take a screenshot"), Run::Open(Launch::Shell("ms-screenclip:".into()))),
        quick(L::Trash, t!("Empty the Recycle Bin"), Run::EmptyBin),
        quick(L::Activity, t!("Görev Yöneticisi"), Run::TaskManager),
        quick(L::SlidersHorizontal, t!("The Dock's settings"), Run::DockSettings),
    ]
}

fn commands() -> Vec<Quick> {
    let exe = |icon, title, line: &str| quick(icon, title, Run::Open(Launch::Command(line.into())));
    let console = |icon, title, file: &str| quick(icon, title, Run::Open(Launch::Command(format!(r"%windir%\system32\mmc.exe {file}"))));
    vec![
        exe(L::Terminal, t!("Command Prompt"), "cmd.exe"),
        exe(L::Terminal, "PowerShell", "powershell.exe"),
        exe(L::Hash, t!("Registry Editor"), "regedit.exe"),
        console(L::Layers, t!("Services"), "services.msc"),
        console(L::Cpu, t!("Device Manager"), "devmgmt.msc"),
        console(L::HardDrive, t!("Disk Management"), "diskmgmt.msc"),
        console(L::Wrench, t!("Computer Management"), "compmgmt.msc"),
        console(L::CalendarClock, t!("Task Scheduler"), "taskschd.msc"),
        console(L::Info, t!("Event Viewer"), "eventvwr.msc"),
        exe(L::SlidersHorizontal, t!("System Configuration"), "msconfig.exe"),
        exe(L::Activity, t!("Resource Monitor"), "resmon.exe"),
        exe(L::Info, t!("System Information"), "msinfo32.exe"),
        exe(L::HardDrive, t!("Disk Cleanup"), "cleanmgr.exe"),
        exe(L::Package, t!("Programs and Features"), "control.exe appwiz.cpl"),
        exe(L::Wifi, t!("Network Connections"), "control.exe ncpa.cpl"),
        exe(L::Volume2, t!("Sound devices"), "control.exe mmsys.cpl"),
        exe(L::Code, t!("Environment Variables"), "rundll32.exe sysdm.cpl,EditEnvironmentVariables"),
        quick(L::FolderOpen, t!("Startup folder"), Run::Open(Launch::Shell("shell:startup".into()))),
    ]
}

fn system() -> Vec<Quick> {
    let page = |icon, title, uri: &str| quick(icon, title, Run::Open(Launch::Shell(format!("ms-settings:{uri}"))));
    vec![
        page(L::Monitor, t!("Display"), "display"),
        page(L::Volume2, t!("Sound"), "sound"),
        page(L::Wifi, t!("Network and Internet"), "network-status"),
        page(L::Bluetooth, t!("Bluetooth and devices"), "bluetooth"),
        page(L::Package, t!("Installed apps"), "appsfeatures"),
        page(L::Play, t!("Startup apps"), "startupapps"),
        page(L::Star, t!("Default apps"), "defaultapps"),
        page(L::Palette, t!("Personalization"), "personalization"),
        page(L::Bell, t!("Notifications"), "notifications"),
        page(L::Power, t!("Power and sleep"), "powersleep"),
        page(L::HardDrive, t!("Storage"), "storagesense"),
        page(L::RefreshCw, t!("Windows Update"), "windowsupdate"),
        page(L::Printer, t!("Printers"), "printers"),
        page(L::Mouse, t!("Mouse"), "mousetouchpad"),
        page(L::CalendarDays, t!("Date and time"), "dateandtime"),
        page(L::Globe, t!("Language and region"), "regionlanguage"),
        page(L::Users, t!("Accounts"), "yourinfo"),
        page(L::Info, t!("About this PC"), "about"),
    ]
}

/// What a tool lists for what is typed.
fn tool_items(tool: Tool, query: &str) -> Vec<Quick> {
    let q = query.trim();
    let all = match tool {
        Tool::Sum => {
            let answer = crate::calc::answer(q);
            return answer.map(|a| Quick { icon: L::Copy, title: format!("{q} = {a}").into(), run: Run::Copy(a) }).into_iter().collect();
        }
        Tool::Actions => actions(),
        Tool::Commands => commands(),
        Tool::System => system(),
    };
    let folded = quick_search::fold(q);
    let mut out: Vec<Quick> = all.into_iter().filter(|i| folded.is_empty() || quick_search::fold(&i.title).contains(&folded)).collect();
    if tool == Tool::Commands && !q.is_empty() {
        // (a console that stays open, so that what the command says can be read)
        out.push(Quick { icon: L::Terminal, title: format!("{} {q}", t!("Run in a console:")).into(), run: Run::Open(Launch::Command(format!("cmd.exe /k {q}"))) });
    }
    out
}

// ---------------------------------------------------------------- the state

/// What the middle shows while nothing is searched.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
enum View {
    #[default]
    Groups,
    Apps(Option<Category>),
    /// Choosing the apps of a group.
    Choose(usize),
}

/// A thing with a box: something a click or Enter does, or a drop lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Spot2 {
    RecentApp(usize),
    Tool(Tool),
    Tile(usize),
    Plus(usize),
    NewGroup,
    /// A group's whole card (for a drop only).
    Card(usize),
    Cat(Option<Category>),
    File(usize),
    /// An entry of the list of apps, by its place in it.
    App(usize),
    Quick(usize),
}

/// What a drop would do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Goal {
    Put { group: usize, before: Option<usize> },
    Into(usize),
    NewGroup,
    Cat(Category),
    Swap(usize),
}

#[derive(Clone, Debug)]
enum Line {
    Header(String),
    /// Places in `flat`.
    Apps(std::ops::Range<usize>),
}

struct Rename {
    group: usize,
    input: Entity<InputState>,
    _sub: Subscription,
}

#[derive(Default)]
pub(super) struct Blocks {
    /// The layout this opening uses.
    pub on: bool,
    view: View,
    tool: Option<Tool>,
    spot: Option<Spot2>,
    boxes: Rc<RefCell<Vec<(Spot2, Bounds<Pixels>)>>>,
    by_group: Vec<Vec<usize>>,
    /// Each app's category, for the list of apps it was worked out for.
    cats: Vec<Option<Category>>,
    cats_for: Option<Arc<Vec<AppEntry>>>,
    lines: Vec<Line>,
    flat: Vec<usize>,
    /// Row and column of each entry of `flat`.
    at: Vec<(usize, usize)>,
    cols: usize,
    scroll: UniformListScrollHandle,
    groups_scroll: ScrollHandle,
    rename: Option<Rename>,
    recent: Vec<AppEntry>,
    _recent: Option<Task<()>>,
}

impl StartView {
    pub(super) fn blocks_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.blocks.on = wanted(cx);
        self.blocks.rename = None;
        self.blocks.spot = None;
        self.blocks.tool = None;
        self.blocks.view = View::Groups;
        self.blocks_words(window, cx);
        if !self.blocks.on {
            return;
        }
        self.overview = false;
        self.blocks_rebuild();
        let work = cx.background_spawn(async move {
            let app = |i: Item| if let Target::App { id, name } = i.target { Some(AppEntry { id, name }) } else { None };
            quick_search::recent().into_iter().filter_map(app).take(RECENT_APPS).collect::<Vec<_>>()
        });
        self.blocks._recent = Some(cx.spawn(async move |this, cx| {
            let recent = work.await;
            let _ = this.update(cx, |me, cx| {
                me.blocks.recent = recent;
                cx.notify();
            });
        }));
    }

    /// The empty field's text for what is typed there now.
    fn blocks_words(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = match (self.blocks.on, self.blocks.tool, self.blocks.view) {
            (false, ..) => {
                self.placeholder_short = false;
                placeholder_for(FieldAt::Top)
            }
            (_, Some(tool), _) => tool.placeholder(),
            (_, _, View::Choose(_)) => t!("Search apps…"),
            _ => t!("Search apps, files, settings or type a sum…"),
        };
        self.input.update(cx, |s, cx| s.set_placeholder(text, window, cx));
    }

    /// What is typed filters a list of this layout and is not searched for.
    pub(super) fn blocks_filtering(&self) -> bool {
        self.blocks.on && (self.blocks.tool.is_some() || matches!(self.blocks.view, View::Choose(_)))
    }

    /// Called when the query changed while [`Self::blocks_filtering`].
    pub(super) fn blocks_filter(&mut self) {
        self.blocks.spot = None;
        self.blocks_lines();
    }

    /// The pins, their groups or the apps changed.
    pub(super) fn blocks_rebuild(&mut self) {
        if !self.blocks.on {
            return;
        }
        self.blocks.by_group = self.pins.tiles_by_group(&self.pin_places);
        if !self.blocks.cats_for.as_ref().is_some_and(|a| Arc::ptr_eq(a, &self.apps)) {
            self.blocks.cats = self.apps.iter().map(|a| sb::category_of(&self.pins, a)).collect();
            self.blocks.cats_for = Some(self.apps.clone());
        }
        if let View::Choose(g) = self.blocks.view
            && g >= self.blocks.by_group.len()
        {
            self.blocks.view = View::Groups;
        }
        self.blocks_lines();
    }

    /// The lines of the list of apps for the view it is on.
    fn blocks_lines(&mut self) {
        let b = &mut self.blocks;
        b.lines.clear();
        b.flat.clear();
        b.at.clear();
        let cols = b.cols.max(1);
        let filter = if matches!(b.view, View::Choose(_)) { quick_search::fold(self.query.trim()) } else { String::new() };
        let mut open: Option<std::ops::Range<usize>> = None;
        for row in &self.rows {
            match row {
                Row::Header(h) => {
                    b.lines.extend(open.take().map(Line::Apps));
                    if b.view == View::Apps(None) {
                        b.lines.push(Line::Header(h.clone()));
                    }
                }
                Row::App(i) => {
                    let keep = match b.view {
                        View::Groups => false,
                        View::Apps(None) => true,
                        View::Apps(c) => b.cats.get(*i).copied().flatten() == c,
                        View::Choose(_) => filter.is_empty() || self.apps.get(*i).is_some_and(|a| quick_search::app_score(&a.id, &a.name, &filter).is_some()),
                    };
                    if !keep {
                        continue;
                    }
                    let n = b.flat.len();
                    let mut run = open.take().unwrap_or(n..n);
                    // (only the whole list has headers; in the others a letter does not end a line)
                    if run.is_empty() && b.view != View::Apps(None) && let Some(Line::Apps(r)) = b.lines.last() && r.len() < cols {
                        run = r.clone();
                        b.lines.pop();
                    }
                    b.at.push((b.lines.len(), run.len()));
                    b.flat.push(*i);
                    run.end += 1;
                    if run.len() == cols { b.lines.push(Line::Apps(run)) } else { open = Some(run) }
                }
            }
        }
        b.lines.extend(open.map(Line::Apps));
    }

    fn show_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        if !self.live() {
            return;
        }
        self.reset_query(window, cx);
        self.blocks.view = view;
        self.blocks.tool = None;
        self.blocks.spot = None;
        self.app_menu = None;
        self.folder = None;
        self.blocks.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.blocks_lines();
        self.blocks_words(window, cx);
        self.focus_field(window, cx);
        cx.notify();
    }

    fn pick_tool(&mut self, tool: Tool, window: &mut Window, cx: &mut Context<Self>) {
        let again = self.blocks.tool == Some(tool);
        self.show_view(View::Groups, window, cx);
        self.blocks.tool = (!again).then_some(tool);
        self.blocks_words(window, cx);
    }

    fn save_blocks(&mut self, cx: &mut Context<Self>) {
        self.rebuild_pin_cells();
        save_pins(self.pins.clone());
        cx.notify();
    }

    // ------------------------------------------------------------------ doing things

    /// A click or Enter on something of this layout.
    fn blocks_do(&mut self, on: Spot2, how: How, window: &mut Window, cx: &mut Context<Self>) {
        if !self.live() {
            return;
        }
        match on {
            Spot2::RecentApp(i) => {
                if let Some(app) = self.blocks.recent.get(i).cloned() {
                    self.activate_app(app, how, cx);
                }
            }
            Spot2::Tool(t) => self.pick_tool(t, window, cx),
            Spot2::Tile(i) if self.folder_at(i).is_some() => self.open_folder(i, cx),
            Spot2::Tile(i) => {
                if let Some(app) = self.tile_app(i) {
                    self.activate_app(app, how, cx);
                }
            }
            Spot2::Plus(g) => self.show_view(View::Choose(g), window, cx),
            Spot2::NewGroup => {
                if self.pins_loaded {
                    let g = self.pins.add_group(first(), t!("New group"));
                    self.save_blocks(cx);
                    self.rename_group(g, window, cx);
                }
            }
            Spot2::Card(_) => {}
            Spot2::Cat(c) => self.show_view(if self.blocks.view == View::Apps(c) { View::Groups } else { View::Apps(c) }, window, cx),
            Spot2::File(j) => self.activate_rec(j, how, cx),
            Spot2::App(n) => {
                let Some(app) = self.list_app(n) else { return };
                match self.blocks.view {
                    View::Choose(g) if self.pins_loaded => {
                        if self.pins.is_in_group(&app.id, g) {
                            self.pins.unpin(&app.id);
                            rf_win::dock::startdrag::tidy_folders(&mut self.pins.pins);
                        } else {
                            self.pins.pin_in(first(), &app, g);
                        }
                        self.save_blocks(cx);
                    }
                    View::Choose(_) => {}
                    _ => self.activate_app(app, how, cx),
                }
            }
            Spot2::Quick(i) => {
                if let Some(q) = self.blocks.tool.and_then(|t| tool_items(t, &self.query).into_iter().nth(i)) {
                    self.run_quick(q.run, cx);
                }
            }
        }
    }

    fn tile_app(&self, i: usize) -> Option<AppEntry> {
        self.pin_cells.get(i).and_then(|&a| self.apps.get(a)).cloned()
    }

    fn list_app(&self, n: usize) -> Option<AppEntry> {
        self.blocks.flat.get(n).and_then(|&a| self.apps.get(a)).cloned()
    }

    fn run_quick(&mut self, run: Run, cx: &mut Context<Self>) {
        match run {
            Run::Power(a) => return self.choose_power(a, cx),
            Run::Dark => return self.turn_dark(cx),
            Run::Copy(text) => cx.write_to_clipboard(ClipboardItem::new_string(text)),
            Run::EmptyBin => crate::dock::actions::empty_bin(),
            Run::TaskManager => {
                Self::let_it_come_forward();
                crate::dock::actions::open_task_manager();
            }
            Run::DockSettings => self.open_ours("--settings=dock"),
            Run::Open(launch) => {
                return self.run_then_close(crate::shellless::start_failure_text, move || rf_win::sta::call(Duration::from_secs(20), move || rf_win::settingscat::open(&launch)).unwrap_or(Ok(())), cx);
            }
        }
        self.finish(cx);
    }

    fn turn_dark(&mut self, cx: &mut Context<Self>) {
        if self.live() {
            rf_win::sysstatus::toggles::set_dark(!cx.global::<Env>().dark);
        }
    }

    fn open_ours(&self, arg: &str) {
        Self::let_it_come_forward();
        crate::dock::actions::run_rustyfiles(vec![arg.to_string()]);
    }

    fn open_place(&mut self, what: &'static str, cx: &mut Context<Self>) {
        if self.live() {
            self.open_ours(what);
            self.finish(cx);
        }
    }

    // ------------------------------------------------------------------ a group's name

    fn rename_group(&mut self, group: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.live() || !self.pins_loaded {
            return;
        }
        let Some(name) = self.pins.group_names(first()).get(group).cloned() else { return };
        let input = cx.new(|cx| InputState::new(window, cx).default_value(name));
        let _sub = cx.subscribe_in(&input, window, |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
            InputEvent::PressEnter { .. } => {
                this.name_group(cx);
                this.focus_field(window, cx);
            }
            InputEvent::Blur if !crate::fluent_menu::is_open(cx) => this.name_group(cx),
            _ => {}
        });
        input.update(cx, |s, cx| s.focus(window, cx));
        self.blocks.rename = Some(Rename { group, input, _sub });
        cx.notify();
    }

    fn name_group(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.blocks.rename.take() else { return };
        let typed = r.input.read(cx).value().to_string();
        if self.pins.rename_group(first(), r.group, &typed) {
            self.save_blocks(cx);
        }
        cx.notify();
    }

    fn drop_group(&mut self, group: usize, cx: &mut Context<Self>) {
        self.blocks.rename = None;
        if self.live() && self.pins_loaded && self.pins.remove_group(first(), group) {
            self.blocks.spot = None;
            self.save_blocks(cx);
        }
    }

    // ------------------------------------------------------------------ dropping

    /// What letting go here would do. `None` in the classic layout and where nothing happens.
    fn blocks_goal(&self, held: &drag::Picked, pos: Point<Pixels>) -> Option<Goal> {
        if !self.blocks.on {
            return None;
        }
        let boxes = self.blocks.boxes.borrow();
        let hit = |want: &dyn Fn(Spot2) -> bool| boxes.iter().find(|(s, b)| want(*s) && b.contains(&pos)).copied();
        let app = matches!(held, drag::Picked::Pin { .. } | drag::Picked::Listed { .. });
        if app && let Some((Spot2::Cat(Some(c)), _)) = hit(&|s| matches!(s, Spot2::Cat(Some(_)))) {
            return Some(Goal::Cat(c));
        }
        // (a list is over the groups: their boxes are not there)
        let card = hit(&|s| matches!(s, Spot2::Card(_)));
        if let drag::Picked::Group { group, .. } = held {
            return match card {
                Some((Spot2::Card(g), _)) if g != *group => Some(Goal::Swap(g)),
                _ => None,
            };
        }
        let from = match held {
            drag::Picked::Pin { slot, .. } | drag::Picked::Folder { slot, .. } => *slot,
            _ => return None,
        };
        if hit(&|s| s == Spot2::NewGroup).is_some() {
            return Some(Goal::NewGroup);
        }
        let Some((Spot2::Card(group), _)) = card else { return None };
        let Some((Spot2::Tile(i), b)) = hit(&|s| matches!(s, Spot2::Tile(_))) else { return Some(Goal::Put { group, before: None }) };
        if i == from {
            return None;
        }
        let x = (pos.x - b.origin.x) / b.size.width;
        if app && (0.28..0.72).contains(&x) {
            return Some(Goal::Into(i));
        }
        let tiles = self.blocks.by_group.get(group)?;
        let at = tiles.iter().position(|t| *t == i)? + usize::from(x >= 0.5);
        let before = tiles.get(at).copied();
        // (beside itself: it stays where it is)
        let stays = before == Some(from) || (at > 0 && tiles.get(at - 1) == Some(&from));
        (!stays).then_some(Goal::Put { group, before })
    }

    /// A drop inside the panel. True when this layout took it.
    pub(super) fn blocks_drop(&mut self, held: &drag::Picked, pos: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let Some(goal) = self.blocks_goal(held, pos).filter(|_| self.pins_loaded) else { return false };
        let slot = match held {
            drag::Picked::Pin { slot, .. } | drag::Picked::Folder { slot, .. } => Some(*slot),
            _ => None,
        };
        let places = self.pin_places.clone();
        let done = match (goal, slot, held) {
            (Goal::Put { group, before }, Some(from), _) => self.pins.move_tile(first(), &places, from, group, before),
            (Goal::Into(onto), Some(from), _) => {
                let name = rf_win::dock::startdrag::fresh_folder_name(&self.pins.pins, t!("Klasör"));
                self.pins.join_tiles(first(), &places, from, onto, &name)
            }
            (Goal::NewGroup, Some(from), _) => {
                let group = self.pins.add_group(first(), t!("New group"));
                self.pins.move_tile(first(), &places, from, group, None)
            }
            (Goal::Cat(c), _, drag::Picked::Pin { app, .. } | drag::Picked::Listed { app }) => {
                self.pins.cats.insert(app.id.to_lowercase(), c.key().to_string());
                self.blocks.cats_for = None;
                true
            }
            (Goal::Swap(to), _, drag::Picked::Group { group, .. }) => self.pins.move_group(first(), *group, to),
            _ => false,
        };
        self.blocks.spot = None;
        if done {
            self.save_blocks(cx);
        }
        true
    }

    /// Where a tile was last drawn (a drag keeps the grip on it).
    pub(super) fn blocks_origin(&self, tile: usize) -> Option<Point<Pixels>> {
        self.blocks.boxes.borrow().iter().find(|(s, _)| *s == Spot2::Tile(tile)).map(|(_, b)| b.origin)
    }

    // ------------------------------------------------------------------ the keyboard

    /// A key for this layout: `None` is not its key, `Some(true)` is done with, `Some(false)` goes on to a text field.
    pub(super) fn blocks_key(&mut self, ev: &KeyDownEvent, footer: bool, window: &mut Window, cx: &mut Context<Self>) -> Option<bool> {
        if !self.blocks.on {
            return None;
        }
        let key = ev.keystroke.key.as_str();
        if self.blocks.rename.as_ref().is_some_and(|r| r.input.read(cx).focus_handle(cx).is_focused(window)) {
            if key != "escape" {
                return Some(false);
            }
            self.blocks.rename = None;
            self.focus_field(window, cx);
            cx.notify();
            return Some(true);
        }
        let empty = self.query.is_empty();
        let inside = self.blocks.view != View::Groups || self.blocks.tool.is_some();
        if inside && empty && (key == "escape" || (key == "backspace" && !ev.is_held)) {
            self.show_view(View::Groups, window, cx);
            return Some(true);
        }
        if !self.query.trim().is_empty() && !self.blocks_filtering() {
            return None;
        }
        let dir = match key {
            "up" => Dir::Up,
            "down" => Dir::Down,
            "left" if self.blocks.spot.is_some() => Dir::Left,
            "right" if self.blocks.spot.is_some() => Dir::Right,
            "enter" if !footer => {
                let how = if ev.keystroke.modifiers.control { How::ShowInFolder } else { How::Open };
                let first = match self.blocks.tool {
                    Some(_) => Some(Spot2::Quick(0)),
                    None => matches!(self.blocks.view, View::Choose(_)).then_some(Spot2::App(0)).filter(|_| !empty),
                };
                if let Some(on) = self.blocks.spot.or(first) {
                    self.blocks_do(on, how, window, cx);
                }
                return Some(true);
            }
            "menu" | "f10" if key == "menu" || ev.keystroke.modifiers.shift => {
                let app = match self.blocks.spot {
                    Some(Spot2::Tile(i)) if self.folder_at(i).is_none() => self.tile_app(i),
                    Some(Spot2::App(n)) => self.list_app(n),
                    Some(Spot2::RecentApp(i)) => self.blocks.recent.get(i).cloned(),
                    _ => None,
                };
                let at = self.blocks.boxes.borrow().iter().find(|(s, _)| Some(*s) == self.blocks.spot).map(|(_, b)| b.center());
                if let (Some(app), Some(at)) = (app, at) {
                    self.open_menu(app, at, cx);
                }
                return Some(true);
            }
            _ => return None,
        };
        self.blocks_step(dir);
        cx.notify();
        Some(true)
    }

    fn blocks_step(&mut self, dir: Dir) {
        if let Some(Spot2::App(n)) = self.blocks.spot
            && let Some(to) = sb::list_step(&self.blocks.at, n, dir)
        {
            self.blocks.spot = Some(Spot2::App(to));
            self.blocks.scroll.scroll_to_item(self.blocks.at[to].0, ScrollStrategy::Nearest);
            return;
        }
        let to = {
            let boxes = self.blocks.boxes.borrow();
            let plain = |b: &Bounds<Pixels>| [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from);
            let stops: Vec<_> = boxes.iter().filter(|(s, _)| !matches!(s, Spot2::Card(_)) && Some(*s) != self.blocks.spot).collect();
            // (from the field: its left end)
            let from = boxes.iter().find(|(s, _)| Some(*s) == self.blocks.spot).map_or([sb::SIDE_W, sb::PAD, 80.0, FIELD_H], |(_, b)| plain(b));
            let rects: Vec<_> = stops.iter().map(|(_, b)| plain(b)).collect();
            sb::nearest(from, &rects, dir).map(|i| stops[i].0)
        };
        match to {
            Some(s) => {
                self.blocks.spot = Some(s);
                if let Spot2::App(n) = s {
                    self.blocks.scroll.scroll_to_item(self.blocks.at[n].0, ScrollStrategy::Nearest);
                }
            }
            // over the first row is the field
            None if dir == Dir::Up => self.blocks.spot = None,
            None => {}
        }
    }

    // ------------------------------------------------------------------ drawing

    /// Notes where `on` stands, for the keyboard and for a drop.
    fn probe(&self, on: Spot2) -> AnyElement {
        let boxes = self.blocks.boxes.clone();
        canvas(move |b, _, _| boxes.borrow_mut().push((on, b)), |_, _, _, _| {}).absolute().inset_0().into_any_element()
    }

    pub(super) fn render_blocks(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let pal = on_dock_colour(crate::dock::panel::palette(cx));
        let theme = theme_of(pal);
        let fill = self.panel_fill(pal);
        let frame = match self.anim {
            Some((t, opening)) => geo::frame(t.elapsed().as_millis() as u32, opening, crate::settings::animations()),
            None => geo::Frame { opacity: 1.0, drop_px: 0.0, done: true },
        };
        if !frame.done {
            window.request_animation_frame();
        }
        self.page_button_drawn = false;
        // (judged by the last frame's boxes; this frame's are noted anew)
        let goal = self.drag.held().and_then(|(p, at)| self.blocks_goal(p, at));
        self.blocks.boxes.borrow_mut().clear();
        let area = sb::area(f32::from(window.viewport_size().width));
        let cols = if area.w >= 560.0 { 3 } else { 2 };
        if cols != self.blocks.cols {
            self.blocks.cols = cols;
            self.blocks_lines();
        }
        let line = pal.separator().hsla();
        let searching = !self.query.trim().is_empty() && !self.blocks_filtering();
        let secondary = pal.text_secondary().hsla();

        let body = if searching {
            // (the results have the classic panel's side padding of their own)
            div().flex_1().min_h_0().child(self.render_results(pal, theme, cx)).into_any_element()
        } else {
            let middle = if !self.apps_ready {
                let text = if self.apps_failed && !self.loading { t!("Uygulama listesi okunamadı. Yeniden denemek için paneli kapatıp açın.") } else { t!("Uygulamalar yükleniyor…") };
                div().text_color(secondary).child(text).into_any_element()
            } else if let Some(tool) = self.blocks.tool {
                self.render_tool(tool, pal, theme, cx)
            } else if self.blocks.view == View::Groups {
                self.render_groups(area, goal, pal, theme, cx)
            } else {
                self.render_list(pal, theme, cx)
            };
            h_flex()
                .flex_1()
                .min_h_0()
                .items_start()
                .child(div().h_full().w(px(area.w)).ml(px(sb::PAD)).flex_shrink_0().child(middle))
                .child(self.render_right(goal, pal, theme, cx))
                .into_any_element()
        };
        let notice = self.notice.clone();
        let main = v_flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(self.render_field(pal, theme, cx))
            .child(self.render_strip(pal, theme, cx))
            .child(body)
            .when_some(notice, |d, n| d.child(div().h(px(page::NOTICE_H)).flex_shrink_0().px(px(sb::PAD)).flex().items_center().text_xs().text_color(secondary).truncate().child(n)));
        let content = h_flex().size_full().items_start().opacity(frame.opacity).mt(px(frame.drop_px)).child(self.render_side(pal, theme, cx)).child(main);
        self.ensure_folder_field(window, cx);
        let overlays = self.render_overlays(pal, window, cx);
        let ghost = self.render_ghost(pal, cx);
        let listeners = self.drag_listeners(cx);
        div()
            .id("start-panel")
            .relative()
            .size_full()
            .rounded(px(RADIUS))
            .bg(fill)
            .border_1()
            .border_color(line)
            .text_color(pal.text().hsla())
            .text_size(px(13.))
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| this.on_key(ev, window, cx)))
            .on_mouse_down(MouseButton::Left, cx.listener(|this, _, window, cx| this.focus_field(window, cx)))
            .child(content)
            .child(div().absolute().inset_0().children(overlays))
            .child(listeners)
            .children(ghost)
            .into_any_element()
    }

    /// The bar at the left.
    fn render_side(&mut self, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let secondary = pal.text_secondary().hsla();
        let (hover, pressed) = (pal.hover_fill().hsla(), pal.pressed_fill().hsla());
        let plain = |id: &'static str, icon: L, tip: &'static str, on: bool| {
            div()
                .id(id)
                .size(px(40.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(10.))
                .cursor_pointer()
                .when(on, |d| d.bg(pressed))
                .when(!on, |d| d.hover(move |s| s.bg(hover)))
                .active(move |s| s.bg(pressed))
                .tooltip(move |_, cx| rf_ui::tooltip::label(tip, cx))
                .child(Icon::new(icon).size(px(18.)).text_color(pal.text().hsla()))
        };
        let picture = match &self.avatar {
            Some(img) => gpui::img(img.clone()).size(px(AVATAR)).rounded_full().into_any_element(),
            None => div()
                .size(px(AVATAR))
                .rounded_full()
                .bg(pal.field_fill().hsla())
                .flex()
                .items_center()
                .justify_center()
                .child(self.user.chars().next().map(|c| c.to_uppercase().to_string()).unwrap_or_default())
                .into_any_element(),
        };
        let name = self.user.split_whitespace().next().unwrap_or_default().to_string();
        let home = self.blocks.view == View::Groups && self.blocks.tool.is_none() && self.query.is_empty();
        let dark = cx.global::<Env>().dark;
        let (settings_focus, power_focus) = (self.settings_focus.clone(), self.power_focus.clone());
        let power_on = self.power == PowerMenu::Open;
        v_flex()
            .w(px(sb::SIDE_W))
            .h_full()
            .flex_shrink_0()
            .items_center()
            .py(px(14.))
            .gap(px(4.))
            .rounded_l(px(RADIUS))
            .bg(pal.field_fill().hsla().opacity(0.5))
            .border_r_1()
            .border_color(pal.separator().hsla())
            .child(picture)
            .child(div().w_full().px(px(4.)).mb(px(8.)).text_size(px(10.5)).text_center().text_color(secondary).truncate().child(name))
            .child(plain("blocks-home", L::House, t!("Start"), home).on_click(cx.listener(|this, _, window, cx| this.show_view(View::Groups, window, cx))))
            .child(plain("blocks-documents", L::FileText, t!("Belgeler"), false).on_click(cx.listener(|this, _, _, cx| this.open_place("shell:Personal", cx))))
            .child(plain("blocks-downloads", L::Download, t!("İndirilenler"), false).on_click(cx.listener(|this, _, _, cx| this.open_place("shell:Downloads", cx))))
            .child(self.row_button("blocks-settings", L::Settings, false, &settings_focus, t!("Ayarlar"), 40.0, 18.0, 10.0, pal, theme).on_click(cx.listener(|this, _, _, cx| this.open_settings(cx))))
            .child(div().flex_1())
            .child(plain("blocks-dark", if dark { L::Sun } else { L::Moon }, if dark { t!("Light mode") } else { t!("Koyu tema") }, false).on_click(cx.listener(|this, _, _, cx| this.turn_dark(cx))))
            .child(plain("blocks-restart", L::RotateCw, power_label(PowerAction::Restart), false).on_click(cx.listener(|this, _, _, cx| this.choose_power(PowerAction::Restart, cx))))
            .child(self.row_button("blocks-power", L::Power, power_on, &power_focus, t!("Güç"), 40.0, 18.0, 10.0, pal, theme).on_click(cx.listener(|this, _, _, cx| this.toggle_power(cx))))
            .into_any_element()
    }

    fn render_field(&self, pal: Palette, theme: ThemePalette, cx: &App) -> AnyElement {
        div()
            .flex_shrink_0()
            .px(px(sb::PAD))
            .pt(px(sb::PAD))
            .child(
                h_flex()
                    .h(px(FIELD_H))
                    .px(px(14.))
                    .gap(px(12.))
                    .items_center()
                    .rounded(px(12.))
                    .bg(pal.field_fill().hsla())
                    .border_2()
                    .border_color(theme.accent)
                    .child(Icon::new(L::Search).size(px(20.)).text_color(pal.text_secondary().hsla()))
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_size(px(15.)).child(crate::text_menu::input(&self.input).appearance(false).font_family(rf_ui::theme::system_font(cx))))
                            .child(div().px(px(10.)).text_size(px(10.5)).text_color(pal.text_secondary().hsla()).truncate().child(t!("Searched on this PC only · nothing goes to the web"))),
                    ),
            )
            .into_any_element()
    }

    /// Under the field: the apps opened last and the tools.
    fn render_strip(&mut self, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let (hover, pressed, field) = (pal.hover_fill().hsla(), pal.pressed_fill().hsla(), pal.field_fill().hsla());
        let spot = self.blocks.spot;
        let chip = |id: (&'static str, usize), on: Spot2, lit: bool| {
            h_flex()
                .id(id)
                .relative()
                .h(px(STRIP_H))
                .px(px(9.))
                .gap(px(6.))
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(if lit || spot == Some(on) { theme.accent } else { transparent_black() })
                .bg(if lit { pressed } else { field })
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .text_size(px(12.))
        };
        let mut row = h_flex().h(px(STRIP_H)).flex_shrink_0().mx(px(sb::PAD)).mt(px(10.)).mb(px(14.)).gap(px(6.)).items_center();
        let recent = self.blocks.recent.clone();
        if !recent.is_empty() {
            row = row.child(div().flex_shrink_0().mr(px(2.)).text_size(px(12.)).text_color(pal.text_secondary().hsla()).child(t!("Recent:")));
        }
        for (i, app) in recent.into_iter().enumerate() {
            let on = Spot2::RecentApp(i);
            let icon = self.app_picture(&app, 16.0, pal, cx);
            row = row.child(
                chip(("blocks-recent", i), on, false)
                    .min_w_0()
                    .max_w(px(150.))
                    .child(self.probe(on))
                    .child(icon)
                    .child(div().min_w_0().truncate().child(app.name.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.blocks_do(on, How::Open, window, cx)))
                    .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.open_menu(app.clone(), ev.position, cx))),
            );
        }
        row = row.child(div().flex_1());
        for (i, tool) in Tool::ALL.into_iter().enumerate() {
            let (icon, label) = tool.look();
            let on = Spot2::Tool(tool);
            row = row.child(
                chip(("blocks-tool", i), on, self.blocks.tool == Some(tool))
                    .flex_shrink_0()
                    .child(self.probe(on))
                    .child(Icon::new(icon).size(px(14.)).text_color(pal.text().hsla()))
                    .child(label)
                    .on_click(cx.listener(move |this, _, window, cx| this.blocks_do(on, How::Open, window, cx))),
            );
        }
        row.into_any_element()
    }

    /// The groups' cards.
    fn render_groups(&mut self, area: sb::Area, goal: Option<Goal>, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let names = self.pins.group_names(first());
        let groups = self.blocks.by_group.clone();
        // (the place for a new group is a card as well)
        let mut spans: Vec<usize> = groups.iter().map(|g| area.span(g.len())).collect();
        spans.push(1);
        let mut cards = v_flex().id("blocks-groups").flex_1().min_h_0().gap(px(sb::GAP)).pb(px(sb::PAD)).overflow_y_scroll().track_scroll(&self.blocks.groups_scroll);
        for row in area.rows(&spans) {
            let mut line = h_flex().flex_shrink_0().gap(px(sb::GAP)).items_stretch();
            for g in row {
                line = line.child(match names.get(g) {
                    Some(name) => self.group_card(g, name, &groups[g], names.len() > 1, area, spans[g], goal, pal, theme, cx),
                    None => self.new_group_card(area.card_w(1), goal, pal, theme, cx),
                });
            }
            cards = cards.child(line);
        }
        v_flex().size_full().when(self.folder.is_some(), |d| d.opacity(0.25)).child(small_heading(t!("Pinned groups and blocks"), pal)).child(cards).into_any_element()
    }

    #[allow(clippy::too_many_arguments)]
    fn group_card(&mut self, g: usize, name: &str, tiles: &[usize], can_go: bool, area: sb::Area, span: usize, goal: Option<Goal>, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let (hover, secondary) = (pal.hover_fill().hsla(), pal.text_secondary().hsla());
        let naming = self.blocks.rename.as_ref().filter(|r| r.group == g).map(|r| r.input.clone());
        let lit = goal == Some(Goal::Swap(g)) || goal == Some(Goal::Put { group: g, before: None });
        let title = match naming {
            Some(input) => div()
                .flex_1()
                .min_w_0()
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(crate::text_menu::input(&input).appearance(false).font_family(rf_ui::theme::system_font(cx)))
                .into_any_element(),
            None => div()
                .id(("blocks-title", g))
                .flex_1()
                .min_w_0()
                .truncate()
                .cursor_text()
                .tooltip(|_, cx| rf_ui::tooltip::label(t!("Rename the group"), cx))
                .child(name.to_string())
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.click_allowed() {
                        this.rename_group(g, window, cx)
                    }
                }))
                .into_any_element(),
        };
        let held = drag::Picked::Group { group: g, name: name.to_string() };
        let head = h_flex()
            .h(px(sb::CARD_HEAD))
            .flex_shrink_0()
            .pl(px(6.))
            .gap(px(2.))
            .items_center()
            .text_size(px(12.5))
            .font_weight(FontWeight::SEMIBOLD)
            .child(title)
            .when(can_go, |d| {
                d.child(
                    small_button(("blocks-drop", g), L::Trash, hover, secondary)
                        .opacity(0.0)
                        .group_hover("blocks-card", |s| s.opacity(1.0))
                        .tooltip(|_, cx| rf_ui::tooltip::label(t!("Remove the group (its apps stay pinned)"), cx))
                        .on_click(cx.listener(move |this, _, _, cx| this.drop_group(g, cx))),
                )
                .child(
                    small_button(("blocks-grip", g), L::GripVertical, hover, secondary)
                        .cursor_grab()
                        .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.drag_press(held.clone(), ev.position, None, cx))),
                )
            });
        let w = area.tile_w(span);
        let mut cells: Vec<AnyElement> = tiles.iter().filter_map(|&i| self.block_tile(i, w, goal, pal, theme, cx)).collect();
        let plus = Spot2::Plus(g);
        cells.push(
            div()
                .id(("blocks-plus", g))
                .relative()
                .w(px(w))
                .h(px(sb::TILE_H))
                .p(px(6.))
                .cursor_pointer()
                .tooltip(|_, cx| rf_ui::tooltip::label(t!("Choose the apps of this group"), cx))
                .child(
                    div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(10.))
                        .border_1()
                        .border_dashed()
                        .border_color(if self.blocks.spot == Some(plus) { theme.accent } else { secondary.opacity(0.5) })
                        .hover(move |s| s.bg(hover))
                        .child(Icon::new(L::Plus).size(px(16.)).text_color(secondary)),
                )
                .child(self.probe(plus))
                .on_click(cx.listener(move |this, _, window, cx| this.blocks_do(plus, How::Open, window, cx)))
                .into_any_element(),
        );
        v_flex()
            .id(("blocks-card", g))
            .group("blocks-card")
            .relative()
            .w(px(area.card_w(span)))
            .flex_shrink_0()
            .p(px(sb::CARD_PAD - 1.0))
            .rounded(px(14.))
            .bg(pal.field_fill().hsla())
            .border_1()
            .border_color(if lit { theme.accent } else { pal.separator().hsla() })
            .child(self.probe(Spot2::Card(g)))
            .child(head)
            .child(h_flex().flex_wrap().items_start().children(cells))
            .into_any_element()
    }

    /// The card that makes a group: a click, or an app dropped on it.
    fn new_group_card(&mut self, w: f32, goal: Option<Goal>, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let (hover, secondary) = (pal.hover_fill().hsla(), pal.text_secondary().hsla());
        let on = self.blocks.spot == Some(Spot2::NewGroup) || goal == Some(Goal::NewGroup);
        v_flex()
            .id("blocks-new")
            .relative()
            .w(px(w))
            .min_h(px(sb::CARD_HEAD + sb::TILE_H + 2.0 * sb::CARD_PAD))
            .flex_shrink_0()
            .p(px(10.))
            .gap(px(6.))
            .items_center()
            .justify_center()
            .rounded(px(14.))
            .border_1()
            .border_dashed()
            .border_color(if on { theme.accent } else { secondary.opacity(0.5) })
            .cursor_pointer()
            .hover(move |s| s.bg(hover))
            .child(self.probe(Spot2::NewGroup))
            .child(Icon::new(L::Plus).size(px(18.)).text_color(secondary))
            .child(div().text_size(px(12.)).child(t!("New group")))
            .child(div().text_size(px(10.5)).text_center().text_color(secondary).child(t!("or drop an app here")))
            .on_click(cx.listener(|this, _, window, cx| {
                if this.click_allowed() {
                    this.blocks_do(Spot2::NewGroup, How::Open, window, cx)
                }
            }))
            .into_any_element()
    }

    fn block_tile(&mut self, i: usize, w: f32, goal: Option<Goal>, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let hover = pal.hover_fill().hsla();
        let folder = self.folder_at(i).cloned();
        let app = self.tile_app(i)?;
        let (name, icon, held) = match &folder {
            Some(f) => (f.name.clone(), self.folder_picture(&f.apps, TILE_ICON, pal, cx), drag::Picked::Folder { name: f.name.clone(), slot: i }),
            None => (app.name.clone(), self.app_picture(&app, TILE_ICON, pal, cx), drag::Picked::Pin { app: app.clone(), slot: i }),
        };
        let on = Spot2::Tile(i);
        let into = goal == Some(Goal::Into(i));
        let before = matches!(goal, Some(Goal::Put { before: Some(b), .. }) if b == i);
        Some(
            v_flex()
                .id(("blocks-tile", i))
                .relative()
                .w(px(w))
                .h(px(sb::TILE_H))
                .flex_shrink_0()
                .items_center()
                .pt(px(8.))
                .gap(px(5.))
                .rounded(px(10.))
                .border_1()
                .border_color(if into || self.blocks.spot == Some(on) { theme.accent } else { transparent_black() })
                .when(into, |d| d.bg(hover))
                .cursor_pointer()
                .hover(move |s| s.bg(hover))
                .when(self.held_pin() == Some(i), |d| d.opacity(0.35))
                .child(self.probe(on))
                .when(before, |d| d.child(div().absolute().left(px(-2.)).top(px(8.)).bottom(px(8.)).w(px(3.)).rounded_full().bg(theme.accent)))
                .child(icon)
                .child(div().w_full().px(px(3.)).text_size(px(11.)).line_height(px(13.)).text_center().line_clamp(2).child(name))
                .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                    if this.click_allowed() {
                        this.blocks_do(on, if ev.modifiers().control { How::ShowInFolder } else { How::Open }, window, cx)
                    }
                }))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    let origin = this.blocks_origin(i);
                    this.drag_press(held.clone(), ev.position, origin, cx)
                }))
                .when(folder.is_none(), |d| d.on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.open_menu(app.clone(), ev.position, cx))))
                .into_any_element(),
        )
    }

    /// The apps of a category, all of them, or the ones to choose for a group.
    fn render_list(&mut self, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let (hover, secondary) = (pal.hover_fill().hsla(), pal.text_secondary().hsla());
        let choosing = matches!(self.blocks.view, View::Choose(_));
        let title = match self.blocks.view {
            View::Choose(g) => format!("{} «{}»", t!("Apps of"), self.pins.group_names(first()).get(g).cloned().unwrap_or_default()),
            View::Apps(c) => category_look(c).1.to_string(),
            View::Groups => String::new(),
        };
        let head = h_flex()
            .h(px(28.))
            .mb(px(6.))
            .flex_shrink_0()
            .gap(px(6.))
            .items_center()
            .child(small_button("blocks-back", L::ChevronLeft, hover, secondary).on_click(cx.listener(|this, _, window, cx| this.show_view(View::Groups, window, cx))))
            .child(div().min_w_0().truncate().text_size(px(14.)).font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().flex_1().text_size(px(12.)).text_color(secondary).child(self.blocks.flat.len().to_string()))
            .when(choosing, |d| {
                d.child(
                    div()
                        .id("blocks-done")
                        .px(px(12.))
                        .py(px(4.))
                        .rounded(px(8.))
                        .bg(theme.accent)
                        .text_color(theme.accent_text)
                        .text_size(px(12.))
                        .cursor_pointer()
                        .child(t!("Bitti"))
                        .on_click(cx.listener(|this, _, window, cx| this.show_view(View::Groups, window, cx))),
                )
            });
        let cols = self.blocks.cols.max(1);
        let list = uniform_list(
            "blocks-list",
            self.blocks.lines.len(),
            cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                let pal = on_dock_colour(crate::dock::panel::palette(cx));
                let theme = theme_of(pal);
                range
                    .filter_map(|r| {
                        Some(match this.blocks.lines.get(r)?.clone() {
                            Line::Header(h) => div().h(px(LIST_ROW)).flex().items_end().px(px(8.)).pb(px(6.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(pal.text_secondary().hsla()).child(h).into_any_element(),
                            Line::Apps(places) => {
                                let missing = cols - places.len().min(cols);
                                let mut line = h_flex().h(px(LIST_ROW)).w_full().gap(px(4.));
                                for n in places {
                                    line = line.children(this.list_entry(n, pal, theme, cx));
                                }
                                line.children((0..missing).map(|_| div().flex_1().min_w_0())).into_any_element()
                            }
                        })
                    })
                    .collect::<Vec<_>>()
            }),
        )
        .track_scroll(&self.blocks.scroll)
        .flex_1()
        .min_h_0();
        let bar = cx.global::<Settings>().show_scrollbar;
        v_flex()
            .size_full()
            .pb(px(10.))
            .child(head)
            .when(self.blocks.flat.is_empty(), |d| d.child(div().px(px(8.)).text_color(secondary).child(t!("Nothing found"))))
            .child(v_flex().relative().flex_1().min_h_0().child(list).when(bar, |d| d.child(rf_ui::scrollbar::Scrollbar::list("blocks-scrollbar", &self.blocks.scroll, crate::folder_view::scrollbar_mode()))))
            .into_any_element()
    }

    fn list_entry(&mut self, n: usize, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> Option<AnyElement> {
        let app = self.list_app(n)?;
        let hover = pal.hover_fill().hsla();
        let on = Spot2::App(n);
        let icon = self.app_picture(&app, 24.0, pal, cx);
        let chosen = matches!(self.blocks.view, View::Choose(g) if self.pins.is_in_group(&app.id, g));
        let (held, for_menu) = (drag::Picked::Listed { app: app.clone() }, app.clone());
        Some(
            h_flex()
                .id(("blocks-app", n))
                .relative()
                .flex_1()
                .min_w_0()
                .h(px(LIST_ROW - 2.0))
                .px(px(8.))
                .gap(px(10.))
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(if self.blocks.spot == Some(on) { theme.accent } else { transparent_black() })
                .when(chosen, |d| d.bg(theme.selection))
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
                .child(self.probe(on))
                .child(icon)
                .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).child(app.name.clone()))
                .when(chosen, |d| d.child(Icon::new(L::Check).size(px(15.)).text_color(pal.text().hsla())))
                .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                    if this.click_allowed() {
                        this.blocks_do(on, if ev.modifiers().control { How::ShowInFolder } else { How::Open }, window, cx)
                    }
                }))
                .on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.drag_press(held.clone(), ev.position, None, cx)))
                .on_mouse_down(MouseButton::Right, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.open_menu(for_menu.clone(), ev.position, cx)))
                .into_any_element(),
        )
    }

    /// What a tool lists.
    fn render_tool(&mut self, tool: Tool, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let (hover, secondary) = (pal.hover_fill().hsla(), pal.text_secondary().hsla());
        let items = tool_items(tool, &self.query);
        let hint = match tool {
            Tool::Sum if items.is_empty() => t!("Type a sum with + - * / and parentheses. Enter copies the result."),
            Tool::Sum => t!("Enter copies the result."),
            _ if items.is_empty() => t!("Nothing found"),
            _ => "",
        };
        let mut list = h_flex().id("blocks-quick").flex_wrap().items_start().content_start().gap(px(6.)).pb(px(sb::PAD)).overflow_y_scroll();
        for (i, q) in items.into_iter().enumerate() {
            let on = Spot2::Quick(i);
            // (Enter without having moved is the first one's)
            let lit = self.blocks.spot == Some(on) || (self.blocks.spot.is_none() && i == 0);
            let wide = matches!(q.run, Run::Copy(_)) || q.title.chars().count() > 40;
            list = list.child(
                h_flex()
                    .id(("blocks-quick", i))
                    .relative()
                    .when(wide, |d| d.w_full())
                    .when(!wide, |d| d.w(relative(0.49)))
                    .h(px(if tool == Tool::Sum { 60.0 } else { 42.0 }))
                    .px(px(12.))
                    .gap(px(10.))
                    .items_center()
                    .rounded(px(10.))
                    .bg(pal.field_fill().hsla())
                    .border_1()
                    .border_color(if lit { theme.accent } else { transparent_black() })
                    .hover(move |s| s.bg(hover))
                    .cursor_pointer()
                    .child(self.probe(on))
                    .child(Icon::new(q.icon).size(px(16.)).text_color(pal.text().hsla()))
                    .child(div().flex_1().min_w_0().truncate().when(tool == Tool::Sum, |d| d.text_size(px(20.))).child(q.title.clone()))
                    .on_click(cx.listener(move |this, _, window, cx| this.blocks_do(on, How::Open, window, cx))),
            );
        }
        v_flex()
            .size_full()
            .child(small_heading(tool.look().1, pal))
            .when(!hint.is_empty(), |d| d.child(div().mb(px(8.)).text_size(px(12.)).text_color(secondary).child(hint)))
            .child(div().flex_1().min_h_0().child(list.max_h_full()))
            .into_any_element()
    }

    /// The categories and the recent documents.
    fn render_right(&mut self, goal: Option<Goal>, pal: Palette, theme: ThemePalette, cx: &mut Context<Self>) -> AnyElement {
        let (hover, secondary) = (pal.hover_fill().hsla(), pal.text_secondary().hsla());
        let row = |id: (&'static str, usize), on: Spot2, h: f32, lit: bool, spot: Option<Spot2>| {
            h_flex()
                .id(id)
                .relative()
                .h(px(h))
                .flex_shrink_0()
                .px(px(9.))
                .gap(px(10.))
                .items_center()
                .rounded(px(8.))
                .border_1()
                .border_color(if spot == Some(on) { theme.accent } else { transparent_black() })
                .when(lit, |d| d.bg(theme.selection))
                .hover(move |s| s.bg(hover))
                .cursor_pointer()
        };
        let spot = self.blocks.spot;
        let mut cats = v_flex().flex_shrink_0();
        for (i, c) in std::iter::once(None).chain(Category::ALL.map(Some)).enumerate() {
            let n = match c {
                None => self.apps.len(),
                Some(_) => self.blocks.cats.iter().filter(|k| **k == c).count(),
            };
            // (an empty one is there only while an app is in the hand, to be dropped on)
            if n == 0 && c.is_some() && self.drag.held().is_none() {
                continue;
            }
            let (icon, label) = category_look(c);
            let on = Spot2::Cat(c);
            let lit = self.blocks.view == View::Apps(c) || (c.is_some() && goal == c.map(Goal::Cat));
            cats = cats.child(
                row(("blocks-cat", i), on, 32.0, lit, spot)
                    .child(self.probe(on))
                    .child(Icon::new(icon).size(px(15.)).text_color(pal.text().hsla()))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).child(label))
                    .child(div().text_size(px(11.)).text_color(secondary).child(n.to_string()))
                    .child(Icon::new(L::ChevronRight).size(px(12.)).text_color(secondary))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if this.click_allowed() {
                            this.blocks_do(on, How::Open, window, cx)
                        }
                    })),
            );
        }
        let files: Vec<_> = self.recs.iter().take(RECENT_FILES).cloned().collect();
        let recent = (!files.is_empty()).then(|| {
            let mut card = v_flex().p(px(4.)).rounded(px(12.)).bg(pal.field_fill().hsla()).border_1().border_color(pal.separator().hsla());
            for (j, e) in files.into_iter().enumerate() {
                let on = Spot2::File(j);
                let (icon, path) = match &e.pick.source {
                    Source::File(p) => (self.picture(home::rec_key(p), IconSource::File(p.clone()), &e.pick.name, 24.0, pal, cx), Some(p.clone())),
                    Source::App(id) => (self.app_picture(&AppEntry { id: id.clone(), name: e.pick.name.clone() }, 24.0, pal, cx), None),
                };
                card = card.child(
                    row(("blocks-file", j), on, 42.0, false, spot)
                        .child(self.probe(on))
                        .child(icon)
                        .child(
                            v_flex()
                                .flex_1()
                                .min_w_0()
                                .child(div().text_size(px(12.)).truncate().child(e.pick.name.clone()))
                                .child(div().text_size(px(10.5)).text_color(secondary).truncate().child(e.line.clone())),
                        )
                        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
                            if this.click_allowed() {
                                this.blocks_do(on, if ev.modifiers().control { How::ShowInFolder } else { How::Open }, window, cx)
                            }
                        }))
                        .when_some(path, |d, path| d.on_mouse_down(MouseButton::Left, cx.listener(move |this, ev: &MouseDownEvent, _, cx| this.drag_press(drag::Picked::Rec { path: path.clone() }, ev.position, None, cx)))),
                );
            }
            v_flex().flex_shrink_0().mt(px(12.)).child(small_heading(t!("Recent files"), pal)).child(card)
        });
        v_flex()
            .id("blocks-right")
            .w(px(sb::RIGHT_W))
            .h_full()
            .flex_shrink_0()
            .pl(px(sb::PAD))
            .pr(px(sb::PAD - 4.0))
            .pb(px(10.))
            .overflow_y_scroll()
            .child(small_heading(t!("All categories"), pal))
            .child(cats)
            .children(recent)
            .into_any_element()
    }
}

fn small_heading(text: &'static str, pal: Palette) -> Div {
    div().h(px(24.)).flex_shrink_0().px(px(4.)).text_size(px(11.5)).font_weight(FontWeight::SEMIBOLD).text_color(pal.text_secondary().hsla()).child(text)
}

fn small_button(id: impl Into<ElementId>, icon: L, hover: Hsla, color: Hsla) -> Stateful<Div> {
    div().id(id).size(px(24.)).flex_shrink_0().flex().items_center().justify_center().rounded(px(6.)).cursor_pointer().hover(move |s| s.bg(hover)).child(Icon::new(icon).size(px(14.)).text_color(color))
}

#[cfg(test)]
mod tests {
    use super::{Launch, Run, Tool, tool_items};

    #[test]
    fn the_tools_filter_what_they_list() {
        crate::i18n::set(crate::i18n::Lang::from_code("en"));
        let titles = |t, q| tool_items(t, q).into_iter().map(|q| q.title.to_string()).collect::<Vec<_>>();
        assert_eq!(titles(Tool::Sum, "12 * (3 + 4)"), ["12 * (3 + 4) = 84"]);
        assert!(titles(Tool::Sum, "hello").is_empty() && titles(Tool::Sum, "").is_empty());
        assert_eq!(titles(Tool::Actions, "restart"), ["Restart"]);
        assert_eq!(titles(Tool::System, "blue"), ["Bluetooth and devices"]);
        assert_eq!(titles(Tool::Commands, "regis"), ["Registry Editor", "Run in a console: regis"]);
        assert_eq!(tool_items(Tool::Commands, " ping 1.1.1.1 ").last().unwrap().run, Run::Open(Launch::Command("cmd.exe /k ping 1.1.1.1".into())));
        assert_eq!(rf_win::settingscat::split_command("cmd.exe /k a.exe b"), ("cmd.exe".to_string(), "/k a.exe b".to_string()));
        crate::i18n::set(crate::i18n::Lang::Tr);
    }
}
