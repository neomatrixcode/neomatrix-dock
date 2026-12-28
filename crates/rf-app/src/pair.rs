//! The main program and the capsule look after each other: one that crashes is started again by the other, and Windows' taskbar is put
//! back when the main program is gone for good. Only with the capsule (`Settings::dock_capsule`): the whole Dock has its own guard.

use std::time::{Duration, Instant};

use crate::settings::Settings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Who {
    Main,
    Dock,
}

impl Who {
    fn name(self) -> String {
        match self {
            Who::Main => rf_win::single_instance::instance_name(),
            Who::Dock => crate::dock::control::APP.to_string(),
        }
    }
}

/// A process that crashes again and again is left alone: this many starts in this long.
const STARTS: usize = 3;
const WITHIN: Duration = Duration::from_secs(600);
/// How often an absent partner is looked for.
const LOOK_EVERY: Duration = Duration::from_secs(4);

/// Whether one more start is allowed after the `past` ones; it is noted then. Pure.
fn may_start(past: &mut Vec<Instant>, now: Instant) -> bool {
    past.retain(|t| now.duration_since(*t) < WITHIN);
    let may = past.len() < STARTS;
    if may {
        past.push(now);
    }
    may
}

fn wanted() -> bool {
    Settings::load_readonly().is_some_and(|s| s.dock_enabled && s.dock_capsule)
}

/// Starts looking after the partner of `me`, once, on a thread of its own that sleeps until the partner ends.
pub(crate) fn watch(me: Who) {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let made = std::thread::Builder::new().name("rf-pair".into()).spawn(move || run(me));
        if let Err(e) = made {
            log::warn!("pair: no thread: {e}");
        }
    });
}

fn run(me: Who) {
    let other = if me == Who::Main { Who::Dock } else { Who::Main };
    rf_win::pair::show(&me.name());
    let mut starts = Vec::new();
    loop {
        let Some(code) = rf_win::pair::find(&other.name()).and_then(rf_win::pair::wait) else {
            std::thread::sleep(LOOK_EVERY);
            continue;
        };
        if rf_win::pair::session_ends() {
            return;
        }
        let again = rf_win::pair::crashed(code) && wanted() && may_start(&mut starts, Instant::now());
        log::warn!("pair: {other:?} ended with {code:#x}{}", if again { ": started again" } else { "" });
        let started = again
            && match other {
                Who::Dock => crate::dock::control::start_again(),
                Who::Main => start_main(),
            };
        // (one that ended by itself has put the taskbar back)
        if other == Who::Main && code != 0 && !started {
            rf_win::taskbar_look::rescue();
        }
    }
}

fn start_main() -> bool {
    use std::os::windows::process::CommandExt;
    const DETACHED_PROCESS: u32 = 0x0000_0008;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    let null = std::process::Stdio::null;
    std::env::current_exe()
        .and_then(|exe| std::process::Command::new(exe).arg(crate::background::START_ARG).stdin(null()).stdout(null()).stderr(null()).creation_flags(DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP).spawn())
        .inspect_err(|e| log::warn!("pair: the main program did not start: {e}"))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_keeps_crashing_is_left_alone_for_a_while() {
        let (mut past, t) = (Vec::new(), Instant::now());
        assert!((0..3).all(|i| may_start(&mut past, t + Duration::from_secs(i))));
        assert!(!may_start(&mut past, t + Duration::from_secs(5)));
        assert!(may_start(&mut past, t + WITHIN + Duration::from_secs(1)), "later it may again");
    }
}
