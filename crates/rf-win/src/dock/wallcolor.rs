//! The colours of the desktop's picture, for the dock's solid background ("Colours from the wallpaper"). The way is pywal's (MIT,
//! github.com/dylanaraps/pywal): the picture made small, cut down to 16 colours, the dock's made dark enough to be read on. Where
//! pywal takes the darkest colour, which on most pictures is all but black, this takes the one the picture is known by.
//!
//! WHICH PICTURE. The main monitor's. With a live wallpaper on it Windows' own picture is hidden: Wallpaper Engine's settings name the
//! wallpaper of each monitor, and each has a preview picture beside it.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// What is seen behind the icons of the main monitor.
#[derive(Clone, Debug, PartialEq)]
pub enum Source {
    Picture(PathBuf, Option<SystemTime>),
    Colour([u8; 3]),
}

/// The desktop's picture now (a few ms: not for the UI thread).
pub fn source() -> Option<Source> {
    use crate::desktop::{monitors, wallhost, wallpaper};
    let all = monitors::list();
    let (ix, main) = all.iter().enumerate().find(|(_, m)| m.primary)?;
    if wallhost::monitor_has_live_wallpaper(main.rect, &wallhost::active_wallpaper_rects()) {
        // (`\\.\DISPLAY1` is its Monitor0)
        let n = main.adapter_name.trim_start_matches(|c: char| !c.is_ascii_digit()).parse::<usize>().map_or(ix, |n| n.saturating_sub(1));
        if let Some(p) = engine_picture(n) {
            return Some(picture(p));
        }
    }
    let w = wallpaper::current(std::sync::Arc::new(crate::desktop::registry::SystemRegistry), &monitors::device_rects(&all));
    let own = w.monitors.iter().find(|m| m.rect == main.rect).or(w.monitors.first()).and_then(|m| m.picture.clone());
    Some(own.map_or(Source::Colour([w.background.0, w.background.1, w.background.2]), picture))
}

fn picture(p: PathBuf) -> Source {
    let at = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
    Source::Picture(p, at)
}

fn engine_picture(monitor: usize) -> Option<PathBuf> {
    let exe = windows_registry::CURRENT_USER.open(r"Software\WallpaperEngine").ok()?.get_string("installPath").ok()?;
    let config = std::fs::read_to_string(Path::new(&exe).parent()?.join("config.json")).ok()?;
    let file = engine_file(&config, monitor)?;
    let dir = file.parent()?;
    let project = std::fs::read_to_string(dir.join("project.json")).ok().and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok());
    let named = project.as_ref().and_then(|p| p["preview"].as_str()).map(|p| dir.join(p));
    named.into_iter().chain(["preview.jpg", "preview.gif", "preview.png"].map(|n| dir.join(n))).find(|p| p.is_file())
}

/// The wallpaper Wallpaper Engine's settings name for this monitor, or for the first one (one wallpaper over all of them).
pub fn engine_file(config: &str, monitor: usize) -> Option<PathBuf> {
    let v: serde_json::Value = serde_json::from_str(config).ok()?;
    // (one part per Windows user, by name; the only part with this in it is the one that is used)
    let chosen = v.as_object()?.values().find_map(|u| u["general"]["wallpaperconfig"]["selectedwallpapers"].as_object().filter(|s| !s.is_empty()))?;
    let one = chosen.get(&format!("Monitor{monitor}")).or_else(|| chosen.get("Monitor0")).or_else(|| chosen.values().next())?;
    one["file"].as_str().filter(|f| !f.is_empty()).map(PathBuf::from)
}

/// The dock's colour and the right island's (0xRRGGBB), from what [`source`] told. Reads and decodes the picture.
pub fn colours(source: &Source) -> anyhow::Result<[u32; 2]> {
    let pixels = match source {
        Source::Colour(c) => vec![*c],
        Source::Picture(p, _) => {
            // (the type from the bytes: Windows' own copy of a picture has no extension)
            let img = image::ImageReader::open(p)?.with_guessed_format()?.decode()?;
            img.thumbnail(160, 160).to_rgb8().pixels().map(|p| p.0).collect()
        }
    };
    Ok(pick(&palette(pixels, 16)))
}

/// At most `n` colours that stand for these pixels, each with how many it stands for: the box of colours with the longest side is cut
/// at its middle pixel until there are enough (median cut).
pub fn palette(pixels: Vec<[u8; 3]>, n: usize) -> Vec<([u8; 3], usize)> {
    let side = |b: &[[u8; 3]]| {
        (0..3)
            .map(|c| {
                let (lo, hi) = b.iter().fold((255, 0), |(lo, hi), p| (p[c].min(lo), p[c].max(hi)));
                (hi.saturating_sub(lo), c)
            })
            .max()
            .unwrap_or((0, 0))
    };
    if pixels.is_empty() {
        return Vec::new();
    }
    let mut boxes = vec![pixels];
    while boxes.len() < n {
        // (a box of many pixels before one of few: a speck of another colour does not take the cuts)
        let Some((ix, (len, c))) = boxes.iter().map(|b| side(b)).enumerate().filter(|(_, s)| s.0 > 0).max_by_key(|(i, s)| usize::from(s.0) * boxes[*i].len().ilog2().max(1) as usize) else { break };
        debug_assert!(len > 0);
        let mut b = boxes.swap_remove(ix);
        b.sort_unstable_by_key(|p| p[c]);
        // (between two different values, so that equal pixels stay together and neither half is empty)
        let mid = b[b.len() / 2][c];
        let mut at = b.partition_point(|p| p[c] < mid);
        if at == 0 {
            at = b.partition_point(|p| p[c] <= mid);
        }
        let rest = b.split_off(at);
        boxes.extend([b, rest]);
    }
    boxes
        .into_iter()
        .map(|b| {
            let sum = b.iter().fold([0u64; 3], |s, p| [s[0] + u64::from(p[0]), s[1] + u64::from(p[1]), s[2] + u64::from(p[2])]);
            (sum.map(|v| (v / b.len() as u64) as u8), b.len())
        })
        .collect()
}

/// The dock's colour, the one the picture is known by, and the right island's: another one of the picture, or the first made lighter
/// where the picture has only one.
pub fn pick(palette: &[([u8; 3], usize)]) -> [u32; 2] {
    let total = palette.iter().map(|p| p.1).sum::<usize>().max(1) as f32;
    let all: Vec<([f32; 3], f32)> = palette
        .iter()
        .map(|(c, n)| {
            let hsl = to_hsl(*c);
            let chroma = hsl[1] * (1.0 - (2.0 * hsl[2] - 1.0).abs());
            (hsl, (*n as f32 / total).sqrt() * (0.08 + chroma))
        })
        .collect();
    let best = |of: &dyn Fn(&[f32; 3]) -> bool| all.iter().filter(|(c, _)| of(c)).max_by(|a, b| a.1.total_cmp(&b.1)).copied();
    let Some((dock, weight)) = best(&|_| true) else { return [0x20_20_20; 2] };
    let apart = |c: &[f32; 3]| {
        let d = (c[0] - dock[0]).abs();
        d.min(1.0 - d) > 0.09 && c[1] > 0.12
    };
    let island = best(&apart).filter(|(_, w)| dock[1] > 0.12 && *w > weight * 0.12).map_or([dock[0], dock[1], dark(dock)[2] + 0.12], |(c, _)| dark(c));
    [to_rgb(dark(dock)), to_rgb(island)]
}

/// The same colour, dark enough for white text and icons and not as loud.
fn dark(c: [f32; 3]) -> [f32; 3] {
    [c[0], c[1].min(0.55), c[2].clamp(0.14, 0.25)]
}

fn to_hsl(c: [u8; 3]) -> [f32; 3] {
    let [r, g, b] = c.map(|v| f32::from(v) / 255.0);
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let (l, d) = ((hi + lo) / 2.0, hi - lo);
    if d <= f32::EPSILON {
        return [0.0, 0.0, l];
    }
    let s = d / (1.0 - (2.0 * l - 1.0).abs());
    let h = if hi == r { (g - b) / d } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    [(h / 6.0).rem_euclid(1.0), s.min(1.0), l]
}

fn to_rgb([h, s, l]: [f32; 3]) -> u32 {
    let a = s * l.min(1.0 - l);
    let part = |n: f32| {
        let k = (n + h * 12.0) % 12.0;
        ((l - a * (k - 3.0).min(9.0 - k).clamp(-1.0, 1.0)) * 255.0).round() as u32
    };
    part(0.0) << 16 | part(8.0) << 8 | part(4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(c: u32) -> [u32; 3] {
        [c >> 16, c >> 8 & 255, c & 255]
    }

    #[test]
    fn a_colour_goes_to_hue_and_back() {
        for c in [0x1E3A5Fu32, 0xD97757, 0x2EA043, 0x808080, 0x000000, 0xFFFFFF, 0xFF00FF] {
            let back = to_rgb(to_hsl(parts(c).map(|v| v as u8)));
            assert!(parts(c).iter().zip(parts(back)).all(|(a, b)| a.abs_diff(b) <= 1), "{c:06X} {back:06X}");
        }
    }

    #[test]
    fn the_palette_counts_every_pixel_and_keeps_flat_pictures_in_few_colours() {
        let two: Vec<_> = std::iter::repeat_n([200, 30, 30], 700).chain(std::iter::repeat_n([20, 40, 160], 300)).collect();
        let mut p = palette(two, 16);
        p.sort_by_key(|c| c.1);
        assert_eq!(p, [([20, 40, 160], 300), ([200, 30, 30], 700)]);
        let many: Vec<_> = (0..5000u32).map(|i| [(i % 251) as u8, (i % 83) as u8, (i % 199) as u8]).collect();
        let p = palette(many, 16);
        assert_eq!((p.len(), p.iter().map(|c| c.1).sum::<usize>()), (16, 5000));
        assert!(palette(Vec::new(), 16).is_empty());
    }

    #[test]
    fn the_dock_takes_the_pictures_colour_dark_and_the_island_another() {
        // a blue sky, a little sand, much grey
        let [dock, island] = pick(&[([90, 150, 230], 500), ([190, 140, 60], 200), ([120, 120, 120], 900)]);
        let ([dr, _, db], [ir, _, ib]) = (parts(dock), parts(island));
        assert!(db > dr && ir > ib, "{dock:06X} {island:06X}");
        for c in [dock, island] {
            assert!(parts(c).iter().max().unwrap() < &110, "dark enough for white text: {c:06X}");
        }
        // a grey picture stays grey, and its island can still be told from the dock
        let [a, b] = pick(&[([128, 128, 128], 10), ([20, 20, 20], 10)]);
        assert!(parts(a).iter().all(|v| *v == a & 255) && b > a);
        assert_eq!(pick(&[]), [0x20_20_20; 2]);
    }

    #[test]
    fn wallpaper_engines_settings_name_each_monitors_wallpaper() {
        let c = r#"{"?installdirectory":"x","someone":{"general":{"wallpaperconfig":{"selectedwallpapers":{"Monitor0":{"file":"C:/w/1/a.mp4"},"Monitor1":{"file":"C:/w/2/scene.pkg"}}}}}}"#;
        assert_eq!(engine_file(c, 1), Some("C:/w/2/scene.pkg".into()));
        assert_eq!(engine_file(c, 7), Some("C:/w/1/a.mp4".into()));
        assert_eq!((engine_file("{}", 0), engine_file("no", 0)), (None, None));
    }

    /// `cargo test -p rf-win this_desktops_colours -- --nocapture`
    #[test]
    fn this_desktops_colours() {
        let t = std::time::Instant::now();
        let s = source();
        let c = s.as_ref().map(|s| colours(s).map(|c| c.map(|c| format!("{c:06X}"))));
        println!("Load {{ colores {c:?} en {:?}", t.elapsed());
    }
}
