//! The Start panel's other layout, "groups and blocks" (`Settings::dock_start_layout`): the pinned apps in named groups the user makes,
//! each a card of tiles, and the installed apps by category. This is the pure part: what the pin file says about groups and what a drop
//! does to it, which category an app is in, the measures of the cards and where an arrow key goes.
//!
//! A group is a name on each of its pins ([`super::startpins::Pin::group`]) and a place in the file's list of groups. The first group
//! also holds every pin without a group (or with one that is gone), so the file of the classic layout needs no conversion, and the
//! classic layout reads this one's file as if the groups were not there.

use super::startpins::{Pin, PinFile, same_id};
use crate::apps::App;

// ---------------------------------------------------------------- the groups

impl PinFile {
    /// The groups in their order. `first` is the first one's name while the user has made none.
    pub fn group_names(&self, first: &str) -> Vec<String> {
        if self.groups.is_empty() { vec![first.to_string()] } else { self.groups.clone() }
    }

    /// The group (its place among [`PinFile::group_names`]) the pin at `pos` is in.
    pub fn group_of(&self, pos: usize) -> usize {
        self.pins.get(pos).and_then(|p| p.group.as_ref()).and_then(|g| self.groups.iter().position(|n| n == g)).unwrap_or(0)
    }

    /// The tiles (`startdrag::tiles`) of each group, by their place in `tiles`.
    pub fn tiles_by_group(&self, tiles: &[Vec<usize>]) -> Vec<Vec<usize>> {
        let mut out = vec![Vec::new(); self.groups.len().max(1)];
        for (t, tile) in tiles.iter().enumerate() {
            if let Some(&p) = tile.first() {
                out[self.group_of(p)].push(t);
            }
        }
        out
    }

    /// Writes down what was only understood: the first group's name, and the group of every pin. Needed before the order of the groups
    /// or a name changes, else a pin without a group would change group with them.
    fn settle(&mut self, first: &str) {
        let of: Vec<usize> = (0..self.pins.len()).map(|i| self.group_of(i)).collect();
        self.groups = self.group_names(first);
        for (p, g) in self.pins.iter_mut().zip(of) {
            p.group = Some(self.groups[g].clone());
        }
    }

    /// A tile goes into `group`, before the tile `before` or, with `None`, at the group's end.
    pub fn move_tile(&mut self, first: &str, tiles: &[Vec<usize>], tile: usize, group: usize, before: Option<usize>) -> bool {
        let Some(moved) = tiles.get(tile).filter(|t| !t.is_empty()) else { return false };
        if before == Some(tile) || group >= self.groups.len().max(1) {
            return false;
        }
        self.settle(first);
        let name = self.groups[group].clone();
        let at = before.and_then(|b| tiles.get(b)).and_then(|t| t.first()).copied();
        let mut taken = Vec::with_capacity(moved.len());
        let mut out = Vec::with_capacity(self.pins.len());
        for &p in moved {
            if let Some(pin) = self.pins.get(p) {
                taken.push(Pin { group: Some(name.clone()), ..pin.clone() });
            }
        }
        for (i, pin) in self.pins.iter().enumerate() {
            if Some(i) == at {
                out.append(&mut taken);
            }
            if !moved.contains(&i) {
                out.push(pin.clone());
            }
        }
        // (only the order inside a group is seen, so the end of the file is the end of the group)
        out.append(&mut taken);
        self.pins = out;
        true
    }

    /// The app of tile `from` joins tile `onto` in a folder, which stays in `onto`'s group. `name` is a new folder's.
    pub fn join_tiles(&mut self, first: &str, tiles: &[Vec<usize>], from: usize, onto: usize, name: &str) -> bool {
        let (Some(&[p]), Some(&target)) = (tiles.get(from).map(Vec::as_slice), tiles.get(onto).and_then(|t| t.first())) else { return false };
        if from == onto {
            return false;
        }
        self.settle(first);
        self.pins[p].group = self.pins[target].group.clone();
        super::startdrag::group_onto(&mut self.pins, tiles, from, onto, name)
    }

    /// Pins `app` at the end of `group`; one that is pinned elsewhere moves there (out of its folder).
    pub fn pin_in(&mut self, first: &str, app: &App, group: usize) -> bool {
        if group >= self.groups.len().max(1) {
            return false;
        }
        self.settle(first);
        self.unpin(&app.id);
        super::startdrag::tidy_folders(&mut self.pins);
        let name = self.groups[group].clone();
        self.pins.push(Pin { group: Some(name), ..Pin::of(app) });
        true
    }

    /// Whether `id` is pinned in `group`.
    pub fn is_in_group(&self, id: &str, group: usize) -> bool {
        self.pins.iter().position(|p| same_id(&p.id, id)).is_some_and(|i| self.group_of(i) == group)
    }

    /// A new, empty group at the end, called `base` or `base 2` and so on. Its place.
    pub fn add_group(&mut self, first: &str, base: &str) -> usize {
        self.settle(first);
        let free = |n: &String| !self.groups.contains(n);
        let name = std::iter::once(base.to_string()).chain((2..).map(|i| format!("{base} {i}"))).find(free).unwrap_or_default();
        self.groups.push(name);
        self.groups.len() - 1
    }

    /// A name that is empty or another group's is not taken.
    pub fn rename_group(&mut self, first: &str, group: usize, name: &str) -> bool {
        let name = name.trim();
        let names = self.group_names(first);
        if name.is_empty() || group >= names.len() || names.iter().any(|n| n == name) {
            return false;
        }
        self.settle(first);
        let old = std::mem::replace(&mut self.groups[group], name.to_string());
        for p in self.pins.iter_mut().filter(|p| p.group.as_deref() == Some(old.as_str())) {
            p.group = Some(name.to_string());
        }
        true
    }

    /// Removes a group; its apps stay pinned, in the first of the others. The last group stays.
    pub fn remove_group(&mut self, first: &str, group: usize) -> bool {
        if self.groups.len() < 2 || group >= self.groups.len() {
            return false;
        }
        self.settle(first);
        let old = self.groups.remove(group);
        let to = self.groups[0].clone();
        for p in self.pins.iter_mut().filter(|p| p.group.as_deref() == Some(old.as_str())) {
            p.group = Some(to.clone());
        }
        true
    }

    /// Puts a group in another's place.
    pub fn move_group(&mut self, first: &str, from: usize, to: usize) -> bool {
        if from == to || from >= self.groups.len() || to >= self.groups.len() {
            return false;
        }
        self.settle(first);
        let g = self.groups.remove(from);
        self.groups.insert(to, g);
        true
    }
}

// ---------------------------------------------------------------- the categories

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Dev,
    Design,
    Office,
    System,
    Media,
    Games,
    Internet,
}

impl Category {
    pub const ALL: [Category; 7] = [Category::Dev, Category::Design, Category::Office, Category::System, Category::Media, Category::Games, Category::Internet];

    /// The word the pin file keeps for an app the user has put in a category.
    pub fn key(self) -> &'static str {
        match self {
            Category::Dev => "dev",
            Category::Design => "design",
            Category::Office => "office",
            Category::System => "system",
            Category::Media => "media",
            Category::Games => "games",
            Category::Internet => "internet",
        }
    }

    pub fn from_key(key: &str) -> Option<Category> {
        Category::ALL.into_iter().find(|c| c.key() == key)
    }
}

/// The words that tell a category, looked for in the app's name and id (lower case, no accents, everything that is no letter or digit a
/// space). The first list with a hit decides, so the narrow ones come first. A space at an end is the end of a word.
const RULES: &[(Category, &[&str])] = &[
    (Category::System, &[" uninstall", " desinstala", " unins000 "]),
    (Category::Office, &[" microsoft office ", " microsoft microsoftofficehub", " onenote "]),
    (Category::Design, &["wallpaper engine", " blend for "]),
    (Category::Media, &[
        " spotify", " qobuz", " tidal ", " deezer", " foobar", " vlc ", " potplayer", " mpv ", " itunes", " apple tv ", " netflix", " media player ", " dolby ", " equalizer", " soundswitch", " trumpet", " audio ", " audacity", " music ", " groove ",
        "grabadora de voz", " soundrecorder", " davinci", " fairlight", " blackmagic", " obs ", " obs studio", " meld studio", " handbrake", " plex ", " kodi ", " vtube", "nvidia broadcast", " shotcut", " kdenlive", " premiere", " after effects", " capcut", " ableton", " fl studio", " reaper ", " winamp",
    ]),
    (Category::Games, &[
        " steam ", " rungameid ", " epic games ", " gog ", " gogcom ", " ea ", " electronic arts ", " ubisoft", " xbox", " game bar ", " geforcenow ", " battle net ", " riot ", " minecraft", " roblox", " playstation", " remote play ", " chiaki", " ds4windows ", " dlss ", " xmodhub ",
        " yuzu", " ryujinx", " cemu ", " retroarch", " pcsx", " rpcs3", " mario ", " zelda ", " cyberpunk", " hitman ", " metro exodus ", " tomb raider ", " forza ", " fortnite", " valorant", " call of duty", " witcher", " elden ring", " grand theft auto ", " red dead ", " solitaire",
    ]),
    (Category::Design, &[
        " photoshop", " illustrator", " indesign", " lightroom", " figma", " sketch ", " blender", " inkscape", " gimp", " krita", " paint", " fotos ", " photos ", " imaging edge ", " recorte", " snipping", " screensketch", " sharex", " canva ", " autocad", " 3d ", " rive ", " riveeditor", " coreldraw", " affinity", " irfanview", " freecad",
    ]),
    (Category::Dev, &[
        " visual studio", " visualstudio", " vs 20", " developer ", " git ", " github", " gitlab", " fork ", " python", " node js ", " nvm ", " docker", " sublime ", " notepad ++", " android studio ", " arduino", " cmake", " msys2 ", " cygwin", " perl ", " cpan ", " strawberry ", " ruby ", " sql ", " ssms ", " pgadmin", " postgresql ", " dbeaver", " heidisql",
        " jetbrains", " intellij", " pycharm", " webstorm", " rustrover", " xcode ", " rest client ", " postman", " insomnia", " inno setup ", " windbg", " windows kits ", " debug", " opencode ", " antigravity ", " cursor ", " claude ", " ubuntu ", " debian ", " wsl", " powershell", " command prompt ", "simbolo del sistema", " terminal ", " conemu", " warp ", " texlive ", " tex live ",
        " software development kit ", " sdk ", " packet tracer ", " tn3270 ", " hercules", " openssl ", " vctl ", " raspberry ", " java ", " appverif ", " pe viewer ", " unity ", " unreal ",
    ]),
    (Category::Office, &[
        " word ", " excel ", " powerpoint ", " outlook ", " libreoffice", " openoffice", " acrobat", " pdf", " notion ", " obsidian", " evernote", " calendar", " mail ", " correo ", " calculator ", " calculadora ", " windowscalculator", " notas ", " stickynotes ", " bloc de notas ", " notepad ", " wordpad ", " diot", " contpaq", " factur", " quicken", " cs time ", " fax ", " todo ",
    ]),
    (Category::Internet, &[
        " chrome ", " firefox", " nightly ", " microsoft edge ", " msedge ", " opera ", " brave", " vivaldi", " safari ", " internet explorer ", " tor browser ", " navegacion privada ", " privatebrowsing", " whatsapp", " telegram", " discord", " slack ", " zoom ", " teams ", " skype", " signal ", " thunderbird", " filezilla", " winscp", " putty", " openvpn", " wireguard",
        " anyconnect ", " vpn ", " wireshark", " nmap ", " speedtest", " wifi", " nearby", " enlace movil ", " yourphone ", " torrent", " qbittorrent", " authy ", " bingweather ", " windowsmaps ",
    ]),
];

/// Lower case, the accents of Spanish and its neighbours off, one space for whatever else is not a letter or a digit, and a space at
/// both ends.
fn words_of(name: &str, id: &str) -> String {
    let mut out = String::with_capacity(name.len() + id.len() + 3);
    out.push(' ');
    for c in name.chars().chain(['\n']).chain(id.chars()).flat_map(char::to_lowercase) {
        let c = match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c if c.is_alphanumeric() || c == '+' => c,
            _ => ' ',
        };
        if c != ' ' || !out.ends_with(' ') {
            out.push(c);
        }
    }
    if !out.ends_with(' ') {
        out.push(' ');
    }
    out
}

/// The category of an app by its name and id. What no rule knows is a tool of the system when Windows brought it, else `None`: it is in
/// "All apps" and nowhere else until the user puts it somewhere.
pub fn classify(name: &str, id: &str) -> Option<Category> {
    let words = words_of(name, id);
    if let Some((c, _)) = RULES.iter().find(|(_, list)| list.iter().any(|w| words.contains(w))) {
        return Some(*c);
    }
    // (the known folders System32, SysWOW64 and Windows, the shell's own items, and the Start menu's folders of tools)
    const OURS: &[&str] = &[" 1ac14e77 ", " d65231b0 ", " f38bf404 ", " microsoft windows ", " microsoftwindows ", " windows immersivecontrolpanel", " administrative tools ", " system tools ", " accessibility ", " cw5n1h2txyewy ", " 8wekyb3d8bbwe "];
    const TOOLS: &[&str] = &[
        " 7 zip ", " winrar", " afterburner", " rivatuner", " nvidia", " fancontrol", " hyperx", " system informer ", " systeminformer", " lockhunter", " virtualbox ", " vmware ", " hyper v ", " qtemu ", " cdrt", " disk ", " driver", " benchmark ", " monitor ", " everything ", " cpu z ", " gpu z ", " hwinfo", " unlocktool ", " formatter ", " samfw",
    ];
    OURS.iter().chain(TOOLS).any(|w| words.contains(w)).then_some(Category::System)
}

/// [`classify`], unless the user has put the app somewhere.
pub fn category_of(file: &PinFile, app: &App) -> Option<Category> {
    file.cats.get(&app.id.to_lowercase()).and_then(|k| Category::from_key(k)).or_else(|| classify(&app.name, &app.id))
}

// ---------------------------------------------------------------- the measures

/// The bar at the left, the column at the right, the room around and between.
pub const SIDE_W: f32 = 64.0;
pub const RIGHT_W: f32 = 244.0;
pub const PAD: f32 = 16.0;
pub const GAP: f32 = 12.0;
/// A group's card: the room inside its edge, its title, a tile's height.
pub const CARD_PAD: f32 = 8.0;
pub const CARD_HEAD: f32 = 30.0;
pub const TILE_H: f32 = 78.0;
/// Rows a card has at most while it can still grow wider.
const CARD_ROWS: usize = 2;

const PANEL: (f32, f32) = (1040.0, 620.0);
/// Under this width the middle has no room for two cards.
const MIN_W: f32 = 720.0;

/// The panel's width and greatest height at `percent` of its usual size.
pub fn panel_size(percent: u8) -> (f32, f32) {
    let p = f32::from(percent.clamp(70, 145)) / 100.0;
    ((PANEL.0 * p).round().max(MIN_W), (PANEL.1 * p).round())
}

/// The middle part of a panel `w` wide: its width, how many of the smallest cards stand side by side in it, and how wide one is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub w: f32,
    pub units: usize,
    pub unit: f32,
}

pub fn area(panel_w: f32) -> Area {
    let w = (panel_w - SIDE_W - RIGHT_W - 2.0 * PAD).max(160.0);
    let units = (((w + GAP) / (150.0 + GAP)) as usize).max(1);
    Area { w, units, unit: (w - GAP * (units - 1) as f32) / units as f32 }
}

impl Area {
    /// How many units wide the card of a group of `tiles` is: the fewest that keep it at two rows with its "+", two tiles to a unit.
    pub fn span(self, tiles: usize) -> usize {
        (tiles + 1).div_ceil(2 * CARD_ROWS).clamp(1, self.units)
    }

    pub fn card_w(self, span: usize) -> f32 {
        self.unit * span as f32 + GAP * (span.max(1) - 1) as f32
    }

    pub fn tile_w(self, span: usize) -> f32 {
        // (whole pixels: rounded up, the last of a row would go to the next)
        ((self.card_w(span) - 2.0 * CARD_PAD) / (2 * span) as f32).floor()
    }

    /// The cards in rows, in their order: a card that does not fit in what is left of a row begins the next.
    pub fn rows(self, spans: &[usize]) -> Vec<Vec<usize>> {
        let mut out: Vec<Vec<usize>> = Vec::new();
        let mut left = 0;
        for (i, &s) in spans.iter().enumerate() {
            if s > left || out.is_empty() {
                out.push(Vec::new());
                left = self.units;
            }
            if let Some(row) = out.last_mut() {
                row.push(i);
            }
            left -= s.min(left);
        }
        out
    }
}

// ---------------------------------------------------------------- the keyboard

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// A box on the panel: left, top, width, height.
pub type Rect4 = [f32; 4];

/// The one of `to` an arrow leads to from `from`: the nearest that lies that way. Left and right keep to the row while it has one that
/// way; up and down take what is close beside before what is far straight ahead.
pub fn nearest(from: Rect4, to: &[Rect4], dir: Dir) -> Option<usize> {
    let vertical = matches!(dir, Dir::Up | Dir::Down);
    let sign = if matches!(dir, Dir::Up | Dir::Left) { -1.0 } else { 1.0 };
    // (the axis moved along, and the one across it)
    let span = |r: Rect4, along: bool| if along == vertical { (r[1], r[1] + r[3]) } else { (r[0], r[0] + r[2]) };
    let mid = |(a, b): (f32, f32)| (a + b) / 2.0;
    let mut best: Option<((bool, f32), usize)> = None;
    for (i, &r) in to.iter().enumerate() {
        let ahead = (mid(span(r, true)) - mid(span(from, true))) * sign;
        if ahead < 6.0 {
            continue;
        }
        let ((a0, a1), (b0, b1)) = (span(from, false), span(r, false));
        let beside = (b0 - a1).max(a0 - b1).max(0.0);
        let score = (!vertical && beside > 0.0, ahead + 4.0 * beside + 0.2 * (mid((a0, a1)) - mid((b0, b1))).abs());
        if best.is_none_or(|(s, _)| score < s) {
            best = Some((score, i));
        }
    }
    best.map(|(_, i)| i)
}

/// The same in a list whose entries stand at `(row, column)`, in order: `None` leaves the list on that side.
pub fn list_step(at: &[(usize, usize)], from: usize, dir: Dir) -> Option<usize> {
    let &(row, col) = at.get(from)?;
    match dir {
        Dir::Left => from.checked_sub(1).filter(|&i| at[i].0 == row),
        Dir::Right => Some(from + 1).filter(|&i| at.get(i).is_some_and(|p| p.0 == row)),
        Dir::Up => {
            let near = at[..from].iter().rev().find(|p| p.0 < row)?.0;
            at[..from].iter().rposition(|p| p.0 == near && p.1 <= col)
        }
        Dir::Down => {
            let near = at[from..].iter().find(|p| p.0 > row)?.0;
            at.iter().rposition(|p| p.0 == near && p.1 <= col)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::startdrag::tiles;
    use super::*;

    const FIRST: &str = "Favorites";

    fn app(id: &str) -> App {
        App { id: id.into(), name: id.into() }
    }

    fn file(ids: &[&str]) -> PinFile {
        let mut f = PinFile { seeded: true, ..PinFile::default() };
        for id in ids {
            f.pin(&app(id));
        }
        f
    }

    fn all_tiles(f: &PinFile) -> Vec<Vec<usize>> {
        tiles(&f.pins, &(0..f.pins.len()).collect::<Vec<_>>())
    }

    /// The groups as text: `Favorites: a b | Work: c`.
    fn say(f: &PinFile) -> String {
        let t = all_tiles(f);
        let by = f.tiles_by_group(&t);
        let line = |g: &Vec<usize>| g.iter().map(|&i| t[i].iter().map(|&p| f.pins[p].id.as_str()).collect::<Vec<_>>().join("+")).collect::<Vec<_>>().join(" ");
        f.group_names(FIRST).iter().zip(&by).map(|(n, g)| format!("{n}: {}", line(g)).trim_end().to_string()).collect::<Vec<_>>().join(" | ")
    }

    #[test]
    fn a_file_without_groups_is_one_group_and_stays_as_it_was_on_disk() {
        let f = file(&["a", "b"]);
        assert_eq!(say(&f), "Favorites: a b");
        assert!(!f.to_json().contains("group"), "the classic layout's file does not change");
        assert_eq!(PinFile::parse(&f.to_json()), Some(f));
    }

    #[test]
    fn tiles_move_inside_a_group_and_between_groups() {
        let mut f = file(&["a", "b", "c", "d"]);
        let work = f.add_group(FIRST, "Work");
        assert_eq!(say(&f), "Favorites: a b c d | Work:");
        assert!(f.move_tile(FIRST, &all_tiles(&f), 1, work, None));
        assert!(f.move_tile(FIRST, &all_tiles(&f), 0, work, None));
        assert_eq!(say(&f), "Favorites: c d | Work: b a");
        // before a tile of its own group, both ways
        let t = all_tiles(&f);
        let tile = |f: &PinFile, id: &str| t.iter().position(|t| f.pins[t[0]].id == id).unwrap();
        let (a, b, d, c) = (tile(&f, "a"), tile(&f, "b"), tile(&f, "d"), tile(&f, "c"));
        let mut g = f.clone();
        assert!(g.move_tile(FIRST, &t, a, work, Some(b)));
        assert_eq!(say(&g), "Favorites: c d | Work: a b");
        assert!(f.move_tile(FIRST, &t, d, 0, Some(c)));
        assert_eq!(say(&f), "Favorites: d c | Work: b a");
        assert!(!f.move_tile(FIRST, &t, a, work, Some(a)), "onto itself");
        assert!(!f.move_tile(FIRST, &t, a, 7, None), "a group that is not there");
        assert_eq!(PinFile::parse(&f.to_json()), Some(f), "groups survive the file");
    }

    #[test]
    fn a_folder_moves_whole_and_an_app_that_joins_one_takes_its_group() {
        let mut f = file(&["a", "b", "c"]);
        let work = f.add_group(FIRST, "Work");
        assert!(f.move_tile(FIRST, &all_tiles(&f), 2, work, None));
        assert!(f.join_tiles(FIRST, &all_tiles(&f), 0, 2, "Folder"));
        assert_eq!(say(&f), "Favorites: b | Work: c+a");
        let t = all_tiles(&f);
        let folder = t.iter().position(|t| t.len() == 2).unwrap();
        assert!(f.move_tile(FIRST, &t, folder, 0, None));
        assert_eq!(say(&f), "Favorites: b c+a | Work:");
        let t = all_tiles(&f);
        assert!(!f.join_tiles(FIRST, &t, 1, 0, "X"), "a folder does not go into a folder");
        assert_eq!(say(&f), "Favorites: b c+a | Work:");
    }

    #[test]
    fn groups_are_renamed_moved_and_removed_without_losing_an_app() {
        let mut f = file(&["a", "b", "c"]);
        assert!(f.rename_group(FIRST, 0, " Mine "));
        assert_eq!(say(&f), "Mine: a b c");
        let (w, w2) = (f.add_group(FIRST, "Work"), f.add_group(FIRST, "Work"));
        assert_eq!(f.groups, ["Mine", "Work", "Work 2"]);
        assert!(!f.rename_group(FIRST, w, "Mine") && !f.rename_group(FIRST, w, "  "));
        assert!(f.pin_in(FIRST, &app("a"), w), "pinned already: it moves");
        assert!(f.pin_in(FIRST, &app("z"), w2));
        assert!(f.is_in_group("Z", w2) && !f.is_in_group("z", w) && !f.is_in_group("nobody", 0));
        assert_eq!(say(&f), "Mine: b c | Work: a | Work 2: z");
        assert!(f.move_group(FIRST, 2, 0));
        assert_eq!(say(&f), "Work 2: z | Mine: b c | Work: a");
        assert!(f.remove_group(FIRST, 0));
        assert_eq!(say(&f), "Mine: b c z | Work: a", "in the file's order");
        assert!(f.remove_group(FIRST, 1));
        assert!(!f.remove_group(FIRST, 0), "the last one stays");
        // an app pinned from elsewhere (the Dock's menu) has no group: the first one
        f.pin(&app("new"));
        assert!(f.is_in_group("new", 0));
    }

    #[test]
    fn apps_are_sorted_into_categories_by_name_and_id() {
        use Category::*;
        let sys = r"{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\";
        for (name, id, want) in [
            ("Visual Studio Code", "Microsoft.VisualStudioCode", Some(Dev)),
            ("Fork", "velopack.Fork", Some(Dev)),
            ("Samples", r"{7C5A40EF}\MSI Afterburner\SDK\Samples", Some(Dev)),
            ("Docker Desktop", "Docker.DockerForWindows.Settings", Some(Dev)),
            ("Excel", "Microsoft.Office.EXCEL.EXE.15", Some(Office)),
            ("Database Compare", "Microsoft.Office.DATABASECOMPARE.EXE.15", Some(Office)),
            ("Calculadora", "Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", Some(Office)),
            ("Dolby Access", "DolbyLaboratories.DolbyAccess_rz1tebttyb220!App", Some(Media)),
            ("Spotify", "SpotifyAB.SpotifyMusic_zpdnekdrzrea0!Spotify", Some(Media)),
            ("Among Us", "steam://rungameid/945360", Some(Games)),
            ("Wallpaper Engine", "steam://rungameid/431960", Some(Design)),
            ("Edit", r"{6D809377}\Sony\Imaging Edge\Edit.exe", Some(Design)),
            ("Paint", r"{1AC14E77}\mspaint.exe", Some(Design)),
            ("Google Chrome", "Chrome", Some(Internet)),
            ("Navegación privada con Firefox", "308046B0AF4A39CB;PrivateBrowsingAUMID", Some(Internet)),
            ("Desinstalar SoundSwitch", r"C:\x\unins000.exe", Some(System)),
            ("Lupa", &format!("{sys}magnify.exe"), Some(System)),
            ("System Informer", "SystemInformer", Some(System)),
            ("Aladin", r"{6D809377}\Aladin\Aladin.exe", None),
        ] {
            assert_eq!(classify(name, id), want, "{name} ({id})");
        }
        let mut f = file(&[]);
        f.cats.insert("chrome".into(), "dev".into());
        assert_eq!(category_of(&f, &App { id: "Chrome".into(), name: "Google Chrome".into() }), Some(Dev), "the user's word goes before the rules");
        assert_eq!(PinFile::parse(&f.to_json()), Some(f));
        for c in Category::ALL {
            assert_eq!(Category::from_key(c.key()), Some(c));
        }
    }

    #[test]
    fn the_cards_fill_the_middle_at_every_size() {
        for p in [70u8, 85, 100, 115, 130, 145] {
            let a = area(panel_size(p).0);
            assert!(a.units >= 2 && a.unit >= 140.0, "{p} %: {a:?}");
            assert!((a.card_w(a.units) - a.w).abs() < 0.01);
            for n in 0..40 {
                let s = a.span(n);
                assert!((1..=a.units).contains(&s) && a.tile_w(s) >= 60.0 && a.tile_w(s) * (2 * s) as f32 <= a.card_w(s) - 2.0 * CARD_PAD);
                assert!((n + 1).div_ceil(2 * s) <= 2 || s == a.units, "{n} tiles");
            }
        }
        let a = area(panel_size(100).0);
        assert_eq!(a.units, 4);
        assert_eq!([0, 3, 4, 7, 8, 11, 12, 30].map(|n| a.span(n)), [1, 1, 2, 2, 3, 3, 4, 4]);
        assert_eq!(a.rows(&[3, 1, 2, 3, 4, 1]), [vec![0, 1], vec![2], vec![3], vec![4], vec![5]]);
        assert!(a.rows(&[]).is_empty());
    }

    #[test]
    fn the_arrows_go_to_the_nearest_thing_that_way() {
        // two rows of three, and a tall column at the right
        let r = [[0., 0., 10., 10.], [20., 0., 10., 10.], [40., 0., 10., 10.], [0., 20., 10., 10.], [20., 20., 10., 10.], [80., 0., 20., 8.], [80., 20., 20., 10.]];
        let go = |i: usize, d| nearest(r[i], &r, d);
        assert_eq!(go(0, Dir::Right), Some(1));
        assert_eq!(go(1, Dir::Down), Some(4));
        assert_eq!(go(2, Dir::Down), Some(4), "nothing under it: the nearest beside");
        assert_eq!(go(4, Dir::Right), Some(6), "its own row before the nearer one above");
        assert_eq!(go(0, Dir::Up), None);
        assert_eq!(go(3, Dir::Left), None);
        // a list with a header line between rows 1 and 3
        let l = [(0, 0), (0, 1), (0, 2), (1, 0), (3, 0), (3, 1)];
        assert_eq!(list_step(&l, 2, Dir::Down), Some(3));
        assert_eq!(list_step(&l, 3, Dir::Down), Some(4));
        assert_eq!(list_step(&l, 5, Dir::Up), Some(3));
        assert_eq!(list_step(&l, 3, Dir::Right), None);
        assert_eq!(list_step(&l, 0, Dir::Up), None);
        assert_eq!(list_step(&l, 1, Dir::Left), Some(0));
        assert_eq!(list_step(&l, 5, Dir::Down), None);
        assert_eq!(list_step(&[], 0, Dir::Down), None);
    }
}
