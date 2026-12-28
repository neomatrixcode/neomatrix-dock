//! The widgets of the middle island (the track that plays, the clock with the weather, the PC's load, what is left of the Claude plan, the
//! GitHub contributions): which there are, where they stand among the icons, and how what they show is read. Pure but for
//! [`claude_history`], which finds a file. The view is rustyfiles' own (`dock/widgets.rs`), the measuring is `meters.rs`.
//!
//! WHERE THEY STAND. The island's row is made anew from the pins and the running apps at every change, so a widget's place cannot be a
//! number. It is kept as the names of the items that stood before it, the nearest first: the widget goes behind the first of them that is
//! in the row now. An app that was closed is thus passed over, and the widget stays where it was among the others.

use super::model::{DockItem, Place};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WidgetKind {
    Music,
    Clock,
    Load,
    Claude,
    GitHub,
}

impl WidgetKind {
    pub const ALL: [WidgetKind; 5] = [Self::Music, Self::Clock, Self::Load, Self::Claude, Self::GitHub];

    /// The name its place is kept under.
    pub fn key(self) -> &'static str {
        match self {
            Self::Music => "widget:music",
            Self::Clock => "widget:clock",
            Self::Load => "widget:load",
            Self::Claude => "widget:claude",
            Self::GitHub => "widget:github",
        }
    }
}

/// A place in front of every item.
const FRONT: &str = "^";
/// How many of the items before a widget are remembered.
const REMEMBERED: usize = 8;
const BETWEEN: char = '\t';

/// The names the items are remembered by. Two apps of one name are told apart by their count. An app is the same whether it is pinned or not.
fn names(items: &[DockItem]) -> Vec<String> {
    let mut seen = std::collections::HashMap::<String, usize>::new();
    items
        .iter()
        .map(|i| {
            let name = match i {
                DockItem::App(a) => format!("app:{}", a.name.to_lowercase().replace(BETWEEN, " ")),
                DockItem::Separator => "line".to_string(),
                DockItem::Place(Place::Start) => "start".to_string(),
                DockItem::Place(p) => format!("{p:?}").to_lowercase(),
                DockItem::Widget { kind, .. } => kind.key().to_string(),
            };
            let n = seen.entry(name.clone()).and_modify(|n| *n += 1).or_insert(1);
            if *n > 1 { format!("{name}#{n}") } else { name }
        })
        .collect()
}

/// What is kept of the widgets' places in this row, one line a widget, in the row's order.
pub fn places(items: &[DockItem]) -> Vec<String> {
    let names = names(items);
    items
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i, DockItem::Widget { .. }))
        .map(|(ix, _)| {
            let before = names[..ix].iter().rev().take(REMEMBERED).map(String::as_str);
            let front = (ix <= REMEMBERED).then_some(FRONT);
            std::iter::once(names[ix].as_str()).chain(before).chain(front).collect::<Vec<_>>().join(&BETWEEN.to_string())
        })
        .collect()
}

/// The row with the widgets in their kept places; one that has none goes to the end.
pub fn insert(mut items: Vec<DockItem>, widgets: Vec<DockItem>, kept: &[String]) -> Vec<DockItem> {
    let kind_key = |i: &DockItem| if let DockItem::Widget { kind, .. } = i { kind.key() } else { "" };
    let line_of = |i: &DockItem| kept.iter().position(|l| l.split(BETWEEN).next() == Some(kind_key(i)));
    // (in the order they stood in: one may stand behind another)
    let mut widgets = widgets;
    widgets.sort_by_key(|w| line_of(w).unwrap_or(usize::MAX));
    for w in widgets {
        let names = names(&items);
        let at = line_of(&w)
            .and_then(|l| kept[l].split(BETWEEN).skip(1).find_map(|n| if n == FRONT { Some(0) } else { names.iter().position(|m| m == n).map(|p| p + 1) }))
            .unwrap_or(items.len());
        // (nothing goes in front of Start)
        let at = at.max(usize::from(matches!(items.first(), Some(DockItem::Place(Place::Start)))));
        items.insert(at, w);
    }
    items
}

// ---------------------------------------------------------------- the Claude plan

/// How much of the plan's two limits is used, per cent, and when that was written (Unix seconds).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlanUse {
    pub five_hours: f32,
    pub week: f32,
    pub seen: i64,
}

impl PlanUse {
    /// What is left of the five hours and of the week at `now`: a limit whose whole time has gone by since the reading is full again.
    pub fn left(&self, now: i64) -> (f32, f32) {
        let gone = now - self.seen;
        let left = |used: f32, length: i64| if gone >= length { 100.0 } else { 100.0 - used.clamp(0.0, 100.0) };
        (left(self.five_hours, 5 * 3600), left(self.week, 7 * 86_400))
    }
}

/// The newest reading in the history the Claude app keeps of the plan's limits. A limit it leaves out has not been started.
pub fn plan_use(json: &str) -> Option<PlanUse> {
    let v: serde_json::Value = serde_json::from_str(json).ok()?;
    let newest = v.get("samples")?.as_array()?.iter().filter(|s| s.get("u").is_some_and(|u| u.is_object())).filter_map(|s| Some((s.get("t")?.as_f64()?, s.get("u")?))).max_by(|a, b| a.0.total_cmp(&b.0))?;
    let used = |k: &str| newest.1.get(k).and_then(serde_json::Value::as_f64).unwrap_or(0.0) as f32;
    Some(PlanUse { five_hours: used("fh"), week: used("sd"), seen: (newest.0 / 1000.0) as i64 })
}

/// That history's file, the one written last: the app installed from the Store keeps it in its package's own folder. Only this file of the
/// app's is ever read, no sign-in and no key.
pub fn claude_history() -> Option<(std::path::PathBuf, std::time::SystemTime)> {
    const FILE: &str = "Claude/plan-usage-history.json";
    let mut at: Vec<std::path::PathBuf> = std::env::var_os("APPDATA").map(|d| std::path::Path::new(&d).join(FILE)).into_iter().collect();
    if let Some(local) = std::env::var_os("LOCALAPPDATA")
        && let Ok(packages) = std::fs::read_dir(std::path::Path::new(&local).join("Packages"))
    {
        at.extend(packages.flatten().filter(|d| d.file_name().to_string_lossy().starts_with("Claude_")).map(|d| d.path().join("LocalCache/Roaming").join(FILE)));
    }
    at.into_iter().filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p))).max().map(|(t, p)| (p, t))
}

// ---------------------------------------------------------------- GitHub

/// A day of the contributions calendar: how many, and how dark its square is (0 to 4).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Day {
    pub count: u32,
    pub level: u8,
}

/// A GitHub user name: letters, digits and single hyphens, 39 at most. What goes into the address is nothing else.
pub fn github_user(text: &str) -> Option<&str> {
    let t = text.trim().trim_start_matches('@');
    (!t.is_empty() && t.len() <= 39 && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') && !t.starts_with('-')).then_some(t)
}

pub fn github_url(user: &str) -> String {
    format!("https://github.com/users/{user}/contributions")
}

/// The days of the public contributions calendar, oldest first.
pub fn contributions(html: &str) -> Vec<Day> {
    fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
        let at = tag.find(&format!(" {name}=\""))? + name.len() + 3;
        tag[at..].split('"').next()
    }
    let tags = |open: &'static str| html.split(open).skip(1).filter_map(|t| t.split_once('>'));
    let counts: std::collections::HashMap<&str, u32> = tags("<tool-tip")
        .filter_map(|(tag, rest)| Some((attr(tag, "for")?, rest.trim_start().split(' ').next()?.replace(',', "").parse().unwrap_or(0))))
        .collect();
    let mut days: Vec<(&str, Day)> = tags("<td")
        .filter_map(|(tag, _)| {
            let level = attr(tag, "data-level")?.parse::<u8>().ok()?.min(4);
            Some((attr(tag, "data-date")?, Day { count: attr(tag, "id").and_then(|id| counts.get(id)).copied().unwrap_or(0), level }))
        })
        .collect();
    // (dates written year first: their order as text is their order)
    days.sort_by_key(|d| d.0);
    days.into_iter().map(|d| d.1).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dock::model::{DockApp, IconSource};

    fn app(name: &str) -> DockItem {
        DockItem::App(DockApp { key: name.into(), name: name.into(), pinned: true, launch: None, icon: IconSource::Window(0), windows: Vec::new(), active: false })
    }

    fn widget(kind: WidgetKind) -> DockItem {
        DockItem::Widget { kind, w: 100, thin: 60 }
    }

    #[test]
    fn a_widget_stays_behind_what_it_stood_behind() {
        let start = || DockItem::Place(Place::Start);
        let row = vec![start(), app("A"), widget(WidgetKind::Music), widget(WidgetKind::Clock), app("B"), app("C"), widget(WidgetKind::Load), DockItem::Separator];
        let kept = places(&row);
        let plain = |r: &[DockItem]| r.iter().filter(|i| !matches!(i, DockItem::Widget { .. })).cloned().collect::<Vec<_>>();
        // (handed over in another order)
        let widgets = || vec![widget(WidgetKind::Load), widget(WidgetKind::Clock), widget(WidgetKind::Music)];
        assert_eq!(insert(plain(&row), widgets(), &kept), row);
        // C was closed: the widget behind it is behind B; A was closed: the two behind it are behind Start, in their order
        let fewer = vec![start(), app("B"), DockItem::Separator];
        assert_eq!(insert(fewer, widgets(), &kept), vec![start(), widget(WidgetKind::Music), widget(WidgetKind::Clock), app("B"), widget(WidgetKind::Load), DockItem::Separator]);
        // one nobody placed goes to the end, and nothing goes in front of Start
        assert_eq!(insert(vec![start(), app("A")], vec![widget(WidgetKind::GitHub)], &kept), vec![start(), app("A"), widget(WidgetKind::GitHub)]);
        let front = places(&[widget(WidgetKind::Clock), app("A")]);
        assert_eq!(insert(vec![app("A")], vec![widget(WidgetKind::Clock)], &front)[0], widget(WidgetKind::Clock));
        assert_eq!(insert(vec![start(), app("A")], vec![widget(WidgetKind::Clock)], &front)[1], widget(WidgetKind::Clock));
    }

    #[test]
    fn two_apps_of_one_name_are_told_apart() {
        let row = vec![app("Chrome"), app("Chrome"), widget(WidgetKind::Clock), app("B")];
        assert_eq!(insert(vec![app("Chrome"), app("Chrome"), app("B")], vec![widget(WidgetKind::Clock)], &places(&row)), row);
    }

    #[test]
    fn the_newest_reading_of_the_plan_counts_until_its_time_is_over() {
        let json = r#"{"version":2,"samples":[{"t":2000000,"u":{"fh":30,"sd":12.5}},{"t":1000000,"u":{"fh":90}},{"t":3000000}]}"#;
        let p = plan_use(json).unwrap();
        assert_eq!(p, PlanUse { five_hours: 30.0, week: 12.5, seen: 2000 });
        assert_eq!(p.left(2000), (70.0, 87.5));
        assert_eq!(p.left(2000 + 5 * 3600), (100.0, 87.5));
        assert_eq!(p.left(2000 + 7 * 86_400), (100.0, 100.0));
        assert_eq!(plan_use(r#"{"samples":[{"t":1000,"u":{"sd":4}}]}"#).unwrap().left(1), (100.0, 96.0), "a limit left out is not started");
        for bad in ["", "[]", "{}", r#"{"samples":[]}"#, r#"{"samples":[{"t":"x","u":{}}]}"#] {
            assert_eq!(plan_use(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_contributions_are_read_in_the_order_of_their_days() {
        let html = r#"<td tabindex="0" data-date="2026-01-02" id="c-1" data-level="4" class="x"></td> <tool-tip id="t" for="c-1" class="y">1,234 contributions on January 2nd.</tool-tip>
            <td data-date="2026-01-01" id="c-0" data-level="0"></td><tool-tip for="c-0">No contributions on January 1st.</tool-tip><td class="label">Mon</td>"#;
        assert_eq!(contributions(html), [Day { count: 0, level: 0 }, Day { count: 1234, level: 4 }]);
        assert!(contributions("").is_empty());
        assert_eq!(github_user(" @some-one "), Some("some-one"));
        for bad in ["", "a/b", "a b", "-a", "é", "a?x=1"] {
            assert_eq!(github_user(bad), None, "{bad}");
        }
    }
}
