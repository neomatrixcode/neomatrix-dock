//! Settings → Dock: the dock's settings on a page of their own.
//!
//! THE ONE SWITCH. `dock_enabled` starts the dock with everything it needs: Start, search and the control centre, our desktop, the
//! programs' tray icons, Windows' taskbar hidden while it runs, the Windows key and Alt+Tab (`dock/parts.rs` is the rule). The parts
//! have no switches here any more; their old settings stay in the file as overrides, and the page says in one line which of them the
//! file holds off, with a button that clears them. A part that could not start is told under the switch (`dock/parts_status.rs`).
//!
//! The page is built from ONE list, [`entries`]:
//! every `dock_*` setting that has a control, with the section it sits in, what it needs, and the texts. The page
//! draws that list and nothing else, and the Settings search reads the same cards (every card builder notes its title and
//! description for the index), so the page and the index cannot drift apart. The list itself is plain data and is tested without a
//! window: no setting left out, none twice, every switch wired to its own field, the dependency on the dock.

use rf_ui::{Icon, IconName as L, tokens::icon};
use gpui::*;
use rf_ui::{FluentBuilder as _, h_flex, v_flex};

use crate::dock::{parts, parts_status};
use crate::dock::size_pref::DockSizePref;
use crate::settings::{self, DockAppsWhere, DockMagnify, DockMaximizedBackdrop, Settings};
use crate::settings_view::{SliderSpec, button, card_body, dropdown, dropdown_with_disabled, hg_focus, section, shell, slider_dragged, slider_for, sw, switch};
use crate::t;
use crate::theme::Palette;

/// The groups of the page, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Section {
    General,
    Left,
    Middle,
    /// The alerts beside Windows' own taskbar, for use without the Dock.
    Alerts,
    /// The shape of Windows' own taskbar, for use without the Dock.
    Taskbar,
    Right,
}

impl Section {
    /// The Settings sub-page a section's settings are on (each island its own, `settings_nav`).
    pub(crate) fn sub(self) -> crate::settings_nav::Sub {
        use crate::settings_nav::Sub;
        match self {
            Section::General => Sub::DockGeneral,
            Section::Left => Sub::DockLeft,
            Section::Middle => Sub::DockMiddle,
            Section::Alerts => Sub::Flyouts,
            Section::Taskbar => Sub::Taskbar,
            Section::Right => Sub::DockRight,
        }
    }

    pub(crate) const ALL: [Section; 6] = [Section::General, Section::Left, Section::Middle, Section::Alerts, Section::Taskbar, Section::Right];

    pub(crate) fn title(self) -> &'static str {
        match self {
            Section::General => t!("GENEL"),
            Section::Left => t!("SOL ADA"),
            Section::Middle => t!("ORTA ADA"),
            Section::Alerts => t!("ALERTS WITHOUT THE DOCK"),
            Section::Taskbar => t!("WINDOWS' TASKBAR"),
            Section::Right => t!("SAĞ ADA"),
        }
    }

    /// The title where the Dock is: at a side of the screen its islands stand top, middle and bottom (issue 907: "LEFT
    /// ISLAND" named the island at the top).
    pub(crate) fn title_at(self, position: crate::settings::DockPosition) -> &'static str {
        match (self, position) {
            (Section::Left, crate::settings::DockPosition::Right | crate::settings::DockPosition::Left) => t!("ÜST ADA"),
            (Section::Right, crate::settings::DockPosition::Right | crate::settings::DockPosition::Left) => t!("ALT ADA"),
            _ => self.title(),
        }
    }
}

/// What a setting needs before it does anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Needs {
    /// Nothing: it is the switch that starts the dock.
    Nothing,
    /// The dock runs: the islands, the panels and the shell host are all one process, started only by the dock switch.
    DockOn,
    /// The dock runs and hides automatically: the settings of how it hides and comes back do nothing otherwise (the user, 2026-12-20:
    /// "Slide away" looked like a setting of its own while auto-hide was off).
    AutoHide,
    /// The dock runs with HyperIsland on: the settings of what HyperIsland shows.
    HyperIsland,
    /// The Dock is off: it has HyperIsland, and the alerts beside Windows' taskbar would come twice.
    DockOff,
    /// The alerts beside Windows' taskbar are on.
    Flyouts,
    /// The shape of Windows' taskbar is on, and (the second) it is in pieces.
    Taskbar,
    TaskbarSplit,
    /// The Dock is the capsule beside Windows' taskbar.
    Capsule,
}

impl Needs {
    /// Whether the control can be used with these settings.
    pub(crate) fn met(self, s: &Settings) -> bool {
        match self {
            Needs::Nothing => true,
            Needs::DockOn => s.dock_enabled,
            Needs::AutoHide => s.dock_enabled && s.dock_autohide,
            Needs::HyperIsland => s.dock_enabled && s.dock_hyperisland,
            Needs::DockOff => !s.dock_enabled || s.dock_capsule,
            Needs::Flyouts => Needs::DockOff.met(s) && s.flyouts_enabled,
            Needs::Taskbar => Needs::DockOff.met(s) && s.taskbar_look,
            Needs::TaskbarSplit => Needs::Taskbar.met(s) && s.taskbar_split,
            Needs::Capsule => s.dock_enabled && s.dock_capsule,
        }
    }

    /// The one line shown under a control that cannot be used yet.
    pub(crate) fn reason(self) -> &'static str {
        match self {
            Needs::Nothing => "",
            Needs::DockOn => t!("Dock kapalı: bu ayar yalnızca Dock çalışırken işe yarar. Açmak için sayfanın başındaki Dock anahtarını kullanın."),
            Needs::AutoHide => t!("Otomatik gizleme kapalı: bu ayar yalnızca \"Dock'u otomatik gizle\" açıkken işe yarar."),
            Needs::HyperIsland => t!("HyperIsland kapalı: bu ayar yalnızca HyperIsland açıkken işe yarar."),
            Needs::DockOff => t!("The Dock is on and shows its own alerts (HyperIsland): this is for use without it."),
            Needs::Flyouts => t!("The alerts beside Windows' taskbar are off: this only does something while they are on and the Dock is off."),
            Needs::Taskbar => t!("The shape of Windows' taskbar is off: this only does something while it is on and the Dock is off."),
            Needs::Capsule => t!("The Dock is not a capsule: this only does something while \"Only the capsule\" is on."),
            Needs::TaskbarSplit => t!("The taskbar is one piece: this only does something while it is in pieces."),
        }
    }
}

/// "rustyfiles as the Windows shell" was turned on: the Dock is the shell from the next sign-in, so its switch goes on too (issue 1085:
/// the shell's host ran with the switch off, its parts off). The shell's own dock holds it on whatever the file says
/// (`dock::parts::hold_on_as_shell`); this keeps the page saying the same.
pub fn switch_on_for_shell(cx: &mut App) {
    crate::settings::update(cx, |s| s.dock_enabled = true);
}

/// The control of an entry, with how it reads and writes its own field (the tests check that it touches that field and no other).
#[derive(Clone, Copy)]
pub(crate) enum Control {
    /// A switch on a boolean setting.
    Switch(fn(&Settings) -> bool, fn(&mut Settings, bool)),
    /// The size slider (`dock::size_slider`, which writes the field itself): the setter is what ties the entry to its field in the tests.
    Size(fn(&Settings) -> DockSizePref, #[cfg_attr(not(test), allow(dead_code))] fn(&mut Settings, DockSizePref)),
    /// Optional opacity override (`None` keeps shipped defaults: 100% opaque in solid mode, default HyperGlass tint in glass mode).
    Opacity(fn(&Settings) -> Option<u8>, #[cfg_attr(not(test), allow(dead_code))] fn(&mut Settings, Option<u8>)),
    /// A number on a slider, with a button back to what it ships as (`None`): its reader, its writer and its least and greatest value.
    Steps(fn(&Settings) -> u8, fn(&mut Settings, Option<u8>), (u8, u8)),
    Magnify(fn(&Settings) -> DockMagnify, fn(&mut Settings, DockMagnify)),
    /// Backdrop behind the Dock when a window is maximised and space is reserved (a dropdown); the setter ties the entry to its field in the tests while the live control uses [`Settings::set_dock_maximized_backdrop`].
    MaximizedBackdrop(fn(&Settings) -> DockMaximizedBackdrop, #[cfg_attr(not(test), allow(dead_code))] fn(&mut Settings, DockMaximizedBackdrop)),
    /// Which dock shows which running app (a dropdown).
    AppsWhere(fn(&Settings) -> DockAppsWhere, fn(&mut Settings, DockAppsWhere)),
    /// The left island's search (a dropdown).
    Search(fn(&Settings) -> crate::settings::DockSearch, fn(&mut Settings, crate::settings::DockSearch)),
    City(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// The apps the dock leaves out ("chrome.exe, Spotify"): a text asked for in a window of its own, like the city, but with
    /// nothing of the weather in it.
    Apps(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// A published calendar's address: a text asked for in a window of its own, shown on the page only as set or not (it is a
    /// secret: a screenshot of Settings must not give the calendar away).
    Calendar(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// A number from a short list (a dropdown): the islands' corner radius, the previews' size (issue 463).
    Pick(fn(&Settings) -> u8, fn(&mut Settings, u8), fn() -> Vec<(u8, String)>),
    /// A colour, `#RRGGBB`, or empty for the look's own: a few to click and one's own written in a window (as the accent colour).
    Color(fn(&Settings) -> &str, fn(&mut Settings, String)),
    /// Custom image path for the dock's Start button (Browse + Reset).
    StartIcon(fn(&Settings) -> &str, fn(&mut Settings, String)),
}

/// How an entry is drawn with the current settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowState {
    /// Fully usable.
    Live,
    /// The dock is off: dimmed, nothing to click, one line says why.
    Inert,
}

/// One setting of the page.
#[derive(Clone, Copy)]
pub(crate) struct Entry {
    /// The control's element id (kept as it was on the old page).
    pub id: &'static str,
    /// The field of `Settings` it changes (only the tests read it: they compare these with the fields the struct really has).
    #[cfg_attr(not(test), allow(dead_code))]
    pub field: &'static str,
    pub section: Section,
    pub needs: Needs,
    pub icon: L,
    pub title: &'static str,
    /// The description; none for the city, whose line shows the city (see [`city_line`]), and none for the list of apps, whose line
    /// shows the list.
    pub desc: Option<&'static str>,
    pub control: Control,
}

impl Entry {
    /// Whether the control works or is inert with these settings.
    pub(crate) fn state(&self, s: &Settings) -> RowState {
        if self.needs.met(s) { RowState::Live } else { RowState::Inert }
    }
}

/// What the size slider does, under its title.
pub(crate) fn size_desc() -> &'static str {
    t!("Dock'un tamamı kaydırıcıyla seçtiğiniz oranda büyür ya da küçülür: adalar, simgeler, arama alanı, saat, tepsi simgeleri ve aralıklar. %100, Dock'un her zamanki boyutudur. Kaydırırken çalışan Dock sizinle birlikte değişir; ekranda ayrılan şerit ve simgelerin keskinliği bıraktığınızda güncellenir.")
}

/// The intro at the top of the page.
pub(crate) fn intro() -> &'static str {
    t!("Dock, ekranın altındaki üç yüzen adadır: Başlat ve arama, uygulamalar, sistem simgeleri ve saat. Tek anahtarla açılır ve gereken her şeyi birlikte getirir. Varsayılan olarak kapalıdır.")
}

/// Every dock setting that has a control, in the order of the page.
pub(crate) fn entries() -> Vec<Entry> {
    use Section::*;
    #[allow(clippy::too_many_arguments)]
    fn e(
        id: &'static str,
        field: &'static str,
        section: Section,
        needs: Needs,
        icon: L,
        title: &'static str,
        desc: Option<&'static str>,
        control: Control,
    ) -> Entry {
        Entry { id, field, section, needs, icon, title, desc, control }
    }
    let dock = Needs::DockOn;
    vec![
        // ---- GENEL
        e(
            "dock-show",
            "dock_enabled",
            General,
            Needs::Nothing,
            L::PanelBottom,
            parts::switch_title(),
            Some(parts::switch_description()),
            Control::Switch(|s| s.dock_enabled, |s, v| s.dock_enabled = v),
        ),
        e(
            "dock-capsule",
            "dock_capsule",
            General,
            dock,
            L::PanelBottom,
            t!("Only the capsule"),
            Some(t!("The Dock is one capsule with the Start icon and the apps. Windows keeps its taskbar, its desktop and its notification area, and its alerts and its taskbar can still be shaped here. Things dropped between the icons are added to the Dock.")),
            Control::Switch(|s| s.dock_capsule, |s, v| s.dock_capsule = v),
        ),
        e(
            "dock-capsule-tray",
            "dock_capsule_tray",
            General,
            Needs::Capsule,
            L::Bell,
            t!("The clock and the tray icons beside the capsule"),
            Some(t!("The Dock's right island stands in the corner beside the capsule: the tray icons, the clock and the notifications. Windows' taskbar is hidden meanwhile and comes back when this is turned off or the Dock stops.")),
            Control::Switch(|s| s.dock_capsule_tray, |s, v| s.dock_capsule_tray = v),
        ),
        e(
            "dock-capsule-tray-corner",
            "dock_capsule_tray_corner",
            General,
            Needs::Capsule,
            L::Clock,
            t!("Corner of the clock and the tray icons"),
            Some(t!("At the bottom that island hides with the capsule. At the top it hides by itself, and holding the pointer at the top edge of the screen brings it back: in the right corner, left of the window's buttons.")),
            Control::Pick(|s| corner_index(s.dock_capsule_tray_corner), |s, v| s.dock_capsule_tray_corner = corner_at(v), corner_choices),
        ),
        e(
            "dock-capsule-tray-mirror",
            "dock_capsule_tray_mirror",
            General,
            Needs::Capsule,
            L::Clock,
            t!("Mirror the clock and the tray icons"),
            Some(t!("That island's order the other way round: the notifications at its left end, then the clock and the symbols, and the tray icons at its right end. It suits the left corners and works in all four.")),
            Control::Switch(|s| s.dock_capsule_tray_mirror, |s, v| s.dock_capsule_tray_mirror = v),
        ),
        e(
            "dock-reserve",
            "dock_reserve",
            General,
            dock,
            L::AppWindow,
            t!("Pencereler dock'un altına girmesin"),
            Some(t!("Büyütülmüş pencereler dock'un üstünde durur. Kapalıyken dock yalnızca pencerelerin üstünde yüzer.")),
            Control::Switch(|s| s.dock_reserve, |s, v| s.dock_reserve = v),
        ),
        // The Dock's style (the owner, 2026-12-12: "always one bar" is a look of its own, not a detail of the backdrop): separate islands, or
        // one bar across the whole edge. The file keeps the value it always had (`dock_backdrop_always`), so nothing is migrated.
        e(
            "dock-backdrop-always",
            "dock_backdrop_always",
            General,
            dock,
            L::PanelBottom,
            t!("Dock tarzı"),
            Some(t!("Tek çubukta üç ada, ekranın tüm genişliğinde tek bir çubukta birleşir: yalnızca bir pencere büyütülmüşken ya da her zaman. Çubuğun görünüşü \"Büyütülmüş pencerede dock arka planı\" seçiminden gelir. Tek çubuk seçilince \"Pencereler dock'un altına girmesin\" açılır. Otomatik gizleme açıkken çubuk dock ile birlikte gizlenir. Tam ekranda da gizlenir.")),
            Control::Pick(style_of, set_style, style_choices),
        ),
        e(
            "dock-maximized-backdrop",
            "dock_maximized_backdrop",
            General,
            dock,
            L::Layers,
            t!("Büyütülmüş pencerede dock arka planı"),
            Some(t!("Pencereler dock'un altına girmediğinde büyütülmüş bir pencere varken dock adalarının arkasına tam genişlikte bir şerit koyar.")),
            Control::MaximizedBackdrop(|s| s.dock_maximized_backdrop, |s, v| s.dock_maximized_backdrop = v),
        ),
        e(
            "dock-backdrop-hide-maximized",
            "dock_backdrop_hide_maximized",
            General,
            dock,
            L::Layers,
            t!("Büyütülmüş pencerede çubuk opak olsun"),
            Some(t!("Masaüstünde yalnızca adalar görünür (saydam); büyütülmüş bir pencere varken tam genişlikte çubuk ve adalar opak olur. Bir arka plan stili seçili ve \"Pencereler dock'un altına girmesin\" açık olmalı.")),
            Control::Switch(|s| s.dock_backdrop_hide_maximized, |s, v| s.dock_backdrop_hide_maximized = v),
        ),
        e(
            "dock-bar-app-theme",
            "dock_bar_app_theme",
            General,
            dock,
            L::Palette,
            t!("Tek çubuk uygulamanın temasını izlesin"),
            Some(t!("Tek çubuk tarzında çubuk, adaları ve Dock'un panelleri RustyFiles'ın temasının renklerini alır: Açık, Koyu, OLED siyah, tema klasörü, vurgu rengi ve malzeme.")),
            Control::Switch(|s| s.dock_bar_app_theme, |s, v| s.dock_bar_app_theme = v),
        ),
        e(
            "dock-taskbar-fully-hidden",
            "shell_taskbar_fully_hidden",
            General,
            dock,
            L::PanelBottom,
            t!("Windows görev çubuğu tamamen gizli kalsın"),
            Some(t!("İmleç ekranın kenarına gelince Windows görev çubuğu çıkmaz. Kapalıyken Windows'un otomatik gizlemesi açılır ve görev çubuğu kenarda belirebilir.")),
            Control::Switch(|s| s.shell_taskbar_fully_hidden, |s, v| s.shell_taskbar_fully_hidden = v),
        ),
        e(
            "dock-minimize-flight",
            "dock_minimize_flight",
            General,
            dock,
            L::Minimize2,
            t!("Küçültülen pencereler görev çubuğuna doğru uçsun"),
            Some(t!("Açıkken Windows küçültme ve geri getirme hareketini yine yapar: pencere, gizli görev çubuğundaki düğmesinin yerine doğru uçar. Kapalıyken bu hareket yapılmaz, çünkü varacağı yer ekranda görünmez.")),
            Control::Switch(|s| s.dock_minimize_flight, |s, v| s.dock_minimize_flight = v),
        ),
        e(
            "dock-position",
            "dock_position",
            General,
            dock,
            L::PanelRight,
            t!("Position of the Dock"),
            Some(t!("The edge of the screen the Dock stands at. At the left and the right its icons stand in a column.")),
            Control::Pick(|s| position_index(s.dock_position), |s, v| s.dock_position = position_at(v), position_choices),
        ),
        e(
            "dock-size",
            "dock_size",
            General,
            dock,
            L::Maximize2,
            t!("Dock boyutu"),
            Some(size_desc()),
            Control::Size(|s| s.dock_size, |s, v| s.dock_size = v),
        ),
        e(
            "dock-reversed",
            "dock_reversed",
            General,
            dock,
            L::ArrowLeftRight,
            t!("Reverse the Dock's order"),
            Some(t!("The icons run from right to left, or from the bottom up on a side edge: Start goes to the other end, and the Recycle Bin, Downloads and Task Manager to Start's place.")),
            Control::Switch(|s| s.dock_reversed, |s, v| s.dock_reversed = v),
        ),
        e(
            "dock-icon-size",
            "dock_icon_size",
            General,
            dock,
            L::Maximize2,
            t!("Icon size"),
            Some(t!("How much of the Dock's height the icons fill: a smaller icon leaves more room around it. The Dock keeps its height.")),
            Control::Steps(|s| s.dock_icon_size, |s, v| s.dock_icon_size = v.unwrap_or(44), rf_win::dock::layout::ICON_SIZES),
        ),
        e(
            "dock-icon-gap",
            "dock_icon_gap",
            General,
            dock,
            L::MoveHorizontal,
            t!("Space between icons"),
            Some(t!("On the full Dock. With none the icons stand side by side.")),
            Control::Steps(|s| s.dock_icon_gap, |s, v| s.dock_icon_gap = v.unwrap_or(10), rf_win::dock::layout::ICON_GAPS),
        ),
        e(
            "dock-thin-icon-size",
            "dock_thin_icon_size",
            General,
            dock,
            L::Maximize2,
            t!("Icon size while a window is maximized"),
            Some(t!("The icons of the thin Dock. They are never bigger than those of the full Dock.")),
            Control::Steps(|s| s.dock_thin_icon_size, |s, v| s.dock_thin_icon_size = v.unwrap_or(26), rf_win::dock::layout::THIN_ICONS),
        ),
        e(
            "dock-thin-icon-gap",
            "dock_thin_icon_gap",
            General,
            dock,
            L::MoveHorizontal,
            t!("Space between icons while a window is maximized"),
            Some(t!("The thin Dock takes its own width from it, and is never wider than the full Dock.")),
            Control::Steps(displayed_thin_gap, |s, v| s.dock_thin_icon_gap = v, rf_win::dock::layout::ICON_GAPS),
        ),
        e(
            "dock-side-tall",
            "dock_side_tall",
            General,
            dock,
            L::ChevronsUpDown,
            t!("Yan adalar Dock kadar yüksek olsun"),
            Some(t!("Sol ve sağ ada orta adayla aynı yükseklikte çizilir. Kapalıyken daha alçaktırlar. Dock bir pencere büyütüldüğü için inceldiğinde üçü de ince olur.")),
            Control::Switch(|s| s.dock_side_tall, |s, v| s.dock_side_tall = v),
        ),
        e(
            "dock-autohide",
            "dock_autohide",
            General,
            dock,
            L::ArrowDownToLine,
            t!("Dock'u otomatik gizle"),
            Some(t!("Dock ekranın altında saklanır, imleç alt kenara gelince çıkar ve imleç ayrılınca yeniden saklanır. Açıkken pencereler için yer ayırmaz.")),
            Control::Switch(|s| s.dock_autohide, |s, v| s.dock_autohide = v),
        ),
        e(
            "dock-autohide-windows",
            "dock_autohide_windows",
            General,
            Needs::AutoHide,
            L::AppWindow,
            t!("Yalnızca bir pencere Dock'un üstüne gelince gizle"),
            Some(t!("Otomatik gizleme açıkken Dock yalnızca bir pencere onun durduğu yere uzanınca saklanır; pencere küçültülünce, kapanınca ya da çekilince kendiliğinden geri gelir.")),
            Control::Switch(|s| s.dock_autohide_windows, |s, v| s.dock_autohide_windows = v),
        ),
        e(
            "dock-autohide-delay",
            "dock_autohide_delay",
            General,
            Needs::AutoHide,
            L::Timer,
            t!("Gizlenmeden önce bekleme"),
            Some(t!("Otomatik gizleme açıkken imleç Dock'tan ayrıldıktan sonra ne kadar beklenip saklanacağı.")),
            Control::Pick(|s| s.dock_autohide_delay, |s, v| s.dock_autohide_delay = v, autohide_delay_choices),
        ),
        e(
            "dock-autohide-slide",
            "dock_autohide_slide",
            General,
            Needs::AutoHide,
            L::MoveVertical,
            t!("Kayarak gizlen"),
            Some(t!("Otomatik gizleme açıkken Dock bir anda kaybolmak yerine ekranın kenarından aşağı kayar ve yukarı kayarak geri gelir.")),
            Control::Switch(|s| s.dock_autohide_slide, |s, v| s.dock_autohide_slide = v),
        ),
        e(
            "dock-reveal-delay",
            "dock_reveal_delay",
            General,
            Needs::AutoHide,
            L::Clock,
            t!("Dock çıkmadan önce kenarda bekle"),
            Some(t!("Otomatik gizleme açıkken Dock, imleç ekranın kenarında bu kadar kalınca çıkar. Böylece penceresinin alt kenarında düğmeleri olan uygulamalar, imleç oradan her geçtiğinde Dock açılmadan kullanılabilir.")),
            Control::Pick(|s| s.dock_reveal_delay, |s, v| s.dock_reveal_delay = v, reveal_delay_choices),
        ),
        e(
            "dock-fullscreen-ignored-apps",
            "dock_fullscreen_ignored_apps",
            General,
            dock,
            L::Maximize,
            // (English until the maintainer gives the Turkish; the line under the title shows the list, the example is in the title)
            t!("Apps that never make the dock hide as for a full-screen game (for example FL64.exe, Lightshot.exe)"),
            None,
            Control::Apps(|s| s.dock_fullscreen_ignored_apps.as_str(), |s, v| s.dock_fullscreen_ignored_apps = v),
        ),
        e(
            "dock-opaque",
            "dock_opaque",
            General,
            dock,
            L::Square,
            t!("Düz arka plan"),
            Some(t!("Adalar cam yerine düz, opak bir zeminle çizilir: hareketli bir duvar kâğıdında ya da pencerelerin önünde simgeler daha kolay seçilir.")),
            Control::Switch(|s| s.dock_opaque, |s, v| s.dock_opaque = v),
        ),
        e(
            "dock-fill-color",
            "dock_fill_color",
            General,
            dock,
            L::Palette,
            t!("Colour of the solid background"),
            Some(t!("The Dock's colour while the solid background is on. The text turns light or dark to stay readable on it.")),
            Control::Color(|s| s.dock_fill_color.as_str(), |s, v| s.dock_fill_color = v),
        ),
        e(
            "dock-fill-wallpaper",
            "dock_fill_wallpaper",
            General,
            dock,
            L::Image,
            t!("Colours from the wallpaper"),
            Some(t!("The solid background takes the main colour of the main monitor's desktop picture, made dark, instead of the colours chosen here; a new picture gives new colours within seconds. With Wallpaper Engine, the live wallpaper's preview counts.")),
            Control::Switch(|s| s.dock_fill_wallpaper, |s, v| s.dock_fill_wallpaper = v),
        ),
        e(
            "dock-fill-same",
            "dock_fill_same",
            General,
            dock,
            L::Palette,
            t!("The same colour for the clock and the tray icons"),
            Some(t!("Off: that island has the colour below, or a second colour of the wallpaper.")),
            Control::Switch(|s| s.dock_fill_same, |s, v| s.dock_fill_same = v),
        ),
        e(
            "dock-tray-fill-color",
            "dock_tray_fill_color",
            General,
            dock,
            L::Palette,
            t!("Colour of the clock and the tray icons"),
            Some(t!("Counts while the solid background is on and the island does not share the Dock's colour.")),
            Control::Color(|s| s.dock_tray_fill_color.as_str(), |s, v| s.dock_tray_fill_color = v),
        ),
        e(
            "dock-opacity",
            "dock_opacity",
            General,
            dock,
            L::Sun,
            t!("Dock saydamlığı"),
            Some(t!("Dock adalarının yoğunluğunu ayarlar (%0 tamamen şeffaf, %100 tam yoğun). Değiştirilmedikçe cam ve düz arka plan varsayılan görünümünü korur.")),
            Control::Opacity(|s| s.dock_opacity, |s, v| s.dock_opacity = v),
        ),
        e(
            "dock-adaptive-tone",
            "dock_adaptive_tone",
            General,
            dock,
            L::SunMoon,
            t!("Cam, arkasındakine göre açılıp koyulaşsın"),
            Some(t!("Açıkken parlak bir pencerenin ya da duvar kâğıdının önünde ada açık renk cama ve koyu yazıya geçer. Kapalıyken cam her zaman temayı izler.")),
            Control::Switch(|s| s.dock_adaptive_tone, |s, v| s.dock_adaptive_tone = v),
        ),
        e(
            "dock-icon-shadow",
            "dock_icon_shadow",
            General,
            dock,
            L::Sparkles,
            t!("Açık camda simgelerin altında gölge"),
            Some(t!("Dock'un camı açık renge döndüğünde beyaz ve açık gri simgeler görünür kalır.")),
            Control::Switch(|s| s.dock_icon_shadow, |s, v| s.dock_icon_shadow = v),
        ),
        e(
            "dock-performance",
            "dock_performance",
            General,
            dock,
            L::Gauge,
            t!("Performans kipi"),
            Some(t!("Dock hareket etmez ve cam yerine düz zeminle çizilir: bir oyun ekran kartını meşgul ederken daha az iş yapar.")),
            Control::Switch(|s| s.dock_performance, |s, v| s.dock_performance = v),
        ),
        e(
            "dock-show-desktop",
            "dock_show_desktop",
            General,
            dock,
            L::Monitor,
            t!("Masaüstünü göster şeridi"),
            Some(t!("Sağ adanın en sağında, zilden sonra ince bir şerit: tıklayınca bütün pencereler küçülür ve masaüstü görünür, bir daha tıklayınca geri gelir.")),
            Control::Switch(|s| s.dock_show_desktop, |s, v| s.dock_show_desktop = v),
        ),
        e(
            "dock-gap-menu",
            "dock_gap_menu",
            General,
            dock,
            L::MousePointer,
            t!("Adalar arasındaki boşlukta Dock menüsü"),
            Some(t!("Dock'un adaları arasındaki boşluğa ya da Dock ile ekranın kenarı arasındaki ince şeride sağ tıklayınca masaüstünün menüsü yerine Dock'un kendi menüsü açılır. Açıkken buralardaki sol tık ve tekerlek arkadaki pencereye ya da masaüstüne ulaşmaz; sürüklenen dosyalar yine arkadakine bırakılır.")),
            Control::Switch(|s| s.dock_gap_menu, |s, v| s.dock_gap_menu = v),
        ),
        e(
            "dock-edge-gap",
            "dock_edge_gap",
            General,
            dock,
            L::MoveVertical,
            t!("Distance from the screen edge"),
            Some(t!("How far the dock floats from the edge it stands at. At 0 it stands flush with the edge, so a pointer thrown to the very edge lands on the dock. The room kept for maximised windows follows it.")),
            Control::Pick(|s| s.dock_edge_gap, |s, v| s.dock_edge_gap = v, edge_gap_choices),
        ),
        e(
            "dock-hypertask",
            "dock_hypertask",
            General,
            dock,
            L::Activity,
            t!("Windows Görev Yöneticisi yerine HyperTask'ı aç"),
            Some(t!("Dock'un sağ tık menüsündeki ve Başlat'taki Görev Yöneticisi, HyperTask kuruluysa onu açar (Ayarlar › Eklentiler). Kurulu değilse Windows'un Görev Yöneticisi eskisi gibi açılır.")),
            Control::Switch(|s| s.dock_hypertask, |s, v| s.dock_hypertask = v),
        ),
        e(
            "dock-tray-compact",
            "dock_tray_compact",
            General,
            dock,
            L::LayoutGrid,
            t!("Sıkışık tepsi"),
            Some(t!("Sağ adadaki tepsi simgeleri birbirine daha yakın durur; aynı yere daha çok simge sığar. Yalnızca adada gösterilen program simgelerine uygulanır: ^ panelindekilere ve Windows'un kendi göstergelerine (ağ, ses, güvenlik) uygulanmaz.")),
            Control::Switch(|s| s.dock_tray_compact, |s, v| s.dock_tray_compact = v),
        ),
        e(
            "dock-pins-left",
            "dock_pins_left",
            General,
            dock,
            L::PanelLeft,
            if crate::settings::dock_vertical() { t!("Çalışmayan sabit uygulamalar üstte") } else { t!("Çalışmayan sabit uygulamalar solda") },
            Some(t!("Sabitlenmiş ama açık olmayan uygulamalar sol adada başlatıcı olarak durur; ortadaki adada yalnızca çalışan uygulamalar olur.")),
            Control::Switch(|s| s.dock_pins_left, |s, v| s.dock_pins_left = v),
        ),
        e(
            "dock-apps-left",
            "dock_apps_left",
            General,
            dock,
            L::PanelLeft,
            t!("Uygulamalar solda"),
            Some(t!("Alttaki Dock'ta uygulamalar ekranın ortası yerine Başlat ve aramanın hemen yanında durur, Windows 10'daki gibi. Dock sağ kenardayken etkisi yoktur.")),
            Control::Switch(|s| s.dock_apps_left, |s, v| s.dock_apps_left = v),
        ),
        e(
            "dock-left-centre",
            "dock_left_centre",
            General,
            dock,
            L::PanelLeft,
            t!("Başlat ve arama ortada"),
            Some(t!("Alttaki Dock'ta Başlat ve arama ekranın solu yerine uygulamaların hemen önünde durur ve ikisi birlikte ortalanır, Windows 11'deki gibi. Dock sağ kenardayken ya da uygulamalar soldayken etkisi yoktur.")),
            Control::Switch(|s| s.dock_left_centre, |s, v| s.dock_left_centre = v),
        ),
        e(
            "dock-left-centre-space",
            "dock_left_centre_space",
            General,
            dock,
            L::MoveHorizontal,
            t!("Başlat ile uygulamalar arasındaki boşluk"),
            Some(t!("Başlat ve arama ortadayken uygulamalarla aralarındaki boşluk. Büyütme açıkken küçük bir boşluk, simgelerin üzerine gelince büyüyeceği yeri azaltır.")),
            Control::Pick(|s| s.dock_left_centre_space, |s, v| s.dock_left_centre_space = v, left_centre_space_choices),
        ),
        e(
            "dock-labels",
            "dock_labels",
            General,
            dock,
            L::CaseSensitive,
            t!("İkonların altında adlar"),
            Some(t!("Ortadaki adada her uygulamanın adı ikonunun altında yazar.")),
            Control::Switch(|s| s.dock_labels, |s, v| s.dock_labels = v),
        ),
        e(
            "dock-text-color",
            "dock_text_color",
            General,
            dock,
            L::Palette,
            t!("Dock'un yazı rengi"),
            Some(t!("Pencere başlıkları, saat ve adlar bu renkte, tam opak yazılır. Varsayılan: Dock'un kendi rengi.")),
            Control::Color(|s| s.dock_text_color.as_str(), |s, v| s.dock_text_color = v),
        ),
        e(
            "dock-tray-two-rows",
            "dock_tray_two_rows",
            General,
            dock,
            L::Rows2,
            t!("Tepsi iki satırda"),
            Some(t!("Sağ adadaki tepsi simgeleri olağan boylarında, iki satır halinde dizilir; aynı genişliğe iki kat simge sığar. Yalnızca adada gösterilen program simgelerine uygulanır: ^ panelindekilere ve Windows'un kendi göstergelerine (ağ, ses, güvenlik) uygulanmaz.")),
            Control::Switch(|s| s.dock_tray_two_rows, |s, v| s.dock_tray_two_rows = v),
        ),
        e(
            "dock-tray-all-icons",
            "dock_tray_all_icons",
            General,
            dock,
            L::Grid2x2,
            t!("Tepsi simgelerinin tümü adada"),
            Some(t!("Sağ adadaki tepsi simgelerinin tümü, sığmayan bir simge kalmadan, adada her zaman görünür: ne bir sınıra takılırlar ne de ^ panelinde beklerler. Şerit, simgeler gerektirdiği kadar sola doğru büyür ve ada bununla genişler. Kapalıyken simgeler adaya sığdıkları kadar yerde durur, sığmayanın hepsi ^ panelindedir.")),
            Control::Switch(|s| s.dock_tray_all_icons, |s, v| s.dock_tray_all_icons = v),
        ),
        e(
            "dock-all-monitors",
            "dock_all_monitors",
            General,
            dock,
            L::Monitor,
            t!("Dock'u her ekranda göster"),
            Some(t!("Birden çok ekranınız varsa her ekranın altında bir dock bulunur: Başlat logosu ve arama, uygulamalar, saat ve zil. Hava durumu, tepsi simgeleri, ağ ve ses düğmeleri yalnızca ana ekrandaki dock'ta kalır. Ekran dar kalırsa önce arama alanı düğmeye dönüşür, sonra zil gider. Kapalıyken ya da tek ekranda dock yalnızca ana ekrandadır.")),
            Control::Switch(|s| s.dock_all_monitors, |s, v| s.dock_all_monitors = v),
        ),
        e(
            "dock-magnify",
            "dock_magnify",
            General,
            dock,
            L::ZoomIn,
            t!("Simge büyütme"),
            Some(t!("Fare dock'un üzerindeyken simgeler Mac'teki gibi büyür: Hafif 1,25 katına, Tam 1,55 katına kadar.")),
            Control::Magnify(|s| s.dock_magnify, |s, v| s.dock_magnify = v),
        ),
        e(
            "dock-lively",
            "dock_lively",
            General,
            dock,
            L::Sparkles,
            t!("Canlı animasyonlar"),
            Some(t!("Simgeler büyürken ve sürüklenip bırakılınca yerine kayarken hedefini biraz geçip geri gelir, yay gibi.")),
            Control::Switch(|s| s.dock_lively, |s, v| s.dock_lively = v),
        ),
        e(
            "dock-lock-icons",
            "dock_lock_icons",
            General,
            dock,
            L::Lock,
            t!("Simgeleri kilitle"),
            Some(t!("Dock'taki simgeler sürüklenince yer değiştirmez; yanlışlıkla bozulmaz.")),
            Control::Switch(|s| s.dock_lock_icons, |s, v| s.dock_lock_icons = v),
        ),
        e(
            "dock-corner-radius",
            "dock_corner_radius",
            General,
            dock,
            L::Square,
            t!("Köşe yuvarlaklığı"),
            Some(t!("Dock'un adalarının köşeleri.")),
            Control::Pick(|s| s.dock_corner_radius, |s, v| s.dock_corner_radius = v, radius_choices),
        ),
        e(
            "dock-preview-size",
            "dock_preview_size",
            General,
            dock,
            L::Maximize,
            t!("Önizleme boyutu"),
            Some(t!("Dock'taki bir uygulamanın üzerine gelince açılan pencere önizlemeleri.")),
            Control::Pick(|s| s.dock_preview_size, |s, v| s.dock_preview_size = v, preview_choices),
        ),
        e(
            "dock-scroll-volume",
            "dock_scroll_volume",
            General,
            dock,
            L::Volume1,
            t!("Simge üzerinde kaydırarak uygulamanın sesini ayarla"),
            Some(t!("Çalışan bir uygulamanın Dock simgesi üzerinde fare tekerleğini çevirmek yalnızca o uygulamanın sesini açar ya da kısar; düzey simgenin üzerinde kısa süre gösterilir. Henüz ses çalmamış bir uygulamada değişen bir şey olmaz.")),
            Control::Switch(|s| s.dock_scroll_volume, |s, v| s.dock_scroll_volume = v),
        ),
        e(
            "dock-scroll-volume-overall",
            "dock_scroll_volume_overall",
            General,
            dock,
            L::Volume2,
            t!("Simge üzerinde kaydırarak sistemin sesini ayarla"),
            Some(t!("Açıkken bir uygulamanın Dock simgesi üzerinde fare tekerleğini çevirmek o uygulamanın sesi yerine sistemin sesini açar ya da kısar; düzey simgenin üzerinde kısa süre gösterilir. Kapalıyken uygulamanın kendi sesi değişir.")),
            Control::Switch(|s| s.dock_scroll_volume_overall, |s, v| s.dock_scroll_volume_overall = v),
        ),
        e(
            "dock-switcher-hover-selects",
            "dock_switcher_hover_selects",
            General,
            dock,
            L::MousePointer,
            t!("Alt+Tab'da fare kartı seçsin"),
            Some(t!("Alt+Tab açıkken fareyle üzerine gelinen kart seçilir ve Alt bırakılınca o pencereye geçilir. Kapalıyken fare kartı yalnızca aydınlatır, seçim tuşlarda kalır.")),
            Control::Switch(|s| s.dock_switcher_hover_selects, |s, v| s.dock_switcher_hover_selects = v),
        ),
        // (issue 4712: Alt+` taken by the switcher kept it from a program's or another tool's own shortcut)
        e(
            "dock-switcher-leave-grave",
            "dock_switcher_leave_grave",
            General,
            dock,
            L::Keyboard,
            t!("Alt+` diğer programlara kalsın"),
            Some(t!("Açıkken Alt+` (Tab'ın üstündeki tuş) yalnızca öndeki uygulamanın pencerelerini gösteren değiştiriciyi açmaz: tuş öndeki programa ve diğer kısayollara gider. Alt+Tab değişmez.")),
            Control::Switch(|s| s.dock_switcher_leave_grave, |s, v| s.dock_switcher_leave_grave = v),
        ),
        e(
            "dock-switcher-glass",
            "dock_switcher_glass",
            General,
            dock,
            L::Layers,
            t!("Alt+Tab'da cam arka plan"),
            Some(t!("Açıkken Alt+Tab paneli sıvı camla açılır. Kapalıyken panel düz ve opak bir zeminle açılır: cam da yok, saydamlık da yok.")),
            Control::Switch(|s| s.dock_switcher_glass, |s, v| s.dock_switcher_glass = v),
        ),
        // (the name of the setting is still `dock_start_grow`: it was the Start panel's, and now every panel's)
        e(
            "dock-start-grow",
            "dock_start_grow",
            General,
            dock,
            L::Sparkles,
            t!("Paneller adalardan büyüyerek açılsın"),
            Some(t!("Başlat, denetim merkezi, takvim, bildirimler ve gizli simgeler paneli açılırken ilgili cam ada yukarı büyüyüp panele dönüşür, kapanırken adaya geri küçülür. Sağ adanın simgeleri, saati ve zili panelin alt satırı olarak yerinde kalır ve çalışır: açık panelin düğmesine basmak onu kapatır, satırdaki başka bir düğmeye basmak o panele geçirir (önceki küçülür, yenisi büyür). Kapalıyken paneller eskisi gibi adaların üstünde ayrı pencereler olarak açılır. Animasyonlar kapalıysa tek karede açılır.")),
            Control::Switch(|s| s.dock_start_grow, |s, v| s.dock_start_grow = v),
        ),
        // ---- SOL ADA
        e(
            "dock-own-start",
            "dock_own_start",
            Left,
            dock,
            L::Search,
            t!("rustyfiles Başlat menüsünü kullan"),
            Some(t!("Dock'taki logo ve arama alanı Windows'un Başlat menüsü yerine rustyfiles'ın kendi panelini açar. Kapalıyken Windows'un Başlat menüsü ve hızlı arama açılır.")),
            Control::Switch(|s| s.dock_own_start, |s, v| s.dock_own_start = v),
        ),
        e(
            "dock-start-left",
            "dock_start_left",
            Left,
            Needs::Capsule,
            L::MousePointerClick,
            t!("Start: left click"),
            Some(t!("What a click on the Start icon of the capsule opens.")),
            Control::Pick(|s| start_index(s.dock_start_left), |s, v| s.dock_start_left = start_at(v), start_opens_choices),
        ),
        e(
            "dock-start-middle",
            "dock_start_middle",
            Left,
            Needs::Capsule,
            L::Mouse,
            t!("Start: middle click"),
            Some(t!("What a press of the wheel on the Start icon of the capsule opens.")),
            Control::Pick(|s| start_index(s.dock_start_middle), |s, v| s.dock_start_middle = start_at(v), start_opens_choices),
        ),
        e(
            "dock-start-right",
            "dock_start_right",
            Left,
            Needs::Capsule,
            L::MousePointer,
            t!("Start: right click"),
            Some(t!("What a right click on the Start icon of the capsule opens.")),
            Control::Pick(|s| start_index(s.dock_start_right), |s, v| s.dock_start_right = start_at(v), start_opens_choices),
        ),
        e(
            "dock-start-key",
            "dock_start_key",
            Left,
            Needs::Capsule,
            L::Keyboard,
            t!("Start: Windows key"),
            Some(t!("Which Start menu the Windows key opens while the Dock is a capsule. For its own the Dock listens to the keyboard; for Windows' it does not.")),
            Control::Pick(|s| start_index(s.dock_start_key), |s, v| s.dock_start_key = start_at(v), start_key_choices),
        ),
        e(
            "dock-start-icon",
            "dock_start_icon",
            Left,
            dock,
            L::Image,
            t!("Başlat düğmesi simgesi"),
            Some(t!("Dock'taki Başlat düğmesi için özel bir resim seçin (PNG, SVG, ICO, JPG, WebP). Varsayılan 4 kareli logoya dönmek için sıfırlayın.")),
            Control::StartIcon(|s| s.dock_start_icon.as_str(), |s, v| s.dock_start_icon = v),
        ),
        e(
            "dock-start-main-only",
            "dock_start_main_only",
            Left,
            dock,
            L::Monitor,
            t!("Başlat yalnızca ana ekranda"),
            Some(t!("Her ekranda bir Dock varken Başlat düğmesi yalnızca ana ekranın Dock'unda durur ve Başlat her zaman orada açılır.")),
            Control::Switch(|s| s.dock_start_main_only, |s, v| s.dock_start_main_only = v),
        ),
        e(
            "dock-start-app-overview",
            "dock_start_app_overview",
            Left,
            dock,
            L::Search,
            t!("Başlat'ta sabitlenenleri ve tüm uygulamaları birlikte göster"),
            Some(t!("Tüm uygulamalar, önerilenler yerine sabitlenenlerin altında görünür.")),
            Control::Switch(|s| s.dock_start_app_overview, |s, v| s.dock_start_app_overview = v),
        ),
        e(
            "dock-start-recommended",
            "dock_start_recommended",
            Left,
            dock,
            L::Clock,
            t!("Başlat'ta önerilenler"),
            Some(t!("Başlat panelinde sabitlenmiş uygulamaların altında en son açtığınız belgeler (ne zaman açıldığıyla birlikte) görünür. Kapalıyken bölüm çizilmez ve sabitlenenler o yeri kullanır.")),
            Control::Switch(|s| s.dock_start_recommended, |s, v| s.dock_start_recommended = v),
        ),
        e(
            "dock-start-size",
            "dock_start_size",
            Left,
            dock,
            L::Maximize2,
            t!("Başlat'ın boyutu"),
            Some(t!("Başlat panelinin genişliği ve yüksekliği. Büyüdükçe yan yana ve alt alta daha çok sabitlenmiş uygulama sığar; ekranda yer yoksa panel ekrana sığdığı kadar yüksek olur.")),
            Control::Pick(|s| s.dock_start_size, |s, v| s.dock_start_size = v, start_size_choices),
        ),
        e(
            "dock-start-layout",
            "dock_start_layout",
            Left,
            dock,
            L::LayoutGrid,
            t!("Start layout"),
            Some(t!("Classic: a grid of pinned apps with the recent documents under it. Groups and blocks: your apps in groups you name and arrange, the categories beside them, and a search that never leaves this PC.")),
            Control::Pick(|s| u8::from(s.dock_start_layout == crate::settings::StartLayout::Blocks), |s, v| s.dock_start_layout = if v == 1 { crate::settings::StartLayout::Blocks } else { crate::settings::StartLayout::Classic }, start_layout_choices),
        ),
        e(
            "dock-start-place",
            "dock_start_place",
            Left,
            dock,
            L::MoveHorizontal,
            t!("Where Start opens"),
            Some(t!("For the layout of groups and blocks: beside the Start icon of the capsule, or in the middle of the screen's edge the Dock is on.")),
            Control::Pick(|s| u8::from(s.dock_start_place == crate::settings::StartPlace::Middle), |s, v| s.dock_start_place = if v == 1 { crate::settings::StartPlace::Middle } else { crate::settings::StartPlace::Icon }, start_place_choices),
        ),
        // (issue 3196: only Restart and Shut down ask for confirmation)
        e(
            "dock-power-skip-confirmation",
            "dock_power_skip_confirmation",
            Left,
            dock,
            L::Power,
            t!("Yeniden başlat ve kapat sormadan çalışsın"),
            Some(t!("Başlat panelinin ya da Dock menüsünün güç menüsünde Yeniden başlat ya da Kapat seçilince onay adımı atlanır")),
            Control::Switch(|s| s.dock_power_skip_confirmation, |s, v| s.dock_power_skip_confirmation = v),
        ),
        e(
            "dock-search",
            "dock_search",
            Left,
            dock,
            L::Search,
            t!("Arama"),
            Some(t!("Sol adadaki arama: bir kutu, yalnızca simgesi ya da hiç. Logo Başlat'ı yine açar.")),
            Control::Search(|s| s.dock_search, |s, v| s.dock_search = v),
        ),
        e(
            "dock-search-hyper",
            "dock_search_hypersearch",
            Left,
            dock,
            L::Search,
            t!("Arama HyperSearch'ü açar"),
            Some(t!("Dock'taki arama kutusuna ya da simgesine tıklamak Başlat yerine HyperSearch'ü açar. Logo Başlat'ı yine açar.")),
            Control::Switch(|s| s.dock_search_hypersearch, |s, v| s.dock_search_hypersearch = v),
        ),
        e(
            "dock-win-search",
            "dock_win_search",
            Left,
            dock,
            L::Search,
            t!("Win+S and Win+Q open the dock's search"),
            Some(t!("The keys open the dock's search, as a click on it does, instead of Windows' search. Works while the Windows key opens rustyfiles' Start.")),
            Control::Switch(|s| s.dock_win_search, |s, v| s.dock_win_search = v),
        ),
        e("dock-city-edit", "dock_weather_city", Left, dock, L::MapPin, t!("Hava durumu şehri"), None, Control::City(|s| s.dock_weather_city.as_str(), |s, v| s.dock_weather_city = v)),
        // ---- ORTA ADA
        e(
            "dock-hyperisland",
            "dock_hyperisland",
            Middle,
            dock,
            L::Sparkles,
            t!("HyperIsland (deneysel)"),
            Some(t!("Ses, parlaklık, kulaklık, şarj, klavye dili ya da bir USB sürücü değişince orta ada yukarı doğru büyüyüp bunu kısa bir süre gösterir. Tıklayınca ayrıntılar açılır, çift tıklayınca ötekilere geçer.")),
            Control::Switch(|s| s.dock_hyperisland, |s, v| s.dock_hyperisland = v),
        ),
        e(
            "dock-hyperisland-lock-keys",
            "dock_hyperisland_lock_keys",
            Middle,
            Needs::HyperIsland,
            L::Lock,
            t!("HyperIsland'da kilit tuşları"),
            Some(t!("Caps Lock, Num Lock ya da Scroll Lock tuşuna basınca HyperIsland kilidin açık mı kapalı mı olduğunu kısa bir süre gösterir.")),
            Control::Switch(|s| s.dock_hyperisland_lock_keys, |s, v| s.dock_hyperisland_lock_keys = v),
        ),
        e(
            "dock-hover-previews",
            "dock_hover_previews",
            Middle,
            dock,
            L::AppWindow,
            t!("Simge üzerinde pencere önizlemesi"),
            Some(t!("Dock'taki çalışan bir uygulamanın simgesinde fareyi bir an bekletince, o uygulamanın pencereleri canlı küçük resimlerle üstte görünür: pencereye tıklayınca öne gelir, x pencereyi kapatmasını ister.")),
            Control::Switch(|s| s.dock_hover_previews, |s, v| s.dock_hover_previews = v),
        ),
        e(
            "dock-preview-middle-close",
            "dock_preview_middle_close",
            Middle,
            dock,
            L::X,
            t!("Önizlemede orta tıkla pencereyi kapat"),
            Some(t!("Pencere önizlemesinde bir pencerenin üzerine farenin orta tuşuyla (tekerlek) tıklamak, Windows görev çubuğundaki gibi o pencereyi kapatmasını ister.")),
            Control::Switch(|s| s.dock_preview_middle_close, |s, v| s.dock_preview_middle_close = v),
        ),
        e(
            "dock-app-menu",
            "dock_app_menu",
            Middle,
            dock,
            L::Pin,
            t!("Simge sağ tık menüsü"),
            Some(t!("Dock'taki bir uygulamanın simgesine sağ tıklayınca rustyfiles'ın kendi menüsü açılır: uygulamanın adı, Dock'a sabitle / Dock'tan kaldır ve pencereleri kapat. Dock'un sabitleme listesi kendisinindir; Windows'un görev çubuğu sabitlerine yazılmaz.")),
            Control::Switch(|s| s.dock_app_menu, |s, v| s.dock_app_menu = v),
        ),
        e(
            "dock-thin-maximized",
            "dock_thin_when_maximized",
            Middle,
            dock,
            L::PanelBottom,
            t!("Pencere büyütüldüğünde dock'u incelt"),
            Some(t!("Ekranda büyütülmüş bir pencere varken orta ada yan adalar kadar inceleşir ve pencere o kadar yer kazanır; fareyi yaklaştırınca eski boyutuna döner.")),
            Control::Switch(|s| s.dock_thin_when_maximized, |s, v| s.dock_thin_when_maximized = v),
        ),
        e(
            "dock-middle-low",
            "dock_middle_low",
            Middle,
            dock,
            L::PanelBottom,
            t!("Orta ada yan adalar kadar alçak olsun"),
            Some(t!("Orta ada her zaman sol ve sağ ada kadar alçak çizilir ve fare üzerine gelince büyümez; Dock'un ayırdığı yer de incelir. Simge büyütme ayarı etkilenmez.")),
            Control::Switch(|s| s.dock_middle_low, |s, v| s.dock_middle_low = v),
        ),
        e(
            "dock-keep-thin-hover",
            "dock_keep_thin_on_hover",
            Middle,
            dock,
            L::PanelBottom,
            t!("İşaretçi üzerindeyken ince kalsın"),
            Some(t!("Açıkken, büyütülmüş bir pencere varken fare orta adaya gelse bile dock tam yüksekliğe dönmez. Simge büyütme ayarı etkilenmez.")),
            Control::Switch(|s| s.dock_keep_thin_on_hover, |s, v| s.dock_keep_thin_on_hover = v),
        ),
        e(
            "dock-compact-when-thin",
            "dock_compact_when_thin",
            Middle,
            dock,
            L::PanelBottom,
            t!("Pencere büyütüldüğünde ince Dock'u daralt"),
            Some(t!("Dock inceleşirken simgeler arasındaki boşluğu koruyarak orta adayı yatay olarak daraltır.")),
            Control::Switch(|s| s.dock_compact_when_thin, |s, v| s.dock_compact_when_thin = v),
        ),
        e(
            "dock-window-titles",
            "dock_window_titles",
            Middle,
            dock,
            L::Type,
            t!("Tek çubukta pencere başlıklarını göster"),
            Some(t!("Tek çubuk tarzında, Dock alttayken çalışan her uygulama simgesiyle ve penceresinin başlığıyla bir düğme olur; çubuk ince kalır ve simgeler büyümez.")),
            Control::Switch(|s| s.dock_window_titles, |s, v| s.dock_window_titles = v),
        ),
        e(
            "dock-window-title-size",
            "dock_window_title_size",
            Middle,
            dock,
            L::CaseSensitive,
            t!("Pencere başlıklarının yazı boyutu"),
            Some(t!("Tek çubuktaki pencere başlıklarının yazı boyutu. Düğme aynı genişlikte kalır; büyük yazıda başlığın daha azı görünür.")),
            Control::Pick(|s| s.dock_window_title_size, |s, v| s.dock_window_title_size = v, window_title_size_choices),
        ),
        e(
            "dock-apps-where",
            "dock_apps_where",
            Middle,
            dock,
            L::AppWindow,
            t!("Uygulamalar hangi ekranda görünsün"),
            Some(t!("Her ekranda hepsi: her dock sabitlenmiş uygulamaları ve çalışan tüm uygulamaları gösterir. Pencerenin olduğu ekranda: sabitlenmiş uygulamalar her dock'ta durur; sabitlenmemiş çalışan bir uygulama yalnızca penceresinin olduğu ekranın dock'unda görünür, sabitlenmiş bir uygulamanın çalışıyor işareti de yalnızca orada olur. Bir pencere başka ekrana taşınınca uygulaması, görev listesinin bir sonraki değişiminde onunla gider. Yalnızca birden çok ekranda ve \"Dock'u her ekranda göster\" açıkken bir şey değiştirir.")),
            Control::AppsWhere(|s| s.dock_apps_where, |s, v| s.dock_apps_where = v),
        ),
        e(
            "dock-pins-main-only",
            "dock_pins_main_only",
            Middle,
            dock,
            L::Pin,
            t!("Sabit uygulamalar yalnızca ana ekranda"),
            Some(t!("Her ekranda bir Dock varken sabitlenmiş ama o ekranda çalışmayan uygulamalar yalnızca ana ekranın Dock'unda durur; diğer ekranlardaki Dock'lar yalnızca çalışan uygulamaları gösterir.")),
            Control::Switch(|s| s.dock_pins_main_only, |s, v| s.dock_pins_main_only = v),
        ),
        e(
            "dock-hide-recycle-bin",
            "dock_hide_recycle_bin",
            Middle,
            dock,
            L::Trash,
            t!("Geri Dönüşüm Kutusu'nu gizle"),
            Some(t!("Orta adanın sonundaki Geri Dönüşüm Kutusu simgesi gösterilmez.")),
            Control::Switch(|s| s.dock_hide_recycle_bin, |s, v| s.dock_hide_recycle_bin = v),
        ),
        e(
            "dock-hide-downloads",
            "dock_hide_downloads",
            Middle,
            dock,
            L::FolderDown,
            t!("İndirilenler'i gizle"),
            Some(t!("Orta adanın sonundaki İndirilenler simgesi gösterilmez.")),
            Control::Switch(|s| s.dock_hide_downloads, |s, v| s.dock_hide_downloads = v),
        ),
        e(
            "dock-show-task-manager",
            "dock_show_task_manager",
            Middle,
            dock,
            L::Activity,
            t!("Görev Yöneticisi'ni dock'ta göster"),
            Some(t!("Orta adanın sonuna bir Görev Yöneticisi simgesi eklenir.")),
            Control::Switch(|s| s.dock_show_task_manager, |s, v| s.dock_show_task_manager = v),
        ),
        e(
            "dock-widget-music",
            "dock_widget_music",
            Middle,
            dock,
            L::Music,
            super::dock::widgets::name(rf_win::dock::widget::WidgetKind::Music),
            Some(t!("What plays, with its cover and its buttons, among the icons. Drag any widget along the Dock to its place; a right click on it changes its look.")),
            Control::Pick(|s| widget_index(s.dock_widget_music), |s, v| s.dock_widget_music = widget_at(v), widget_choices),
        ),
        e(
            "dock-widget-clock",
            "dock_widget_clock",
            Middle,
            dock,
            L::Clock,
            super::dock::widgets::name(rf_win::dock::widget::WidgetKind::Clock),
            Some(t!("The time and the date, and the weather of the city or the position chosen for the left island. A click opens the calendar.")),
            Control::Pick(|s| widget_index(s.dock_widget_clock), |s, v| s.dock_widget_clock = widget_at(v), widget_choices),
        ),
        e(
            "dock-widget-load",
            "dock_widget_load",
            Middle,
            dock,
            L::Gauge,
            super::dock::widgets::name(rf_win::dock::widget::WidgetKind::Load),
            Some(t!("Processor, memory and graphics card, and in the card also the disks and the network: what they move each second, with a bar for how busy they are. Nothing is measured while the Dock is hidden.")),
            Control::Pick(|s| widget_index(s.dock_widget_load), |s, v| s.dock_widget_load = widget_at(v), widget_choices),
        ),
        e(
            "dock-widget-claude",
            "dock_widget_claude",
            Middle,
            dock,
            L::Sparkles,
            super::dock::widgets::name(rf_win::dock::widget::WidgetKind::Claude),
            Some(t!("How much is left of the plan's five hours and of its week. Read from the history the Claude app keeps on this PC, with no sign-in; it is as new as that history.")),
            Control::Pick(|s| widget_index(s.dock_widget_claude), |s, v| s.dock_widget_claude = widget_at(v), widget_choices),
        ),
        e(
            "dock-widget-github",
            "dock_widget_github",
            Middle,
            dock,
            L::LayoutGrid,
            super::dock::widgets::name(rf_win::dock::widget::WidgetKind::GitHub),
            Some(t!("Today's contributions and the last weeks' squares, from the public profile of the user name below. It asks github.com twice an hour.")),
            Control::Pick(|s| widget_index(s.dock_widget_github), |s, v| s.dock_widget_github = widget_at(v), widget_choices),
        ),
        e(
            "dock-github-user",
            "dock_github_user",
            Middle,
            dock,
            L::User,
            t!("GitHub user name"),
            Some(t!("Only the public contributions of this name are read. Empty: nothing is asked.")),
            Control::Apps(|s| s.dock_github_user.as_str(), |s, v| s.dock_github_user = v),
        ),
        e(
            "dock-running-divider",
            "dock_running_divider",
            Middle,
            dock,
            L::Columns2,
            t!("Sabitlenenlerle çalışanlar arasında ayırıcı"),
            Some(t!("Sabitlenmiş uygulamalarla sabitlenmemiş çalışan uygulamalar arasına bir çizgi konur.")),
            Control::Switch(|s| s.dock_running_divider, |s, v| s.dock_running_divider = v),
        ),
        e(
            "dock-recent-apps",
            "dock_recent_apps",
            Middle,
            dock,
            L::Clock,
            t!("Son kullanılan uygulamalar"),
            Some(t!("Son kullanılıp kapatılan en çok üç uygulama, çalışan uygulamalardan sonra kendi çizgisinin ardında durur; bir tıkla yeniden açılır. Sabitlenmiş ya da çalışan uygulamalar burada tekrarlanmaz. Hangi uygulamaların çalıştığı yalnızca bu bilgisayarda, bu anahtar açıkken tutulur.")),
            Control::Switch(|s| s.dock_recent_apps, |s, v| s.dock_recent_apps = v),
        ),
        e(
            "dock-app-badges",
            "dock_app_badges",
            Middle,
            dock,
            L::Bell,
            t!("Show the badges apps put on their taskbar buttons"),
            Some(t!("A chat's unread count, for example, shows on its icon in the dock. Needs the tray icons; an app that was already running shows its badge after it is restarted.")),
            Control::Switch(|s| s.dock_app_badges, |s, v| s.dock_app_badges = v),
        ),
        e(
            "dock-attention-bounce",
            "dock_attention_bounce",
            Middle,
            dock,
            L::Bell,
            t!("Dikkat isteyen uygulamanın simgesi zıplasın"),
            Some(t!("Bir pencere yanıp söndüğünde (örneğin yeni bir mesajda) uygulamasının simgesi, ona geçene kadar en çok on saniye Dock'ta zıplar. Animasyonlar açık olmalı.")),
            Control::Switch(|s| s.dock_attention_bounce, |s, v| s.dock_attention_bounce = v),
        ),
        e(
            "dock-ignored-apps",
            "dock_ignored_apps",
            Middle,
            dock,
            L::EyeOff,
            // (the line under the title shows the list, and none while it is empty: the example is in the title)
            t!("Dock'ta gösterilmeyecek uygulamalar (örneğin chrome.exe, Spotify)"),
            None,
            Control::Apps(|s| s.dock_ignored_apps.as_str(), |s, v| s.dock_ignored_apps = v),
        ),
        // ---- ALERTS WITHOUT THE DOCK
        e(
            "flyouts-enabled",
            "flyouts_enabled",
            Alerts,
            Needs::DockOff,
            L::Bell,
            t!("Alerts beside Windows' taskbar"),
            Some(t!("The volume, the music, the brightness, airplane mode and the lock keys show in a small capsule next to Windows' own taskbar, and Windows 10's volume box is put away. For use without the Dock, which has HyperIsland.")),
            Control::Switch(|s| s.flyouts_enabled, |s, v| s.flyouts_enabled = v),
        ),
        e(
            "flyouts-volume",
            "flyouts_volume",
            Alerts,
            Needs::Flyouts,
            L::Volume2,
            t!("Volume in the alerts"),
            Some(t!("The volume keys show the level, and whether the sound is muted.")),
            Control::Switch(|s| s.flyouts_volume, |s, v| s.flyouts_volume = v),
        ),
        e(
            "flyouts-media",
            "flyouts_media",
            Alerts,
            Needs::Flyouts,
            L::Music,
            t!("Music in the alerts"),
            Some(t!("A media key shows the track with its cover; a click opens the player with its buttons.")),
            Control::Switch(|s| s.flyouts_media, |s, v| s.flyouts_media = v),
        ),
        e(
            "flyouts-brightness",
            "flyouts_brightness",
            Alerts,
            Needs::Flyouts,
            L::Sun,
            t!("Brightness in the alerts"),
            Some(t!("A laptop's or a tablet's own screen: its brightness keys show the level.")),
            Control::Switch(|s| s.flyouts_brightness, |s, v| s.flyouts_brightness = v),
        ),
        e(
            "flyouts-airplane",
            "flyouts_airplane",
            Alerts,
            Needs::Flyouts,
            L::Plane,
            t!("Airplane mode in the alerts"),
            Some(t!("Says whether airplane mode went on or off.")),
            Control::Switch(|s| s.flyouts_airplane, |s, v| s.flyouts_airplane = v),
        ),
        e(
            "flyouts-lock-keys",
            "flyouts_lock_keys",
            Alerts,
            Needs::Flyouts,
            L::Lock,
            t!("Lock keys in the alerts"),
            Some(t!("Caps Lock, Num Lock and Scroll Lock say whether they are on when pressed.")),
            Control::Switch(|s| s.flyouts_lock_keys, |s, v| s.flyouts_lock_keys = v),
        ),
        e(
            "flyouts-insert",
            "flyouts_insert",
            Alerts,
            Needs::Flyouts,
            L::Keyboard,
            t!("Insert key in the alerts"),
            Some(t!("Says whether Insert was switched on or off. Each program decides for itself whether it overwrites.")),
            Control::Switch(|s| s.flyouts_insert, |s, v| s.flyouts_insert = v),
        ),
        e(
            "flyouts-place",
            "flyouts_place",
            Alerts,
            Needs::Flyouts,
            L::LayoutGrid,
            t!("Where the alerts stand"),
            Some(t!("At an edge of the screen, never over Windows' taskbar.")),
            Control::Pick(|s| crate::settings::FlyoutsPlace::ALL.iter().position(|p| *p == s.flyouts_place).unwrap_or(0) as u8, |s, v| s.flyouts_place = crate::settings::FlyoutsPlace::ALL.get(v as usize).copied().unwrap_or_default(), flyouts_place_choices),
        ),
        e(
            "flyouts-monitor",
            "flyouts_monitor",
            Alerts,
            Needs::Flyouts,
            L::Monitor,
            t!("Screen of the alerts"),
            Some(t!("The screen with the window in front, or always the main screen.")),
            Control::Pick(|s| u8::from(s.flyouts_monitor == crate::settings::FlyoutsMonitor::Main), |s, v| s.flyouts_monitor = if v == 1 { crate::settings::FlyoutsMonitor::Main } else { crate::settings::FlyoutsMonitor::Active }, flyouts_monitor_choices),
        ),
        e(
            "flyouts-stay",
            "flyouts_stay",
            Alerts,
            Needs::Flyouts,
            L::Clock,
            t!("How long an alert stays"),
            Some(t!("Automatic: a second and a half for a key, three seconds for the rest.")),
            Control::Pick(|s| s.flyouts_stay, |s, v| s.flyouts_stay = v, flyouts_stay_choices),
        ),
        e(
            "flyouts-opacity",
            "flyouts_opacity",
            Alerts,
            Needs::Flyouts,
            L::Layers,
            t!("Background of the alerts"),
            Some(t!("Glass lets the screen behind show through; the others are more and more solid.")),
            Control::Pick(|s| s.flyouts_opacity, |s, v| s.flyouts_opacity = v, flyouts_opacity_choices),
        ),
        // ---- WINDOWS' TASKBAR
        e(
            "taskbar-look",
            "taskbar_look",
            Taskbar,
            Needs::DockOff,
            L::PanelBottom,
            t!("Shape of Windows' taskbar"),
            Some(t!("Gives Windows' own taskbar rounded corners, margins and pieces, and puts its buttons in the middle. It works on every screen and only when something on the bar changes. For use without the Dock, and not together with RoundedTB or TaskbarX.")),
            Control::Switch(|s| s.taskbar_look, |s, v| s.taskbar_look = v),
        ),
        e(
            "taskbar-radius",
            "taskbar_radius",
            Taskbar,
            Needs::Taskbar,
            L::Square,
            t!("Corner radius of the taskbar"),
            Some(t!("How round the corners are.")),
            Control::Pick(|s| s.taskbar_radius, |s, v| s.taskbar_radius = v, taskbar_px_choices),
        ),
        e(
            "taskbar-margin-ends",
            "taskbar_margin_ends",
            Taskbar,
            Needs::Taskbar,
            L::MoveHorizontal,
            t!("Room at the ends of the taskbar"),
            Some(t!("The room left free on the left and on the right.")),
            Control::Pick(|s| s.taskbar_margin_ends, |s, v| s.taskbar_margin_ends = v, taskbar_px_choices),
        ),
        e(
            "taskbar-margin-edge",
            "taskbar_margin_edge",
            Taskbar,
            Needs::Taskbar,
            L::MoveVertical,
            t!("Room at the edge of the screen"),
            Some(t!("The room left free between the taskbar and the edge of the screen.")),
            Control::Pick(|s| s.taskbar_margin_edge, |s, v| s.taskbar_margin_edge = v, taskbar_px_choices),
        ),
        e(
            "taskbar-margin-inner",
            "taskbar_margin_inner",
            Taskbar,
            Needs::Taskbar,
            L::MoveVertical,
            t!("Room on the desktop's side"),
            Some(t!("The room left free between the taskbar and the windows.")),
            Control::Pick(|s| s.taskbar_margin_inner, |s, v| s.taskbar_margin_inner = v, taskbar_px_choices),
        ),
        e(
            "taskbar-split",
            "taskbar_split",
            Taskbar,
            Needs::Taskbar,
            L::LayoutGrid,
            t!("Taskbar in pieces"),
            Some(t!("The bar is cut into pieces that are as wide as what is on them: the programs on one, the clock and its icons on another.")),
            Control::Switch(|s| s.taskbar_split, |s, v| s.taskbar_split = v),
        ),
        e(
            "taskbar-tray-hover",
            "taskbar_tray_hover",
            Taskbar,
            Needs::TaskbarSplit,
            L::Clock,
            t!("Clock only under the pointer"),
            Some(t!("The piece with the clock and its icons shows only while the pointer is on its place.")),
            Control::Switch(|s| s.taskbar_tray_hover, |s, v| s.taskbar_tray_hover = v),
        ),
        e(
            "taskbar-fill-maximized",
            "taskbar_fill_maximized",
            Taskbar,
            Needs::Taskbar,
            L::Maximize,
            t!("Whole taskbar with a maximised window"),
            Some(t!("While a window is maximised on its screen the taskbar is whole again, so that nothing shows through at its corners.")),
            Control::Switch(|s| s.taskbar_fill_maximized, |s, v| s.taskbar_fill_maximized = v),
        ),
        e(
            "taskbar-fill-switching",
            "taskbar_fill_switching",
            Taskbar,
            Needs::Taskbar,
            L::Layers,
            t!("Whole taskbar during Alt+Tab"),
            Some(t!("While you choose a window with Alt+Tab the taskbar is whole.")),
            Control::Switch(|s| s.taskbar_fill_switching, |s, v| s.taskbar_fill_switching = v),
        ),
        e(
            "taskbar-center",
            "taskbar_center",
            Taskbar,
            Needs::Taskbar,
            L::AppWindow,
            t!("Programs in the middle of the taskbar"),
            Some(t!("The buttons of the programs stand in the middle of the screen, and follow as programs open and close.")),
            Control::Switch(|s| s.taskbar_center, |s, v| s.taskbar_center = v),
        ),
        e(
            "taskbar-clear",
            "taskbar_clear",
            Taskbar,
            Needs::Taskbar,
            L::Palette,
            t!("Background of the taskbar"),
            Some(t!("Clear lets the desktop show through, as TranslucentTB does; the others darken it a little. On Windows 10.")),
            Control::Pick(|s| s.taskbar_clear, |s, v| s.taskbar_clear = v, taskbar_clear_choices),
        ),
        e(
            "taskbar-clock-only",
            "taskbar_clock_only",
            Taskbar,
            Needs::Taskbar,
            L::Clock,
            t!("Only the clock on the taskbar"),
            Some(t!("Start, the search and the buttons of the programs are put away; the clock and the notification icons stay. The Start menu still opens with the Windows key and from the Dock.")),
            Control::Switch(|s| s.taskbar_clock_only, |s, v| s.taskbar_clock_only = v),
        ),
        // ---- SAĞ ADA
        e(
            "dock-own-cc",
            "dock_own_control_centre",
            Right,
            dock,
            L::Volume2,
            t!("rustyfiles denetim merkezini kullan"),
            Some(t!("Dock'taki ağ ve ses simgeleri Windows'un hızlı ayarları yerine rustyfiles'ın panelini açar: ses, ağ, Bluetooth, şimdi çalan, parlaklık. Kapalıyken Windows'un hızlı ayarları açılır.")),
            Control::Switch(|s| s.dock_own_control_centre, |s, v| s.dock_own_control_centre = v),
        ),
        e(
            "dock-monitor-brightness",
            "dock_monitor_brightness",
            Right,
            dock,
            L::Sun,
            t!("Harici monitörlerin parlaklığı"),
            Some(t!("Denetim merkezinde her harici monitör için bir parlaklık kaydırıcısı gösterir. Panel açılınca bir monitör kararıyor ya da bağlantısı kopup geliyorsa bunu kapatın.")),
            Control::Switch(|s| s.dock_monitor_brightness, |s, v| s.dock_monitor_brightness = v),
        ),
        e(
            "dock-volume-preview-sound",
            "dock_volume_preview_sound",
            Right,
            dock,
            L::Volume1,
            t!("Ses değişince örnek ses çal"),
            Some(t!("Denetim merkezinde ses düzeyi değiştirilince Windows'un varsayılan uyarı sesi yeni düzeyde bir kez çalar.")),
            Control::Switch(|s| s.dock_volume_preview_sound, |s, v| s.dock_volume_preview_sound = v),
        ),
        e(
            "dock-volume-mixer",
            "dock_volume_mixer",
            Right,
            dock,
            L::AppWindow,
            t!("Ses simgesi uygulama seslerini açsın"),
            Some(t!("Dock'taki ses simgesine tıklayınca denetim merkezi uygulama sesleri açık gelir: her çıkış aygıtı kendi ses düzeyiyle, altında o aygıtta çalan uygulamalar simgeleri ve kendi düzeyleriyle. Simgenin üstünde fare tekerleği yine sistemin sesini değiştirir. Yalnızca rustyfiles denetim merkezi kullanılırken.")),
            Control::Switch(|s| s.dock_volume_mixer, |s, v| s.dock_volume_mixer = v),
        ),
        e(
            "dock-volume-right-click-menu",
            "dock_volume_right_click_menu",
            Right,
            dock,
            L::MousePointer,
            t!("Ses simgesine sağ tık menüyü açsın"),
            Some(t!("Dock'taki ses simgesine sağ tıklayınca ağ simgesindeki gibi bir menü açılır: ses ayarları, ses düzeyi karıştırıcısı, bu simgeyi gizle, dock ayarları. Kapalıyken sağ tık çıkış aygıtlarını hemen açar. Sol tık iki durumda da aynıdır.")),
            Control::Switch(|s| s.dock_volume_right_click_menu, |s, v| s.dock_volume_right_click_menu = v),
        ),
        e(
            "dock-own-cal",
            "dock_own_calendar",
            Right,
            dock,
            L::Calendar,
            t!("rustyfiles takvimini kullan"),
            Some(t!("Dock'taki saate tıklayınca Windows'un takvimi yerine rustyfiles'ın paneli açılır: ay, hafta numarasız gün tablosu, saniyeli saat. Kapalıyken Windows'un bildirim merkezi ve takvimi açılır.")),
            Control::Switch(|s| s.dock_own_calendar, |s, v| s.dock_own_calendar = v),
        ),
        e(
            "dock-calendar-url",
            "dock_calendar_url",
            Right,
            dock,
            L::CalendarDays,
            t!("Takvim adresleri (iCal)"),
            None,
            Control::Calendar(|s| s.dock_calendar_url.as_str(), |s, v| s.dock_calendar_url = v),
        ),
        e(
            "dock-own-notif",
            "dock_own_notifications",
            Right,
            dock,
            L::Bell,
            t!("rustyfiles bildirim panelini kullan"),
            Some(t!("Dock'taki zile tıklayınca Windows'un bildirim merkezi yerine rustyfiles'ın paneli açılır: diğer uygulamaların bildirimleri uygulamaya göre gruplanır, zilde bildirim varken vurgu renginde bir rozet ve bildirim sayısı görünür. Kapalıyken Windows'un bildirim merkezi açılır.")),
            Control::Switch(|s| s.dock_own_notifications, |s, v| s.dock_own_notifications = v),
        ),
        e(
            "dock-battery-level",
            "dock_battery_level",
            Right,
            dock,
            L::BatteryMedium,
            t!("Pil seviyesini göster"),
            Some(t!("Pil düğmesi simgesinin altında yüzdeyi yazar; şarj olurken yeşil, pil azalınca turuncu, çok azalınca kırmızı olur. Yalnızca pili olan bilgisayarlarda görünür.")),
            Control::Switch(|s| s.dock_battery_level, |s, v| s.dock_battery_level = v),
        ),
        e(
            "dock-battery-block",
            "dock_battery_block",
            Right,
            dock,
            L::BatteryFull,
            t!("Battery as a filled block"),
            Some(t!("The battery button is a rounded block filled as far as the level, with the number in it and a bolt while charging, an exclamation mark when it is nearly empty, a leaf with battery saver. Only on computers with a battery.")),
            Control::Switch(|s| s.dock_battery_block, |s, v| s.dock_battery_block = v),
        ),
        e(
            "dock-clock-seconds",
            "dock_clock_seconds",
            Right,
            dock,
            L::Clock,
            t!("Saatte saniyeleri göster"),
            Some(t!("Dock'un saati saniyeleri de gösterir; saat o zaman dakikada bir değil, saniyede bir yeniden çizilir.")),
            Control::Switch(|s| s.dock_clock_seconds, |s, v| s.dock_clock_seconds = v),
        ),
        e(
            "dock-clock-hide-date",
            "dock_clock_hide_date",
            Right,
            dock,
            L::Clock,
            t!("Saatin altında tarihi gösterme"),
            Some(t!("Dock'un saati tek satırdır, yalnızca saat. Tarih, saatin üzerine gelince ve takvimde görünür.")),
            Control::Switch(|s| s.dock_clock_hide_date, |s, v| s.dock_clock_hide_date = v),
        ),
        e(
            "dock-language-hint",
            "dock_language_hint",
            Right,
            dock,
            L::Languages,
            t!("Dil değişince göster"),
            Some(t!("Klavye dili değişince (Win+Boşluk, Alt+Shift ya da başka bir yolla) yeni dilin kısa adı bir anlığına yazı imlecinin yanında, imleç bulunamazsa fare işaretçisinin yanında görünür.")),
            Control::Switch(|s| s.dock_language_hint, |s, v| s.dock_language_hint = v),
        ),
    ]
}

/// The entries of each section, in the order of the page; a section with no entry is not listed.
pub(crate) fn grouped(all: &[Entry]) -> Vec<(Section, Vec<Entry>)> {
    Section::ALL
        .iter()
        .map(|&sec| (sec, all.iter().copied().filter(|e| e.section == sec).collect::<Vec<_>>()))
        .filter(|(_, v)| !v.is_empty())
        .collect()
}

/// The text under the weather city: the city, or what happens without one.
pub(crate) fn city_line(city: &str) -> String {
    let city = city.trim();
    if city.is_empty() { t!("Ayarlanmadı: hava durumu gösterilmez").to_string() } else { city.to_string() }
}

// ---------------------------------------------------------------- the page

/// Effective opacity shown on the slider when `dock_opacity` has not been customized yet:
/// solid mode stays 100% opaque, glass mode stays at the 50% midpoint matching shipped HyperGlass tint.
fn displayed_opacity_of(s: &Settings, opacity: Option<u8>) -> u8 {
    opacity.map_or_else(|| if s.dock_opaque || s.dock_performance { 100 } else { 50 }, |v| v.min(100))
}

fn displayed_opacity(s: &Settings) -> u8 {
    displayed_opacity_of(s, s.dock_opacity)
}

pub(crate) fn opacity_slider(p: &Palette, s: &Settings, cx: &mut App) -> AnyElement {
    /// Slider ID (0..=4 are HyperGlass, 5 is `dock_size`, 6 is `dock_side_size`).
    const DOCK_OPACITY_SLIDER_ID: usize = 7;
    let val = displayed_opacity(s);
    let spec = SliderSpec {
        id: DOCK_OPACITY_SLIDER_ID,
        max: 100,
        big: 10,
        get: std::rc::Rc::new(|cx| displayed_opacity(cx.global::<Settings>())),
        apply: std::rc::Rc::new(|v, cx| {
            let v = v.min(100);
            if cx.global::<Settings>().dock_opacity != Some(v) {
                settings::update_live(cx, |s| s.dock_opacity = Some(v));
            }
        }),
        release: None,
    };
    let slider = slider_for(spec, p, val, hg_focus(cx, DOCK_OPACITY_SLIDER_ID), slider_dragged(cx, DOCK_OPACITY_SLIDER_ID));
    h_flex()
        .gap_3()
        .items_center()
        .child(slider)
        .child(div().w(px(44.)).flex_shrink_0().text_right().text_sm().text_color(p.text_secondary).child(format!("{val}%")))
        .child(button("dock-opacity-reset", p, t!("Sıfırla"), |_, cx| {
            if cx.global::<Settings>().dock_opacity.is_some() {
                settings::update(cx, |s| s.dock_opacity = None);
            }
        }))
        .into_any_element()
}

/// The gap the thin Dock has: its own, or what comes of its other settings (the icons shrink where they stand, or close up).
fn displayed_thin_gap(s: &Settings) -> u8 {
    s.dock_thin_icon_gap.unwrap_or_else(|| {
        let closes_up = s.dock_compact_when_thin || s.dock_middle_low;
        s.dock_icon_gap + if closes_up { 0 } else { s.dock_icon_size.saturating_sub(s.dock_thin_icon_size) }
    })
}

/// The first id of the sliders of [`Control::Steps`] (the page's others and the other pages' end well before it).
const STEPS_SLIDER_ID: usize = 40;

/// The sliders of the page's numbers, each with the field it is for (built by the caller, like the size row's).
pub(crate) fn steps_sliders(p: &Palette, s: &Settings, cx: &mut App) -> Vec<(&'static str, AnyElement)> {
    let mut out = Vec::new();
    for e in entries() {
        let Control::Steps(get, set, (lo, hi)) = e.control else { continue };
        let id = STEPS_SLIDER_ID + out.len();
        let val = get(s).clamp(lo, hi);
        let spec = SliderSpec {
            id,
            max: hi - lo,
            big: 5,
            get: std::rc::Rc::new(move |cx| get(cx.global::<Settings>()).clamp(lo, hi) - lo),
            apply: std::rc::Rc::new(move |v, cx| {
                let v = lo + v.min(hi - lo);
                if get(cx.global::<Settings>()) != v {
                    settings::update_live(cx, move |s| set(s, Some(v)));
                }
            }),
            release: None,
        };
        let slider = slider_for(spec, p, val - lo, hg_focus(cx, id), slider_dragged(cx, id));
        out.push((
            e.field,
            h_flex()
                .gap_3()
                .items_center()
                .child(slider)
                .child(div().w(px(44.)).flex_shrink_0().text_right().text_sm().text_color(p.text_secondary).child(format!("{val} px")))
                .child(button(gpui::ElementId::from(("dock-steps-reset", id)), p, t!("Sıfırla"), move |_, cx| settings::update(cx, move |s| set(s, None))))
                .into_any_element(),
        ));
    }
    out
}

/// The page: the intro, then the sections. A control that needs the dock is drawn dimmed and inert, with a line that says why;
/// it is never left out, so it is found by the search and the user sees where it is. `size_slider` is the size row's slider, built by
/// the caller (it needs the app's focus handles); without one the row shows the value.
pub(crate) fn page(p: &Palette, s: &Settings, size_slider: Option<AnyElement>, side_card: Option<AnyElement>, opacity_slider: Option<AnyElement>, mut steps: Vec<(&'static str, AnyElement)>) -> Vec<AnyElement> {
    let shell_holds_dock = shell_holds_dock_on();
    let effective;
    let s = if shell_holds_dock && !s.dock_enabled {
        effective = Settings { dock_enabled: true, ..s.clone() };
        &effective
    } else {
        s
    };
    let mut out: Vec<AnyElement> = vec![div().pb_1().text_sm().text_color(p.text_secondary).child(intro()).into_any_element()];
    let mut size_slider = size_slider;
    let mut side_card = side_card;
    let mut opacity_slider = opacity_slider;
    for (sec, rows) in grouped(&entries()) {
        crate::settings_view::part_at(out.len(), sec.sub());
        out.push(section(p, sec.title_at(s.dock_position)));
        let mut rows = rows.into_iter().peekable();
        while let Some(e) = rows.next() {
            if e.field == "dock_keep_thin_on_hover" && !s.dock_thin_when_maximized {
                continue;
            }
            let slider = if matches!(e.control, Control::Size(..)) {
                size_slider.take()
            } else if matches!(e.control, Control::Opacity(..)) {
                opacity_slider.take()
            } else if let Some(i) = steps.iter().position(|(field, _)| *field == e.field) {
                Some(steps.swap_remove(i).1)
            } else {
                None
            };
            out.push(row(p, s, &e, slider, shell_holds_dock));
            if e.field == "dock_size"
                && let Some(card) = side_card.take()
            {
                out.push(card);
            }
            // the parts the file holds off, in one line with its button, right under the one switch
            if e.field == "dock_enabled" {
                out.extend(held_off_card(p, s));
            }
            // the weather from the PC's position belongs with the weather city: its card (`dock/weather_card.rs`, a switch and Windows' own
            // permission, which an entry cannot show) follows that row directly instead of standing at the end of the page
            if e.field == "dock_weather_city" {
                out.extend(crate::dock::weather_card::cards(p, s));
            }
            // what our control centre shows: a list too, so a card of its own (`dock/cc_card.rs`) right under the switch that chooses
            // our control centre; inert while the Dock is off or Windows' own quick settings are chosen
            if e.field == "dock_own_control_centre" {
                let live = Needs::DockOn.met(s) && s.dock_own_control_centre;
                out.push(crate::dock::cc_card::card(p, s, live).into_any_element());
            }
            // the right island's own buttons, their order and which are shown: a list, so a card of its own (`dock/status_card.rs`) at
            // the end of the right island's section; dimmed and inert with its line while the Dock is off, like the entries
            // (the last entry of the section: the language at the caret, after the clock's seconds)
            if e.field == "dock_language_hint" {
                let live = Needs::DockOn.met(s);
                out.push(crate::dock::status_card::card(p, s, live).when(!live, |d| d.child(note_line(p, Needs::DockOn.reason(), false))).into_any_element());
            }
        }
    }
    out
}

/// The shell session does not change before sign-out. Cache the answer so drawing Settings does not scan processes each time.
fn shell_holds_dock_on() -> bool {
    static HELD: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HELD.get_or_init(crate::dock::control::shell_session_owns_the_dock)
}

fn row_state(e: &Entry, s: &Settings, shell_holds_dock: bool) -> RowState {
    if shell_holds_dock && e.field == "dock_enabled" { RowState::Inert } else { e.state(s) }
}

fn row(p: &Palette, s: &Settings, e: &Entry, slider: Option<AnyElement>, shell_holds_dock: bool) -> AnyElement {
    let state = row_state(e, s, shell_holds_dock);
    let desc: Option<String> = match e.control {
        Control::City(get, _) => Some(city_line(get(s))),
        Control::Apps(get, _) => Some(get(s).trim().to_string()).filter(|v| !v.is_empty()).or_else(|| e.desc.map(str::to_string)),
        Control::Calendar(get, _) => {
            let feeds = crate::dock::cal_feed::parse_urls(get(s)).len();
            Some(if feeds == 0 {
                t!("Ayarlanmadı: takvimde etkinlik gösterilmez").to_string()
            } else if feeds == 1 {
                t!("Ayarlandı: etkinlikleri saatin panelinde").to_string()
            } else {
                t!("Ayarlandı: {n} takvim, etkinlikleri saatin panelinde").replace("{n}", &feeds.to_string())
            })
        }
        Control::StartIcon(get, _) => {
            let p = get(s).trim();
            if p.is_empty() {
                e.desc.map(str::to_string)
            } else {
                let name = std::path::Path::new(p).file_name().and_then(|n| n.to_str()).unwrap_or(p);
                Some(format!("{name} ({p})"))
            }
        }
        _ => e.desc.map(str::to_string),
    };
    let is_slider = matches!(e.control, Control::Size(..) | Control::Opacity(..) | Control::Steps(..));
    let control = match slider {
        Some(slider) if is_slider && state != RowState::Inert => slider,
        // (the slider without its widget, as in a test, shows the value)
        _ if state == RowState::Inert || is_slider => inert_control(p, s, e),
        _ => live_control(p, s, e),
    };
    // (the card notes its title and description for the Settings search, usable or not)
    let body = card_body(p, e.icon, e.title.into(), desc.map(Into::into), Some(control));
    // (the opacity is the card's own: it reaches the icon, the texts and the control)
    let body = if state == RowState::Inert { body.opacity(0.55) } else { body };
    shell(p)
        .child(body)
        // (tokume_, Discord 2026-12-07: switched on to make a 4K screen's dock bigger, which is the size slider's job)
        .when(e.id == "dock-side-tall", |d| d.child(note_line(p, t!("Dock'un tamamını büyütmek için Dock boyutu'nu kullanın."), false)))
        .when(state == RowState::Inert && !(shell_holds_dock && e.field == "dock_enabled"), |d| d.child(note_line(p, e.needs.reason(), false)))
        .when(shell_holds_dock && e.field == "dock_enabled", |d| {
            d.child(note_line(p, t!("rustyfiles bu oturumda Windows kabuğu. Dock açık kalır, çünkü kapatılırsa görev çubuğu kalmaz. Explorer'a dönmek için kabuk modunu kapatıp yeniden oturum açın."), false))
        })
        // under the one switch: what the risky parts do and how they end, then a part that could not start (the others go on)
        // (the two long notes wait behind "How it works": always open, they made the first card three paragraphs long, the user,
        // 2026-12-06. A part that could not start is always shown.)
        .when(e.field == "dock_enabled", |d| {
            let faults = if s.dock_enabled { parts::failure_lines(&parts_status::cached()) } else { Vec::new() };
            let open = HOW_OPEN.load(std::sync::atomic::Ordering::Relaxed);
            d.child(
                h_flex()
                    .id("dock-how")
                    .ml(px(50.))
                    .mb_3()
                    .gap_1()
                    .items_center()
                    .text_xs()
                    .text_color(p.accent)
                    .cursor_pointer()
                    .child(t!("Nasıl çalışır?"))
                    .child(Icon::new(if open { L::ChevronUp } else { L::ChevronDown }).size(icon::XS))
                    .on_click(|_, window, _| {
                        HOW_OPEN.fetch_xor(true, std::sync::atomic::Ordering::Relaxed);
                        window.refresh();
                    }),
            )
            .when(open, |d| d.child(note_line(p, parts::keyboard_warning(), false)).child(note_line(p, parts::taskbar_warning(), false)))
            .children(faults.into_iter().map(|line| note_line(p, line, true)))
        })
        .into_any_element()
}

/// The card with the one line that names the parts the file holds off and the button that clears them (`None`: it holds none, or the
/// switch is off). Plain elements that note nothing for the search: the switch above it is what the search finds.
fn held_off_card(p: &Palette, s: &Settings) -> Option<AnyElement> {
    let line = parts::held_off_line(s)?;
    Some(
        shell(p)
            .child(
                h_flex()
                    .px_4()
                    .py_3()
                    .gap_4()
                    .items_center()
                    .child(div().flex_1().min_w_0().text_sm().text_color(p.text_secondary).child(line))
                    .child(button("dock-parts-all-on", p, parts::clear_button(), |_, cx| settings::update(cx, parts::clear_overrides))),
            )
            .into_any_element(),
    )
}

/// A small line under a card's text (aligned with it: past the icon).
/// Whether the Dock switch's "How it works" notes are open (closed at every start).
static HOW_OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn note_line(p: &Palette, text: impl Into<SharedString>, warning: bool) -> Div {
    div().pl(px(50.)).pr_4().pb_3().text_xs().text_color(if warning { p.danger } else { p.text_secondary }).child(text.into())
}

/// Windows' taskbar: its corners and margins, logical px.
fn taskbar_px_choices() -> Vec<(u8, String)> {
    [0, 2, 4, 6, 8, 10, 12, 16, 20, 24].map(|v| (v, format!("{v} px"))).to_vec()
}

fn corner_index(v: crate::settings::TrayCorner) -> u8 {
    crate::settings::TrayCorner::ALL.iter().position(|c| *c == v).unwrap_or(0) as u8
}

fn corner_at(v: u8) -> crate::settings::TrayCorner {
    crate::settings::TrayCorner::ALL.get(usize::from(v)).copied().unwrap_or_default()
}

fn corner_choices() -> Vec<(u8, String)> {
    crate::settings::TrayCorner::ALL.iter().zip(0..).map(|(c, i)| (i, corner_name(*c).to_string())).collect()
}

fn widget_index(v: crate::settings::WidgetLook) -> u8 {
    crate::settings::WidgetLook::ALL.iter().position(|l| *l == v).unwrap_or(0) as u8
}

fn widget_at(v: u8) -> crate::settings::WidgetLook {
    crate::settings::WidgetLook::ALL.get(usize::from(v)).copied().unwrap_or_default()
}

fn widget_choices() -> Vec<(u8, String)> {
    crate::settings::WidgetLook::ALL.iter().zip(0..).map(|(l, i)| (i, widget_look_name(*l).to_string())).collect()
}

/// A widget's look by its name, in the settings and in the widget's menu.
pub(crate) fn widget_look_name(l: crate::settings::WidgetLook) -> &'static str {
    use crate::settings::WidgetLook as W;
    match l {
        W::Off => t!("Kapalı"),
        W::Card => t!("Card"),
        W::Compact => t!("One line"),
    }
}

/// A corner of the screen by its name, in the settings and in the island's menu.
pub(crate) fn corner_name(c: crate::settings::TrayCorner) -> &'static str {
    use crate::settings::TrayCorner as C;
    match c {
        C::TopLeft => t!("Top left"),
        C::TopRight => t!("Top right"),
        C::BottomLeft => t!("Bottom left"),
        C::BottomRight => t!("Bottom right"),
    }
}

fn position_index(p: crate::settings::DockPosition) -> u8 {
    crate::settings::DockPosition::ALL.iter().position(|o| *o == p).unwrap_or(0) as u8
}

fn position_at(v: u8) -> crate::settings::DockPosition {
    crate::settings::DockPosition::ALL.get(usize::from(v)).copied().unwrap_or_default()
}

fn position_choices() -> Vec<(u8, String)> {
    crate::settings::DockPosition::ALL.iter().map(|p| (position_index(*p), position_name(*p).to_string())).collect()
}

pub(crate) fn position_name(p: crate::settings::DockPosition) -> &'static str {
    use crate::settings::DockPosition as P;
    match p {
        P::Bottom => t!("At the bottom"),
        P::Top => t!("At the top"),
        P::Left => t!("At the left"),
        P::Right => t!("At the right"),
    }
}

fn start_index(v: crate::settings::StartOpens) -> u8 {
    crate::settings::StartOpens::ALL.iter().position(|o| *o == v).unwrap_or(0) as u8
}

fn start_at(v: u8) -> crate::settings::StartOpens {
    crate::settings::StartOpens::ALL.get(usize::from(v)).copied().unwrap_or_default()
}

/// What the capsule's Start icon opens, by its place in `StartOpens::ALL`.
fn start_opens_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Windows' Start menu").into()), (1, t!("The Dock's Start menu").into()), (2, t!("The tools menu").into()), (3, t!("Nothing at all").into())]
}

fn start_key_choices() -> Vec<(u8, String)> {
    start_opens_choices().into_iter().take(2).collect()
}

/// How much the clear taskbar is darkened, percent (`Settings::taskbar_clear`).
fn taskbar_clear_choices() -> Vec<(u8, String)> {
    [(0, t!("As Windows has it").to_string()), (1, t!("Clear").to_string())].into_iter().chain([15, 25, 50, 75].map(|v| (v, format!("{v} %")))).collect()
}

/// The alerts beside Windows' taskbar (`Settings::flyouts_place`, by its place in `FlyoutsPlace::ALL`).
fn flyouts_place_choices() -> Vec<(u8, String)> {
    vec![
        (0, t!("At the taskbar").into()),
        (1, t!("Bottom, in the middle").into()),
        (2, t!("Bottom left").into()),
        (3, t!("Bottom right").into()),
        (4, t!("Top, in the middle").into()),
        (5, t!("Top left").into()),
        (6, t!("Top right").into()),
    ]
}

fn flyouts_monitor_choices() -> Vec<(u8, String)> {
    vec![(0, t!("The screen in use").into()), (1, t!("The main screen").into())]
}

fn flyouts_opacity_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Glass").into()), (50, t!("50% solid").into()), (75, t!("75% solid").into()), (100, t!("Solid").into())]
}

/// In tenths of a second (`Settings::flyouts_stay`).
fn flyouts_stay_choices() -> Vec<(u8, String)> {
    let secs = |v: u8| (v, if v % 10 == 0 { format!("{} s", v / 10) } else { format!("{}.{} s", v / 10, v % 10) });
    std::iter::once((0, t!("Automatic time").to_string())).chain([10, 15, 20, 28, 40, 60].map(secs)).collect()
}

fn apps_where_choices() -> Vec<(DockAppsWhere, String)> {
    vec![(DockAppsWhere::All, t!("Her ekranda hepsi").into()), (DockAppsWhere::Window, t!("Pencerenin olduğu ekranda").into()), (DockAppsWhere::Main, t!("Ana ekranda hepsi, diğerlerinde pencereninki").into())]
}

fn search_choices() -> Vec<(crate::settings::DockSearch, String)> {
    use crate::settings::DockSearch;
    vec![(DockSearch::Field, t!("Arama kutusu").into()), (DockSearch::Icon, t!("Yalnızca simge").into()), (DockSearch::Hidden, t!("Gizle").into())]
}

/// In tenths of a second (`Settings::dock_autohide_delay`).
fn autohide_delay_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Hemen").into()), (3, "300 ms".into()), (6, "600 ms".into()), (9, "900 ms".into()), (15, "1500 ms".into())]
}

/// In logical px (`Settings::dock_left_centre_space`): from the least gap between two islands to the default, which keeps the whole
/// room for the icons to grow (issue 971).
fn left_centre_space_choices() -> Vec<(u8, String)> {
    let default = rf_win::dock::layout::LEFT_CENTRE_SPACE as u8;
    let mut v: Vec<(u8, String)> = [8u8, 12, 16, 20, 24, 32].into_iter().map(|n| (n, format!("{n} px"))).collect();
    v.push((default, format!("{default} px ({})", t!("Varsayılan"))));
    v
}

/// Percent of the Start panel's usual size; one step is one column of tiles (`rf_win::dock::startpage::SIZE_CHOICES`).
fn start_size_choices() -> Vec<(u8, String)> {
    rf_win::dock::startpage::SIZE_CHOICES.into_iter().map(|n| (n, if n == 100 { format!("{n} % ({})", t!("Varsayılan")) } else { format!("{n} %") })).collect()
}

fn start_layout_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Classic").into()), (1, t!("Groups and blocks").into())]
}

fn start_place_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Beside the Start icon").into()), (1, t!("In the middle").into())]
}

fn window_title_size_choices() -> Vec<(u8, String)> {
    let default = crate::settings::DOCK_WINDOW_TITLE_SIZE;
    (10u8..=16).map(|n| (n, if n == default { format!("{n} px ({})", t!("Varsayılan")) } else { format!("{n} px") })).collect()
}

fn preview_choices() -> Vec<(u8, String)> {
    vec![(80, t!("Küçük").into()), (100, t!("Orta boy").into()), (130, t!("Büyük").into()), (160, t!("Çok büyük").into())]
}

/// What the style's dropdown writes: one bar while the backdrop is off also picks the merged glass, so the bar shows at once (the
/// entry's own setter writes the field alone, which ties the entry to it in the tests).
/// The Dock's style from the two fields that make it: 0 separate islands, 1 one bar while a window is maximized (the backdrop on),
/// 2 always one bar (`dock_backdrop_always`). People who picked "Separate islands" after trying one bar kept the backdrop that one
/// bar had turned on, and saw one bar again at every maximized window ("I set separate but it shows one dock"): the style shows that
/// case as its own choice now, and "Separate islands" turns the backdrop off.
fn style_of(s: &Settings) -> u8 {
    if s.dock_backdrop_always {
        2
    } else if s.dock_maximized_backdrop.is_on() {
        1
    } else {
        0
    }
}

fn set_style(s: &mut Settings, v: u8) {
    match v {
        0 => {
            s.set_dock_backdrop_always(false);
            s.dock_maximized_backdrop = DockMaximizedBackdrop::Off;
        }
        1 => {
            s.set_dock_backdrop_always(false);
            if !s.dock_maximized_backdrop.is_on() {
                s.dock_maximized_backdrop = DockMaximizedBackdrop::MergeBar;
            }
            needs_for_one_bar(s);
        }
        _ => {
            s.set_dock_backdrop_always(true);
            needs_for_one_bar(s);
        }
    }
}

/// One bar is only drawn while windows stop above the Dock (`band_backdrop::wanted`). Picking it with that set the other way showed
/// nothing at all and nothing said why. Auto hide may stay on. The bar stands while the Dock is up and hides with it (issue 2508).
fn needs_for_one_bar(s: &mut Settings) {
    s.dock_reserve = true;
}

/// The Dock's three styles, as [`style_of`] numbers them.
fn style_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Ayrı adalar").into()), (1, t!("Büyütülmüş pencerede tek çubuk").into()), (2, t!("Her zaman tek çubuk").into())]
}

/// The wait before an auto-hidden dock comes up, in tens of milliseconds (`Settings::dock_reveal_delay`).
fn reveal_delay_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Hemen").into()), (15, "150 ms".into()), (30, "300 ms".into()), (50, "500 ms".into())]
}

fn edge_gap_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Flush").into()), (2, "2 px".into()), (4, t!("Varsayılan").into()), (8, "8 px".into()), (12, "12 px".into()), (16, "16 px".into())]
}

fn radius_choices() -> Vec<(u8, String)> {
    vec![(0, t!("Köşeli").into()), (8, t!("Az yuvarlak").into()), (16, t!("Yuvarlak").into()), (24, t!("Varsayılan").into()), (32, t!("Çok yuvarlak").into())]
}

fn magnify_choices() -> Vec<(DockMagnify, String)> {
    vec![(DockMagnify::Off, t!("Kapalı").into()), (DockMagnify::Highlight, t!("Highlight").into()), (DockMagnify::Subtle, t!("Hafif").into()), (DockMagnify::Full, t!("Tam").into())]
}

fn maximized_backdrop_choices() -> Vec<(DockMaximizedBackdrop, String)> {
    vec![
        (DockMaximizedBackdrop::Off, t!("Kapalı").into()),
        (DockMaximizedBackdrop::MergeBar, t!("Birleşik cam çubuk").into()),
        (DockMaximizedBackdrop::Blur, t!("Bulanık (Acrylic)").into()),
        (DockMaximizedBackdrop::Solid, t!("Düz şerit").into()),
    ]
}

/// The working control of an entry.
fn live_control(p: &Palette, s: &Settings, e: &Entry) -> AnyElement {
    match e.control {
        Control::Switch(get, set) => {
            sw(e.id, p, get(s), set)
        }
        // (the slider is built by the caller and handed to `page`; with none the row shows the value)
        Control::Size(..) | Control::Opacity(..) | Control::Steps(..) => inert_control(p, s, e),
        Control::Magnify(get, set) => dropdown(e.id, p, get(s), magnify_choices(), set),
        Control::MaximizedBackdrop(get, _) => {
            let always = s.dock_backdrop_always;
            dropdown_with_disabled(
                e.id,
                p,
                get(s),
                maximized_backdrop_choices(),
                move |v| !v.allowed_when_always(always),
                Settings::set_dock_maximized_backdrop,
            )
        }
        Control::Pick(get, set, choices) => {
            dropdown(e.id, p, get(s), choices(), set)
        }
        Control::AppsWhere(get, set) => dropdown(e.id, p, get(s), apps_where_choices(), set),
        Control::Search(get, set) => dropdown(e.id, p, get(s), search_choices(), set),
        Control::Color(get, set) => color_picker(p, e.title, get(s), set),
        Control::City(get, set) => text_editor(
            e.id,
            p,
            get(s),
            set,
            "dock-city-clear",
            t!("Hava durumu şehri"),
            Some(t!("Dock'un sol adasında sıcaklık gösterilir (Open-Meteo). Boş bırakırsanız hava durumu gösterilmez ve ağa hiç istek gitmez.").to_string()),
            t!("Şehir adı, örneğin: Erzincan").to_string(),
            false,
        ),
        // (the window is titled with the row's own title, which holds the example: the list needs no text of its own)
        Control::Apps(get, set) => {
            // (two rows use this control: each has a clear button and an example of its own)
            if e.id == "dock-github-user" {
                return text_editor(e.id, p, get(s), set, "dock-github-user-clear", e.title, None, "octocat".to_string(), false);
            }
            let (clear_id, example) = if e.id == "dock-fullscreen-ignored-apps" { ("dock-fullscreen-ignored-apps-clear", "FL64.exe, Lightshot.exe") } else { ("dock-ignored-apps-clear", "chrome.exe, Spotify") };
            text_editor(e.id, p, get(s), set, clear_id, e.title, None, example.to_string(), false)
        }
        Control::Calendar(get, set) => text_editor(
            e.id,
            p,
            get(s),
            set,
            "dock-calendar-clear",
            e.title,
            Some(t!("Google Takvim'de: takvimin ayarları › \"iCal biçimindeki gizli adres\". Outlook ve Apple takvimlerinin yayımlanmış bağlantıları da olur. Etkinlikler yalnızca okunur, oturum açılmaz; adres bu bilgisayarda kalır. Birden fazla takvim için her satıra bir adres yazın; etkinlikler aynı panelde birleştirilir.").to_string()),
            "https://calendar.google.com/calendar/ical/…/basic.ics".to_string(),
            true,
        ),
        Control::StartIcon(get, set) => {
            let has = !get(s).trim().is_empty();
            h_flex()
                .gap_2()
                .child(button(e.id, p, t!("Gözat"), move |_, cx| pick_start_icon(cx, set)))
                .children(has.then(|| button("dock-start-icon-reset", p, t!("Sıfırla"), move |_, cx| settings::update(cx, |s| set(s, String::new())))))
                .into_any_element()
        }
    }
}

/// A colour setting: the look's own ("Varsayılan"), white or one of the accent colours, or any colour written as #RRGGBB, checked
/// as the accent colour is (`settings_view::accent_card`).
fn color_picker(p: &Palette, title: &'static str, current: &str, set: fn(&mut Settings, String)) -> AnyElement {
    let chosen = rf_win::accent::parse_hex(current);
    let mut swatches = h_flex().flex_shrink_0().gap_2().items_center();
    for (i, c) in std::iter::once(0xFFFFFF).chain(crate::settings_view::ACCENT_CHOICES).enumerate() {
        swatches = swatches.child(
            div()
                .id(gpui::ElementId::from(SharedString::from(format!("dock-color-{title}-{i}"))))
                .size(px(24.))
                .rounded_full()
                .bg(gpui::rgb(c))
                .border_2()
                // (a thin ring around the others too: the white one would not show on a light page)
                .border_color(if chosen == Some(c) { p.accent } else { p.border })
                .cursor_pointer()
                .on_click(move |_, _, cx| settings::update(cx, move |s| set(s, rf_win::accent::to_hex(c)))),
        );
    }
    let shown = current.trim().to_string();
    h_flex()
        .flex_wrap()
        .gap_2()
        .items_center()
        .justify_end()
        .children(chosen.is_some().then(|| button(gpui::ElementId::from(SharedString::from(format!("dock-color-{title}-default"))), p, t!("Varsayılan"), move |_, cx| settings::update(cx, move |s| set(s, String::new())))))
        .child(swatches)
        .child(button(gpui::ElementId::from(SharedString::from(format!("dock-color-{title}-own"))), p, t!("Kendi rengim…"), move |window, cx| {
            crate::prompt::show(
                title,
                Some(t!("Rengi #RRGGBB biçiminde yazın, örneğin #F7630C.").to_string()),
                Some((shown.clone(), "#FFFFFF".to_string())),
                vec![
                    crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |text, _, cx| {
                        let color = crate::settings_view::accent_answer(&text.unwrap_or_default())?;
                        settings::update(cx, move |s| set(s, color));
                        Ok(())
                    }),
                    crate::prompt::Button::cancel(),
                ],
                window,
                cx,
            );
        }))
        .into_any_element()
}

fn pick_start_icon(cx: &mut App, set: fn(&mut Settings, String)) {
    let (tx, rx) = futures::channel::oneshot::channel::<Option<std::path::PathBuf>>();
    let title = t!("Başlat düğmesi simgesi").to_string();
    let filter_label = t!("Simge dosyaları").to_string();
    rf_win::sta::run(move |owner| {
        use rf_win::dialogs::{Pick, pick};
        let filters = [(filter_label.as_str(), "*.png;*.apng;*.svg;*.ico;*.jpg;*.jpeg;*.webp;*.bmp;*.gif")];
        let r = pick(owner, &title, Pick::File { filters: &filters });
        let _ = tx.send(r);
    });
    cx.spawn(async move |cx| {
        let Ok(Some(path)) = rx.await else { return };
        let _ = cx.update(|cx| settings::update(cx, |s| set(s, path.display().to_string())));
    })
    .detach();
}

/// A text setting asked for in a window of its own: the button opens the window with the current text, "Kaydet" writes the text
/// through `set`, and "Temizle" (shown while there is a text) empties the setting. `clear_id` is the clear button's element id.
#[allow(clippy::too_many_arguments)]
fn text_editor(
    id: &'static str,
    p: &Palette,
    current: &str,
    set: fn(&mut Settings, String),
    clear_id: &'static str,
    title: &'static str,
    message: Option<String>,
    hint: String,
    multiline: bool,
) -> AnyElement {
    let current = current.trim().to_string();
    h_flex()
        .gap_2()
        .child(button(id, p, t!("Değiştir…"), {
            let current = current.clone();
            move |window, cx| {
                let ok = crate::prompt::Button::new(t!("Kaydet"), crate::prompt::Kind::Primary, move |text, _, cx| {
                    let text = text.unwrap_or_default().trim().to_string();
                    settings::update(cx, |s| set(s, text));
                    Ok(())
                });
                let buttons = vec![ok, crate::prompt::Button::cancel()];
                let input = Some((current.clone(), hint.clone()));
                if multiline {
                    crate::prompt::show_multiline(title, message.clone(), input, buttons, window, cx);
                } else {
                    crate::prompt::show(title, message.clone(), input, buttons, window, cx);
                }
            }
        }))
        .children((!current.is_empty()).then(|| button(clear_id, p, t!("Temizle"), move |_, cx| settings::update(cx, |s| set(s, String::new())))))
        .into_any_element()
}

/// What stands where the control would be while the dock is off: the current value, with nothing to click.
fn inert_control(p: &Palette, s: &Settings, e: &Entry) -> AnyElement {
    let label = |text: String| {
        div().h(px(32.)).px_3().flex().items_center().rounded(crate::theme::RADIUS_SM).border_1().border_color(p.border).text_sm().child(text).into_any_element()
    };
    match e.control {
        // over glass the same liquid switch as the live ones (a click does nothing); the card around it is dimmed
        Control::Switch(get, _) if p.liquid => switch(e.id, p, get(s), |_, _| {}),
        Control::Switch(get, _) => {
            let on = get(s);
            h_flex()
                .gap_3()
                .items_center()
                .child(div().text_sm().text_color(p.text_secondary).child(if on { t!("Açık") } else { t!("Kapalı") }))
                .child(
                    h_flex()
                        .w(px(40.))
                        .h(px(20.))
                        .px(px(3.))
                        .items_center()
                        .rounded_full()
                        .border_1()
                        .border_color(p.text_secondary)
                        .when(on, |d| d.justify_end())
                        .child(div().size(px(12.)).rounded_full().bg(p.text_secondary)),
                )
                .into_any_element()
        }
        Control::Size(get, _) => label(get(s).percent_text(crate::i18n::is_tr())),
        Control::Steps(get, ..) => label(format!("{} px", get(s))),
        Control::Opacity(get, _) => label(format!("{}%", displayed_opacity_of(s, get(s)))),
        Control::Magnify(get, _) => label(magnify_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::MaximizedBackdrop(get, _) => label(maximized_backdrop_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::Pick(get, _, choices) => label(choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_else(|| get(s).to_string())),
        Control::AppsWhere(get, _) => label(apps_where_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::Search(get, _) => label(search_choices().into_iter().find(|(v, _)| *v == get(s)).map(|(_, l)| l).unwrap_or_default()),
        Control::Color(get, _) => label(rf_win::accent::parse_hex(get(s)).map_or_else(|| t!("Varsayılan").to_string(), rf_win::accent::to_hex)),
        Control::City(..) | Control::Apps(..) | Control::Calendar(..) | Control::StartIcon(..) => v_flex().into_any_element(),
    }
}

/// For tests that compare texts: the interface language is one process-wide value and one test of `i18n` switches it for a few
/// milliseconds, so a test that reads the Turkish keys runs its body again when the language was not Turkish all the way through.
#[cfg(test)]
pub(crate) fn while_turkish(body: impl Fn()) {
    for _ in 0..400 {
        if crate::i18n::is_tr() {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(&body));
            if crate::i18n::is_tr() {
                if let Err(e) = result {
                    std::panic::resume_unwind(e);
                }
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("the interface language did not settle on Turkish");
}


/// How rustyfiles runs, in the English words of a bug report ("shell mode", "Dock beside Explorer", "file manager"). Here because the
/// Dock's switch is read on this page alone (see the test below); the bug form in Settings › About asks for it.
pub(crate) fn run_mode_words(s: &Settings) -> &'static str {
    match crate::shell::live::current() {
        Some(rf_win::shellhost::mode::ShellMode::Shell) => "shell mode",
        _ if s.dock_enabled => "Dock beside Explorer",
        _ => "file manager",
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    // Explicit imports keep GPUI's test attribute from shadowing #[test].
    use super::{Control, Entry, Needs, RowState, Section, apps_where_choices, city_line, entries, grouped, intro, magnify_choices, maximized_backdrop_choices, page, row_state, search_choices, while_turkish};
    use crate::dock::parts::{self, Part};
    use crate::dock::size_pref::DockSizePref;
    use crate::settings::Settings;
    use crate::theme::Palette;

    #[test]
    fn ids_and_fields_are_unique() {
        let all = entries();
        let ids: HashSet<_> = all.iter().map(|e| e.id).collect();
        let fields: HashSet<_> = all.iter().map(|e| e.field).collect();
        assert_eq!(ids.len(), all.len(), "an element id is used twice");
        assert_eq!(fields.len(), all.len(), "a setting is on the page twice");
    }

    /// The `dock_*` fields the settings struct has (and the `shell_*` ones that are not the five parts' overrides), read from its source,
    /// so a setting added later without a place on the page fails here instead of being lost again.
    fn struct_fields() -> HashSet<String> {
        let overrides: Vec<&str> = Part::ALL.iter().map(|p| p.field()).collect();
        include_str!("../../rf-settings/src/lib.rs")
            .lines()
            .filter_map(|l| {
                let rest = l.trim_start().strip_prefix("pub ")?;
                let name = rest.split(':').next()?.trim();
                // (`shell_submenu` is the context menu's "Show more options" switch, nothing to do with the shell host)
                // (the five parts' own values are overrides in the file: no switch on any page, the one switch brings them: `dock/parts.rs`)
                // (`dock_one_switch` is the marker that the one switch's migration ran: written by the program, never shown: `settings.rs`)
                // (`dock_hide_places` is the legacy combined switch migrated into `dock_hide_recycle_bin` and `dock_hide_downloads` on load: `settings.rs`)
                // (`dock_weather_location` is on this page too, drawn by a card of its own right after the weather city's row: `dock/weather_card.rs`,
                // added by `page` above; it shows Windows' own permission, which an entry cannot)
                // (`dock_status_order` and `dock_status_hidden` are on this page too: the list of the right island's own buttons, a card of
                // its own at the end of the right island's section, `dock/status_card.rs`, added by `page` above)
                // (`dock_cc_hidden` is on this page too: what our control centre shows, a card of its own: `dock/cc_card.rs`)
                // (`dock_side_same`, `dock_side_size` live in the side-islands size card right under `dock_size`: `dock/side_card.rs`)
                // (`dock_widget_places` is set by dragging a widget along the dock)
                let own_cards = ["dock_widget_places", "dock_weather_location", "dock_status_order", "dock_status_hidden", "dock_cc_hidden", "dock_side_same", "dock_side_size"];
                // Clipboard history lives with Win+. in Shortcuts, including when the Dock is off.
                if name == "shell_clip_panel" {
                    assert!(uses_field(include_str!("settings_view.rs"), name));
                    return None;
                }
                let ours = (["dock_", "flyouts_", "taskbar_"].iter().any(|p| name.starts_with(p)) || name.starts_with("shell_")) && name != "shell_submenu" && !overrides.contains(&name) && !own_cards.contains(&name) && name != "dock_one_switch" && name != "dock_hide_places";
                (ours && rest.contains(':') && !rest.contains('(')).then(|| name.to_string())
            })
            .collect()
    }

    #[test]
    fn every_dock_setting_is_on_the_page_and_nothing_else() {
        let on_page: HashSet<String> = entries().iter().map(|e| e.field.to_string()).collect();
        let in_struct = struct_fields();
        assert!(in_struct.len() >= 12, "the source scan found too little: {in_struct:?}");
        let missing: Vec<_> = in_struct.difference(&on_page).collect();
        let unknown: Vec<_> = on_page.difference(&in_struct).collect();
        assert!(missing.is_empty(), "settings with no place on the Dock page: {missing:?}");
        assert!(unknown.is_empty(), "entries for a setting that does not exist: {unknown:?}");
    }

    #[test]
    fn the_parts_have_no_switch_on_any_page_only_the_one_switch_does() {
        let on_page: HashSet<&str> = entries().iter().map(|e| e.field).collect();
        for p in Part::ALL {
            assert!(!on_page.contains(p.field()), "{p:?} must not have a switch of its own any more");
        }
        // the one exception is on the Masaüstü page: Windows' own desktop can be kept (`dock/parts.rs`)
        let on_desktop_page: Vec<&str> = crate::desktop_page::entries().iter().map(|e| e.field).filter(|f| Part::ALL.iter().any(|p| p.field() == *f)).collect();
        assert_eq!(on_desktop_page, ["shell_desktop_cover"]);
        assert!(on_page.contains("dock_enabled"));
    }

    #[test]
    fn no_other_page_draws_a_dock_setting_or_a_part() {
        // the old block lived in settings_view.rs; nothing of it may come back there (or be drawn a second time)
        let other = include_str!("settings_view.rs");
        for e in entries() {
            assert!(!uses_field(other, e.field), "settings_view.rs still uses {}", e.field);
        }
        for p in Part::ALL {
            assert!(!uses_field(other, p.field()), "settings_view.rs still uses {}", p.field());
            // (the Masaüstü page has the one exception, the desktop's own switch)
            assert!(p == Part::Desktop || !uses_field(include_str!("desktop_page.rs"), p.field()), "desktop_page.rs still uses {}", p.field());
        }
    }

    /// Whether `src` reads or writes `.field` on any binding (`s.`, `st.`, `settings.`, `cx.global::<Settings>().`), not a longer name
    /// that only starts with it.
    fn uses_field(src: &str, field: &str) -> bool {
        let needle = format!(".{field}");
        src.match_indices(&needle).any(|(at, _)| !src[at + needle.len()..].starts_with(|c: char| c.is_alphanumeric() || c == '_'))
    }

    #[test]
    fn the_field_scan_sees_any_binding_name_and_not_longer_names() {
        assert!(uses_field("let on = s.dock_size;", "dock_size"));
        assert!(uses_field("if settings.dock_size == x {}", "dock_size"));
        assert!(uses_field("st.shell_win_key=true", "shell_win_key"));
        assert!(uses_field("cx.global::<Settings>().dock_reserve.clone()", "dock_reserve"));
        assert!(!uses_field("let on = s.dock_size_extra;", "dock_size"));
        assert!(!uses_field("dock_size without a dot", "dock_size"));
        assert!(!uses_field("s.dock_enabled_x + s.hdock_enabled", "dock_enabled"));
    }

    #[test]
    fn every_section_has_entries_and_follows_the_order() {
        let g = grouped(&entries());
        let secs: Vec<Section> = g.iter().map(|(s, _)| *s).collect();
        assert_eq!(secs, Section::ALL.to_vec(), "an empty section would be a heading with nothing under it");
        // the sections hold what the page promises
        let ids = |sec: Section| g.iter().find(|(s, _)| *s == sec).map(|(_, v)| v.iter().map(|e| e.field).collect::<Vec<_>>()).unwrap();
        assert_eq!(ids(Section::General), ["dock_enabled", "dock_capsule", "dock_capsule_tray", "dock_capsule_tray_corner", "dock_capsule_tray_mirror", "dock_reserve", "dock_backdrop_always", "dock_maximized_backdrop", "dock_backdrop_hide_maximized", "dock_bar_app_theme", "shell_taskbar_fully_hidden", "dock_minimize_flight", "dock_position", "dock_size", "dock_reversed", "dock_icon_size", "dock_icon_gap", "dock_thin_icon_size", "dock_thin_icon_gap", "dock_side_tall", "dock_autohide", "dock_autohide_windows", "dock_autohide_delay", "dock_autohide_slide", "dock_reveal_delay", "dock_fullscreen_ignored_apps", "dock_opaque", "dock_fill_color", "dock_fill_wallpaper", "dock_fill_same", "dock_tray_fill_color", "dock_opacity", "dock_adaptive_tone", "dock_icon_shadow", "dock_performance", "dock_show_desktop", "dock_gap_menu", "dock_edge_gap", "dock_hypertask", "dock_tray_compact", "dock_pins_left", "dock_apps_left", "dock_left_centre", "dock_left_centre_space", "dock_labels", "dock_text_color", "dock_tray_two_rows", "dock_tray_all_icons", "dock_all_monitors", "dock_magnify", "dock_lively", "dock_lock_icons", "dock_corner_radius", "dock_preview_size", "dock_scroll_volume", "dock_scroll_volume_overall", "dock_switcher_hover_selects", "dock_switcher_leave_grave", "dock_switcher_glass", "dock_start_grow"]);
        assert_eq!(ids(Section::Left), ["dock_own_start", "dock_start_left", "dock_start_middle", "dock_start_right", "dock_start_key", "dock_start_icon", "dock_start_main_only", "dock_start_app_overview", "dock_start_recommended", "dock_start_size", "dock_start_layout", "dock_start_place", "dock_power_skip_confirmation", "dock_search", "dock_search_hypersearch", "dock_win_search", "dock_weather_city"]);
        assert_eq!(ids(Section::Middle), ["dock_hyperisland", "dock_hyperisland_lock_keys", "dock_hover_previews", "dock_preview_middle_close", "dock_app_menu", "dock_thin_when_maximized", "dock_middle_low", "dock_keep_thin_on_hover", "dock_compact_when_thin", "dock_window_titles", "dock_window_title_size", "dock_apps_where", "dock_pins_main_only", "dock_hide_recycle_bin", "dock_hide_downloads", "dock_show_task_manager", "dock_widget_music", "dock_widget_clock", "dock_widget_load", "dock_widget_claude", "dock_widget_github", "dock_github_user", "dock_running_divider", "dock_recent_apps", "dock_app_badges", "dock_attention_bounce", "dock_ignored_apps"]);
        assert_eq!(ids(Section::Alerts), ["flyouts_enabled", "flyouts_volume", "flyouts_media", "flyouts_brightness", "flyouts_airplane", "flyouts_lock_keys", "flyouts_insert", "flyouts_place", "flyouts_monitor", "flyouts_stay", "flyouts_opacity"]);
        assert_eq!(ids(Section::Taskbar), ["taskbar_look", "taskbar_radius", "taskbar_margin_ends", "taskbar_margin_edge", "taskbar_margin_inner", "taskbar_split", "taskbar_tray_hover", "taskbar_fill_maximized", "taskbar_fill_switching", "taskbar_center", "taskbar_clear", "taskbar_clock_only"]);
        assert_eq!(ids(Section::Right), ["dock_own_control_centre", "dock_monitor_brightness", "dock_volume_preview_sound", "dock_volume_mixer", "dock_volume_right_click_menu", "dock_own_calendar", "dock_calendar_url", "dock_own_notifications", "dock_battery_level", "dock_battery_block", "dock_clock_seconds", "dock_clock_hide_date", "dock_language_hint"]);
    }

    #[test]
    fn each_switch_reads_and_writes_its_own_field_only() {
        let switches: Vec<Entry> = entries().into_iter().filter(|e| matches!(e.control, Control::Switch(..))).collect();
        assert!(switches.len() >= 9);
        for (i, e) in switches.iter().enumerate() {
            let Control::Switch(get, set) = e.control else { unreachable!() };
            for start in [false, true] {
                // begin from a state where every switch has the same value, flip one, and only that one may differ
                let mut s = Settings::default();
                for o in &switches {
                    if let Control::Switch(_, set_o) = o.control {
                        set_o(&mut s, start);
                    }
                }
                set(&mut s, !start);
                for (j, o) in switches.iter().enumerate() {
                    let Control::Switch(get_o, _) = o.control else { unreachable!() };
                    assert_eq!(get_o(&s), if i == j { !start } else { start }, "{} was changed through {}", o.field, e.field);
                }
                assert_eq!(get(&s), !start);
            }
        }
    }

    #[test]
    fn a_switch_shows_the_value_the_default_settings_have() {
        let d = Settings::default();
        let get = |f: &str| match entries().into_iter().find(|e| e.field == f).unwrap().control {
            Control::Switch(g, _) => g(&d),
            _ => panic!("{f} is not a switch"),
        };
        assert!(!get("dock_enabled"), "experimental: off until asked for");
        assert!(get("dock_reserve"));
        // the parts come with the dock: their own values default to true (and nothing runs while the dock is off)
        assert!(Part::ALL.iter().all(|p| p.own_value(&d)));
    }

    #[test]
    fn everything_but_the_dock_switch_needs_the_dock() {
        let off = Settings { dock_enabled: false, ..Default::default() };
        let on = Settings { dock_enabled: true, dock_autohide: true, dock_hyperisland: true, dock_capsule: true, ..Default::default() };
        // (the alerts beside Windows' taskbar and its shape are for use without the Dock: `what_is_for_windows_taskbar_needs_the_dock_off`)
        for e in entries().into_iter().filter(|e| !matches!(e.section, Section::Alerts | Section::Taskbar)) {
            if e.field == "dock_enabled" {
                assert_eq!(e.needs, Needs::Nothing);
                assert!(e.needs.met(&off), "the switch that starts the dock must work while the dock is off");
                assert_eq!(e.state(&off), RowState::Live);
            } else {
                assert!(matches!(e.needs, Needs::DockOn | Needs::AutoHide | Needs::HyperIsland | Needs::Capsule), "{}", e.field);
                assert!(!e.needs.met(&off), "{} must not be usable while the dock is off", e.field);
                assert!(e.needs.met(&on));
                assert!(!e.needs.reason().is_empty());
                assert_eq!(e.state(&off), RowState::Inert, "{}", e.field);
            }
            assert_eq!(e.state(&on), RowState::Live, "{}", e.field);
        }
        assert!(Needs::Nothing.reason().is_empty());
        // how the dock hides and comes back: only while it hides automatically
        let shown = Settings { dock_enabled: true, dock_autohide: false, ..Default::default() };
        for f in ["dock_autohide_windows", "dock_autohide_delay", "dock_autohide_slide", "dock_reveal_delay"] {
            let e = entries().into_iter().find(|e| e.field == f).unwrap();
            assert_eq!(e.needs, Needs::AutoHide, "{f}");
            assert_eq!(e.state(&shown), RowState::Inert, "{f} does nothing while the dock never hides");
        }
        assert_eq!(entries().into_iter().find(|e| e.field == "dock_autohide").unwrap().needs, Needs::DockOn);
    }

    #[test]
    fn what_is_for_windows_taskbar_needs_the_dock_off() {
        let off = Settings { dock_enabled: false, flyouts_enabled: false, taskbar_look: false, ..Default::default() };
        let on = Settings { flyouts_enabled: true, taskbar_look: true, taskbar_split: true, ..off.clone() };
        let dock = Settings { dock_enabled: true, ..on.clone() };
        for e in entries().into_iter().filter(|e| matches!(e.section, Section::Alerts | Section::Taskbar)) {
            let switch = matches!(e.field, "flyouts_enabled" | "taskbar_look");
            assert_eq!(e.state(&off) == RowState::Live, switch, "{}: only the two switches themselves while they are off", e.field);
            assert_eq!(e.state(&on), RowState::Live, "{}", e.field);
            assert_eq!(e.state(&dock), RowState::Inert, "{}: the Dock has its own", e.field);
            assert!(!e.needs.reason().is_empty());
        }
        let whole = Settings { taskbar_split: false, ..on };
        assert_eq!(entries().iter().find(|e| e.field == "taskbar_tray_hover").unwrap().state(&whole), RowState::Inert);
        let d = Settings::default();
        assert!(!d.flyouts_enabled && !d.taskbar_look, "off until the user turns them on");
    }

    /// Writes a control once with a value other than the current one.
    fn change_once(e: &Entry, s: &mut Settings) {
        match e.control {
            Control::Switch(get, set) => set(s, !get(s)),
            Control::Size(get, set) => set(s, DockSizePref::at_position((get(s).position() + 1) % (rf_win::dock::size_live::POSITIONS + 1))),
            Control::Steps(get, set, (lo, hi)) => {
                assert!((lo..=hi).contains(&get(s)));
                set(s, Some(if get(s) == lo { hi } else { lo }));
            }
            Control::Opacity(get, set) => set(s, Some(match get(s) { Some(v) => (v + 10) % 101, None => 70 })),
            Control::Magnify(get, set) => set(s, magnify_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::MaximizedBackdrop(get, set) => set(s, maximized_backdrop_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::Pick(get, set, choices) => set(s, choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::AppsWhere(get, set) => set(s, apps_where_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::Search(get, set) => set(s, search_choices().into_iter().map(|(v, _)| v).find(|v| *v != get(s)).unwrap()),
            Control::Color(get, set) => {
                assert_ne!(get(s), "#FFFFFF");
                set(s, "#FFFFFF".to_string());
            }
            Control::City(get, set) => {
                assert_ne!(get(s), "Erzincan");
                set(s, "Erzincan".to_string());
            }
            Control::Apps(get, set) => {
                assert_ne!(get(s), "chrome.exe");
                set(s, "chrome.exe".to_string());
            }
            Control::Calendar(get, set) => {
                assert_ne!(get(s), "https://example.com/c.ics");
                set(s, "https://example.com/c.ics".to_string());
            }
            Control::StartIcon(get, set) => {
                assert_ne!(get(s), "custom.png");
                set(s, "custom.png".to_string());
            }
        }
    }

    /// Every control written once, and the JSON of the settings before and after: exactly the entry's own field may differ. This ties
    /// a dropdown's or the city's closure to its entry, which the switches' test above cannot.
    #[test]
    fn every_control_changes_its_own_field_and_no_other() {
        let before = serde_json::to_value(Settings::default()).unwrap();
        let before = before.as_object().unwrap();
        for e in entries() {
            let mut s = Settings::default();
            change_once(&e, &mut s);
            let after = serde_json::to_value(&s).unwrap();
            let after = after.as_object().unwrap();
            let all: HashSet<&String> = before.keys().chain(after.keys()).collect();
            let changed: Vec<&String> = all.into_iter().filter(|k| before.get(*k) != after.get(*k)).collect();
            // (the Dock's style is made of two fields, see `style_of`: its control may write either)
            if e.field == "dock_backdrop_always" {
                let its_own = ["dock_backdrop_always", "dock_maximized_backdrop", "dock_reserve", "dock_autohide"];
                assert!(!changed.is_empty() && changed.iter().all(|k| its_own.contains(&k.as_str())), "the style changed {changed:?}");
                continue;
            }
            assert_eq!(changed.len(), 1, "{} changed {changed:?}", e.field);
            assert_eq!(changed[0], e.field, "the control of {} changed {}", e.field, changed[0]);
        }
    }

    #[test]
    fn the_dock_switch_has_its_texts_and_every_text_has_its_english_pair() {
        while_turkish(|| {
            let en: HashSet<&str> = crate::i18n_en::EN.iter().map(|(k, _)| *k).collect();
            let has = |text: &str| en.contains(text);
            for e in entries() {
                if e.field == "dock_enabled" {
                    assert_eq!(e.title, parts::switch_title());
                    assert_eq!(e.desc, Some(parts::switch_description()));
                }
                assert!(has(e.title), "no English for the title of {}", e.field);
                assert!(e.desc.is_none_or(has), "no English for the description of {}", e.field);
            }
            for sec in Section::ALL {
                assert!(has(sec.title()), "{sec:?}");
                assert!(has(sec.title_at(crate::settings::DockPosition::Right)), "{sec:?}");
            }
            for text in [intro(), Needs::DockOn.reason()] {
                assert!(has(text), "{text}");
            }
            for (_, l) in magnify_choices() {
                assert!(has(&l), "{l}");
            }
            for (_, l) in maximized_backdrop_choices() {
                assert!(has(&l), "{l}");
            }
            for (_, l) in apps_where_choices() {
                assert!(has(&l), "{l}");
            }
        });
    }

    #[test]
    fn the_switch_says_what_it_does_in_a_few_short_lines_with_the_old_names_in_them() {
        while_turkish(|| {
            let desc = entries().into_iter().find(|e| e.field == "dock_enabled").unwrap().desc.unwrap();
            assert!(desc.lines().count() >= 4);
            for word in ["Başlat", "arama", "denetim merkezi", "masaüstü", "tepsi simgeleri", "görev çubuğu", "Windows tuşu", "Alt+Tab"] {
                assert!(desc.contains(word), "the description lacks `{word}`");
            }
        });
    }

    /// The ignored apps row once shared the weather city's control, so its button opened the window "Hava durumu şehri" and its line
    /// said that no weather is shown.
    #[test]
    fn the_ignored_apps_row_has_a_control_of_its_own_and_not_the_weather_cities() {
        let all = entries();
        let apps = all.iter().find(|e| e.field == "dock_ignored_apps").expect("the ignored apps row");
        assert!(matches!(apps.control, Control::Apps(..)), "the row must not use the weather city's control");
        let city = all.iter().find(|e| e.field == "dock_weather_city").expect("the weather city row");
        assert!(matches!(city.control, Control::City(..)));
    }

    #[test]
    fn the_dock_switch_is_inert_while_rustyfiles_is_the_shell() {
        let all = entries();
        let dock = all.iter().find(|e| e.field == "dock_enabled").unwrap();
        let reserve = all.iter().find(|e| e.field == "dock_reserve").unwrap();
        let on = Settings { dock_enabled: true, ..Default::default() };
        assert_eq!(row_state(dock, &on, true), RowState::Inert);
        assert_eq!(row_state(reserve, &on, true), RowState::Live);
        assert_eq!(row_state(dock, &on, false), RowState::Live);
    }

    #[test]
    fn every_entry_has_texts_and_the_city_line_is_made_from_the_city() {
        while_turkish(|| {
            for e in entries() {
                assert!(!e.title.is_empty(), "{}", e.field);
                assert!(e.desc.is_some_and(|d| !d.is_empty()) || matches!(e.control, Control::City(..) | Control::Apps(..) | Control::Calendar(..)), "{} has no description", e.field);
                assert!(!e.id.is_empty());
            }
            assert!(!intro().is_empty());
            assert_eq!(city_line("  Erzincan "), "Erzincan");
            assert!(!city_line("   ").is_empty() && city_line("   ") != "   ");
        });
    }

    #[test]
    fn the_style_is_its_own_row_and_one_bar_picks_a_backdrop() {
        let all = entries();
        let style = all.iter().find(|e| e.field == "dock_backdrop_always").expect("the style entry");
        assert!(matches!(style.control, Control::Pick(..)), "the style is a choice, not a switch inside the backdrop's card");
        // choosing one bar while the backdrop is off gives it the merged glass, so the bar shows at once
        let mut s = Settings { dock_autohide: true, ..Default::default() };
        if let Control::Pick(get, set, _) = style.control {
            assert_eq!(get(&s), 0);
            set(&mut s, 2);
            assert_eq!(get(&s), 2);
            assert!(s.dock_backdrop_always);
            assert_eq!(s.dock_maximized_backdrop, crate::settings::DockMaximizedBackdrop::MergeBar);
            // auto hide stays as the user set it and the band is reserved for the bar
            assert!(s.dock_autohide);
            assert!(s.dock_reserve);
            // back to separate islands: no bar at a maximized window either (it was left on, and people saw one bar there)
            set(&mut s, 0);
            assert_eq!(get(&s), 0);
            assert!(!s.dock_backdrop_always);
            assert!(!s.dock_maximized_backdrop.is_on());
            // one bar only while a window is maximized keeps a look that was picked
            s.dock_maximized_backdrop = crate::settings::DockMaximizedBackdrop::Solid;
            assert_eq!(get(&s), 1);
            set(&mut s, 1);
            assert_eq!((s.dock_backdrop_always, s.dock_maximized_backdrop), (false, crate::settings::DockMaximizedBackdrop::Solid));
        }
        let p = Palette::light();
        let s = Settings { dock_enabled: true, ..Default::default() };
        let sections = grouped(&all).len();
        let extras = usize::from(parts::held_off_line(&s).is_some()) + crate::dock::weather_card::cards(&p, &s).len() + 2;
        let ungrouped = 1 + sections + all.len() + extras;
        assert_eq!(page(&p, &s, None, None, None, Vec::new()).len(), ungrouped, "every entry is a row of its own: the style is no longer drawn inside the backdrop's card");
        let off = Settings { dock_enabled: false, ..Default::default() };
        let off_extras = usize::from(parts::held_off_line(&off).is_some()) + crate::dock::weather_card::cards(&p, &off).len() + 2;
        assert_eq!(page(&p, &off, None, None, None, Vec::new()).len(), 1 + sections + all.len() + off_extras);
    }
}
