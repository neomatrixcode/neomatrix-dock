//! Tries the shape of Windows' own taskbar for some seconds and puts it back:
//! `cargo run -p rf-win --example taskbar_look_probe -- [seconds] [split] [center] [margins] [clear] [clock]`. RoundedTB and TaskbarX have to be closed.

#[cfg(windows)]
fn main() {
    use rf_win::taskbar_look::{Look, Shaper};
    rf_win::desktop::monitors::make_process_per_monitor_aware();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |w: &str| args.iter().any(|a| a == w);
    let secs = args.iter().find_map(|a| a.parse().ok()).unwrap_or(10);
    let gap = if has("margins") { 4 } else { 0 };
    let look = Look { radius: 10, margin_ends: gap, margin_edge: gap, margin_inner: gap, split: has("split"), center: has("center"), clear: if has("clear") { 15 } else { 0 }, clock_only: has("clock"), fill_maximized: true, fill_switching: true, ..Default::default() };
    println!("{look:?} for {secs} s");
    let shaper = Shaper::start(look);
    std::thread::sleep(std::time::Duration::from_secs(secs));
    shaper.finish(std::time::Duration::from_secs(2));
    println!("put back");
}

#[cfg(not(windows))]
fn main() {}
