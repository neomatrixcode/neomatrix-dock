//! The PC's load for the dock's widget: processor, memory, graphics card, disks and network. Read when asked and only then: there is no
//! thread and no timer here. What is a rate is worked out from the reading before, so the first one has none.
//!
//! The graphics card is asked through NVIDIA's own library (`nvml.dll`, which the driver installs in System32); Windows' performance
//! counters would list every process's engines for the same number. Without that driver there is no number.

use std::time::Instant;

use windows::Win32::Foundation::{CloseHandle, FILETIME};
use windows::core::{PCWSTR, s, w};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Load {
    /// Per cent.
    pub cpu: Option<f32>,
    pub memory: f32,
    /// Bytes.
    pub memory_used: u64,
    pub gpu: Option<f32>,
    /// Degrees Celsius.
    pub gpu_heat: Option<u32>,
    /// How much of the time the busiest disk was at work, per cent.
    pub disk_busy: Option<f32>,
    /// What the fastest connected network card can carry one way, bytes a second.
    pub link: Option<f32>,
    /// Bytes a second: the disks' reading and writing, what came and what went over the network.
    pub disk: Option<f32>,
    pub down: Option<f32>,
    pub up: Option<f32>,
}

impl Load {
    /// How much of what the network can carry is in use, per cent: the busier way of the two.
    pub fn network(&self) -> Option<f32> {
        let link = self.link.filter(|l| *l > 0.0)?;
        Some((100.0 * self.down?.max(self.up?) / link).min(100.0))
    }
}

/// A disk's number, and how long it has been idle of how long it has been counting.
type DiskTime = (u32, i64, i64);

#[derive(Clone, Default)]
struct Counters {
    idle: u64,
    busy_and_idle: u64,
    disk: u64,
    disks: Vec<DiskTime>,
    down: u64,
    up: u64,
}

#[derive(Default)]
pub struct Meters {
    before: Option<(Instant, Counters)>,
    gpu: Option<Option<Nvml>>,
}

impl Meters {
    /// Forgets the reading before: after a pause a rate would be the whole pause's.
    pub fn restart(&mut self) {
        self.before = None;
    }

    /// One look. A few tenths of a millisecond; the first one loads the graphics card's library.
    pub fn read(&mut self) -> Load {
        let (memory, memory_used) = memory();
        let card = self.gpu.get_or_insert_with(Nvml::open).as_ref();
        let (gpu, gpu_heat) = (card.and_then(Nvml::load), card.and_then(Nvml::heat));
        let (idle, busy_and_idle) = cpu_times().unwrap_or_default();
        let (down, up, link) = network_bytes();
        let (disk, disks) = disk_bytes();
        let now = Counters { idle, busy_and_idle, disk, disks, down, up };
        let at = Instant::now();
        let before = self.before.replace((at, now.clone()));
        let mut load = Load { memory, memory_used, gpu, gpu_heat, link, ..Default::default() };
        if let Some((then, old)) = before {
            let secs = at.duration_since(then).as_secs_f32();
            load.cpu = percent(&old, &now);
            load.disk_busy = busiest(&old.disks, &now.disks);
            load.disk = rate(old.disk, now.disk, secs);
            load.down = rate(old.down, now.down, secs);
            load.up = rate(old.up, now.up, secs);
        }
        load
    }
}

fn percent(old: &Counters, now: &Counters) -> Option<f32> {
    let all = now.busy_and_idle.checked_sub(old.busy_and_idle).filter(|a| *a > 0)?;
    let idle = now.idle.checked_sub(old.idle)?;
    Some((100.0 * (1.0 - idle as f32 / all as f32)).clamp(0.0, 100.0))
}

fn busiest(old: &[DiskTime], now: &[DiskTime]) -> Option<f32> {
    now.iter()
        .filter_map(|(n, idle, all)| {
            let (_, old_idle, old_all) = old.iter().find(|o| o.0 == *n)?;
            let (idle, all) = (idle - old_idle, all - old_all);
            (all > 0 && idle >= 0).then(|| (100.0 * (1.0 - idle as f32 / all as f32)).clamp(0.0, 100.0))
        })
        .reduce(f32::max)
}

/// `None` when a counter went back (a disk or a card was taken away) or no time passed.
fn rate(old: u64, now: u64, secs: f32) -> Option<f32> {
    (secs > 0.0).then_some(now.checked_sub(old)? as f32 / secs)
}

/// "0", "340 K", "1.2 M", "35 M": bytes in as few letters as say it.
pub fn short_bytes(v: f32) -> String {
    let v = v.max(0.0);
    let (n, unit) = if v < 1000.0 * 1024.0 { (v / 1024.0, " K") } else if v < 1000.0 * 1_048_576.0 { (v / 1_048_576.0, " M") } else { (v / 1_073_741_824.0, " G") };
    if n < 0.5 && unit == " K" {
        "0".into()
    } else if n < 9.95 && unit != " K" {
        format!("{n:.1}{unit}")
    } else {
        format!("{n:.0}{unit}")
    }
}

/// (idle, all) processor time, in 100 ns units.
fn cpu_times() -> Option<(u64, u64)> {
    let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe { windows::Win32::System::Threading::GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
    let n = |f: FILETIME| (u64::from(f.dwHighDateTime) << 32) | u64::from(f.dwLowDateTime);
    // (the kernel's time holds the idle time)
    Some((n(idle), n(kernel) + n(user)))
}

/// The memory in use, per cent and bytes.
fn memory() -> (f32, u64) {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
    if unsafe { GlobalMemoryStatusEx(&mut m) }.is_err() || m.ullTotalPhys == 0 {
        return (0.0, 0);
    }
    let used = m.ullTotalPhys.saturating_sub(m.ullAvailPhys);
    (100.0 * used as f32 / m.ullTotalPhys as f32, used)
}

/// What the disks have read and written since they were started. Each disk is opened for the question alone (a handle kept open would
/// stand in the way of taking a USB disk out) and with no right to its data, so nobody has to be an administrator and no disk wakes up.
fn disk_bytes() -> (u64, Vec<DiskTime>) {
    use windows::Win32::Storage::FileSystem::{CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING};
    use windows::Win32::System::IO::DeviceIoControl;
    use windows::Win32::System::Ioctl::{DISK_PERFORMANCE, IOCTL_DISK_PERFORMANCE};
    let mut sum = 0u64;
    let mut times = Vec::new();
    let mut missing = 0;
    for n in 0..32u32 {
        let name = crate::wide::wide(&format!(r"\\.\PhysicalDrive{n}"));
        let Ok(h) = (unsafe { CreateFileW(PCWSTR(name.as_ptr()), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None) }) else {
            // (the numbers can have a hole where a disk was taken out)
            missing += 1;
            if missing > 2 {
                break;
            }
            continue;
        };
        let mut p = DISK_PERFORMANCE::default();
        let mut got = 0u32;
        let ok = unsafe { DeviceIoControl(h, IOCTL_DISK_PERFORMANCE, None, 0, Some(&mut p as *mut _ as *mut _), size_of::<DISK_PERFORMANCE>() as u32, Some(&mut got), None) };
        let _ = unsafe { CloseHandle(h) };
        if ok.is_ok() {
            sum += p.BytesRead.max(0) as u64 + p.BytesWritten.max(0) as u64;
            times.push((n, p.IdleTime, p.QueryTime));
        }
    }
    (sum, times)
}

/// What the real network cards have received and sent, and what the fastest connected one can carry, bytes a second (a VPN's or a virtual machine's card would count the same bytes twice).
fn network_bytes() -> (u64, u64, Option<f32>) {
    use windows::Win32::NetworkManagement::IpHelper::{FreeMibTable, GetIfTable2, MIB_IF_TABLE2};
    use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
    let mut table: *mut MIB_IF_TABLE2 = std::ptr::null_mut();
    if unsafe { GetIfTable2(&mut table) }.ok().is_err() || table.is_null() {
        return (0, 0, None);
    }
    let rows = unsafe { std::slice::from_raw_parts((*table).Table.as_ptr(), (*table).NumEntries as usize) };
    // (bit 0 of the flags: a hardware interface; bit 1: a filter over one, which counts the same bytes again)
    let sum = rows.iter().filter(|r| r.InterfaceAndOperStatusFlags._bitfield & 3 == 1).fold((0, 0, None), |(d, u, link): (u64, u64, Option<f32>), r| {
        // (a card with no cable tells nonsense or nothing)
        let speed = r.ReceiveLinkSpeed.max(r.TransmitLinkSpeed);
        let own = (r.OperStatus == IfOperStatusUp && speed > 0 && speed != u64::MAX).then_some(speed as f32 / 8.0);
        (d + r.InOctets, u + r.OutOctets, link.into_iter().chain(own).reduce(f32::max))
    });
    unsafe { FreeMibTable(table as *const _) };
    sum
}

/// The first NVIDIA card.
struct Nvml {
    card: *mut std::ffi::c_void,
    utilization: unsafe extern "C" fn(*mut std::ffi::c_void, *mut [u32; 2]) -> i32,
    temperature: unsafe extern "C" fn(*mut std::ffi::c_void, i32, *mut u32) -> i32,
}

// (NVML may be called from any thread)
unsafe impl Send for Nvml {}

impl Nvml {
    /// The library stays loaded for as long as the process runs.
    fn open() -> Option<Nvml> {
        use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
        type Init = unsafe extern "C" fn() -> i32;
        type Card = unsafe extern "C" fn(u32, *mut *mut std::ffi::c_void) -> i32;
        unsafe {
            let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            let init: Init = std::mem::transmute(GetProcAddress(lib, s!("nvmlInit_v2"))?);
            let card: Card = std::mem::transmute(GetProcAddress(lib, s!("nvmlDeviceGetHandleByIndex_v2"))?);
            let utilization = std::mem::transmute(GetProcAddress(lib, s!("nvmlDeviceGetUtilizationRates"))?);
            let temperature = std::mem::transmute(GetProcAddress(lib, s!("nvmlDeviceGetTemperature"))?);
            let mut first = std::ptr::null_mut();
            (init() == 0 && card(0, &mut first) == 0).then_some(Nvml { card: first, utilization, temperature })
        }
    }

    fn load(&self) -> Option<f32> {
        // (the processor's share and the memory's)
        let mut u = [0u32; 2];
        (unsafe { (self.utilization)(self.card, &mut u) } == 0).then_some(u[0].min(100) as f32)
    }

    fn heat(&self) -> Option<u32> {
        let mut t = 0u32;
        // (0: the chip itself)
        (unsafe { (self.temperature)(self.card, 0, &mut t) } == 0).then_some(t)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_come_from_two_readings_and_never_from_a_counter_that_went_back() {
        assert_eq!(rate(100, 300, 2.0), Some(100.0));
        assert_eq!((rate(300, 100, 2.0), rate(1, 2, 0.0)), (None, None));
        let c = |idle, busy_and_idle| Counters { idle, busy_and_idle, ..Default::default() };
        assert_eq!(percent(&c(0, 0), &c(75, 100)), Some(25.0));
        // the busiest disk of those there were at both readings
        assert_eq!(busiest(&[(0, 0, 0), (1, 0, 0)], &[(0, 90, 100), (1, 50, 100), (2, 0, 100)]), Some(50.0));
        assert_eq!(busiest(&[], &[(0, 1, 2)]), None);
        // the network against what its link can carry
        let net = |down, up, link| Load { down, up, link, ..Default::default() }.network();
        assert_eq!((net(Some(25.0), Some(50.0), Some(100.0)), net(Some(25.0), Some(5.0), None), net(None, None, Some(1.0))), (Some(50.0), None, None));
        assert_eq!((percent(&c(5, 5), &c(5, 5)), percent(&c(9, 0), &c(5, 5))), (None, None));
    }

    #[test]
    fn bytes_are_said_in_few_letters() {
        let k = 1024.0;
        for (v, t) in [(0.0, "0"), (300.0, "0"), (12.0 * k, "12 K"), (999.0 * k, "999 K"), (1000.0 * k, "1.0 M"), (35.4 * k * k, "35 M"), (1000.0 * k * k, "1.0 G"), (-4.0, "0")] {
            assert_eq!(short_bytes(v), t);
        }
    }

    #[test]
    fn this_pc_can_be_read() {
        let mut m = Meters::default();
        let first = m.read();
        assert!(first.cpu.is_none() && first.memory > 0.0 && first.memory_used > 0);
        std::thread::sleep(std::time::Duration::from_millis(120));
        let t = Instant::now();
        let next = m.read();
        println!("{next:?} in {:?}", t.elapsed());
        assert!(next.cpu.is_some_and(|c| (0.0..=100.0).contains(&c)) && next.down.is_some() && next.disk.is_some());
        m.restart();
        assert!(m.read().cpu.is_none());
    }
}
