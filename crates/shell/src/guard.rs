//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use tbetter_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::{Duration, Instant};
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;

/// Reserve some headroom under ten decimal MB for working set fluctuations.
pub fn ram_limit(on: bool, helper: bool) {
    // Use the full advertised 10 MB budget. 9.25 MiB plus 256 KiB for
    // the recovery process is 9,961,472 bytes across both processes.
    let max = if !on { 1_413_120 } else if helper { 64 * 4096 } else { idle_bytes(IdleBudget::Small) };
    set_limit(on, max);
}

use tbetter_core::config::IdleBudget;

// Both Windows working sets count against the idle budget. Round the
// shell allowance down to a page after reserving the recovery process.
const IDLE_BYTES: usize = (12_000_000 - 64 * 4096) / 4096 * 4096;

fn idle_bytes(budget: IdleBudget) -> usize {
    match budget {
        IdleBudget::Small => 2368 * 4096,
        IdleBudget::Compact => IDLE_BYTES,
        IdleBudget::Roomy => 15 * 1024 * 1024,
    }
}

pub fn idle_limit(on: bool, budget: IdleBudget, panels_closed: bool) {
    if on && budget != IdleBudget::Small {
        // Drop the startup/interaction peak once on returning to idle. Lowering a
        // full working set directly to its hard maximum leaves no room for the
        // tray and media callbacks. Never do this on a timer loop or mid-panel.
        if panels_closed {
            unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }
        }
        set_limit(true, idle_bytes(budget));
    } else {
        ram_limit(on, false);
    }
}

// Publish only a reading already collected by the idle pressure check.
// Settings reads it once when painting. Never wake the process for telemetry.
static LAST_IDLE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
pub(crate) fn last_idle_mib() -> Option<f64> {
    let bytes = LAST_IDLE.load(std::sync::atomic::Ordering::Relaxed);
    (bytes != 0).then_some(bytes as f64 / (1024. * 1024.))
}

/// Reuse the existing desktop check. After long sessions a full working set
/// can recycle the same pages thousands of times between successive checks.
/// Ignore ordinary growth, startup, active input and isolated small bursts.
#[derive(Default)]
pub struct IdlePressure {
    previous: Option<(std::time::Instant, u32)>,
    recovered: Option<std::time::Instant>,
}

impl IdlePressure {
    // Clock and icon refreshes pull in multiple subsystems together.
    // Require a recent idle observation and very little headroom.
    pub fn before_burst(&mut self, budget: IdleBudget) {
        if budget == IdleBudget::Small { return; }
        use windows::Win32::System::ProcessStatus::*;
        let mut info = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut info, size) }.as_bool()
            && self.burst_pressure(std::time::Instant::now(), info.WorkingSetSize, budget) {
            unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }
        }
    }

    fn burst_pressure(&mut self, now: std::time::Instant, resident: usize, budget: IdleBudget) -> bool {
        // Leave room for a large incoming image and its decoder. Keep
        // the existing clock policy for the smaller memory setting.
        let (headroom, cooldown) = if budget == IdleBudget::Roomy { (3 * 1024 * 1024, 8) } else { (512 * 1024, 20) };
        if resident < idle_bytes(budget) - headroom
            || !self.previous.is_some_and(|(t, _)| now.duration_since(t) <= Duration::from_secs(4))
            || self.recovered.is_some_and(|t| now.duration_since(t) < Duration::from_secs(cooldown)) {
            return false;
        }
        self.previous = None;
        self.recovered = Some(now);
        true
    }

    pub fn observe(&mut self, idle: bool, budget: IdleBudget) {
        use windows::Win32::System::ProcessStatus::*;
        if !idle {
            self.previous = None;
            return;
        }
        let now = std::time::Instant::now();
        if self.previous.is_some_and(|(t, _)| now.duration_since(t) < Duration::from_secs(1)) { return; }
        let mut info = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if !unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut info, size) }.as_bool() { return; }
        LAST_IDLE.store(info.WorkingSetSize, std::sync::atomic::Ordering::Relaxed);
        if self.pressure(now, info.PageFaultCount, info.WorkingSetSize, budget) {
            // Leave space for the active pages to settle under the same cap.
            unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }
        }
    }

    fn pressure(&mut self, now: std::time::Instant, faults: u32, resident: usize, budget: IdleBudget) -> bool {
        let Some((when, old)) = self.previous.replace((now, faults)) else { return false };
        // Both low-CPU modes can fault thousands of times per second
        // during a media burst. Reuse the existing rate-limited observation.
        let (threshold, cooldown) = if budget == IdleBudget::Small { (8192, 20) } else { (2048, 10) };
        if resident < idle_bytes(budget) - 1024 * 1024 || now.duration_since(when) > Duration::from_secs(6)
            || faults.wrapping_sub(old) < threshold
            || self.recovered.is_some_and(|t| now.duration_since(t) < Duration::from_secs(cooldown)) {
            return false;
        }
        self.recovered = Some(now);
        self.previous = None;
        true
    }
}

#[test]
fn total_idle_budgets_include_the_guard() {
    for (budget, mb) in [(IdleBudget::Small, 10), (IdleBudget::Compact, 12), (IdleBudget::Roomy, 16)] {
        let total = idle_bytes(budget) + 64 * 4096;
        assert!(total <= mb * 1_000_000 && total > (mb - 1) * 1_000_000);
    }
}

#[test]
fn clock_recovery_requires_recent_idle_and_a_full_working_set() {
    let mut p = IdlePressure::default();
    let t = std::time::Instant::now();
    assert!(!p.burst_pressure(t, IDLE_BYTES, IdleBudget::Compact));
    p.pressure(t, 0, IDLE_BYTES, IdleBudget::Compact);
    assert!(!p.burst_pressure(t, IDLE_BYTES - 1024 * 1024, IdleBudget::Compact));
    assert!(!p.burst_pressure(t + Duration::from_secs(5), IDLE_BYTES, IdleBudget::Compact));
    p.pressure(t + Duration::from_secs(7), 1, IDLE_BYTES, IdleBudget::Compact);
    assert!(p.burst_pressure(t + Duration::from_secs(8), IDLE_BYTES, IdleBudget::Compact));
    p.pressure(t + Duration::from_secs(10), 2, IDLE_BYTES, IdleBudget::Compact);
    assert!(!p.burst_pressure(t + Duration::from_secs(11), IDLE_BYTES, IdleBudget::Compact));
    p.observe(false, IdleBudget::Compact);
    assert!(!p.burst_pressure(t + Duration::from_secs(35), IDLE_BYTES, IdleBudget::Compact));
}

#[test]
fn roomy_recovery_needs_a_full_idle_set_and_respects_cooldown() {
    let budget = IdleBudget::Roomy;
    let full = idle_bytes(budget);
    let t = std::time::Instant::now();
    let mut p = IdlePressure::default();
    assert!(!p.pressure(t, 0, full, budget));
    assert!(!p.burst_pressure(t, IDLE_BYTES, budget));
    assert!(!p.pressure(t + Duration::from_secs(2), 1024, full, budget));
    assert!(p.pressure(t + Duration::from_secs(4), 4096, full, budget));
    assert!(!p.pressure(t + Duration::from_secs(6), 8100, full, budget));
    assert!(!p.pressure(t + Duration::from_secs(8), 16000, full, budget));
    p.observe(false, budget);
    assert!(!p.burst_pressure(t + Duration::from_secs(9), full, budget));
    assert!(!p.pressure(t + Duration::from_secs(14), 21000, full, budget));
    assert!(p.burst_pressure(t + Duration::from_secs(15), full - 1024 * 1024, budget));
}

#[test]
fn pressure_ignores_growth_input_and_repeated_trims() {
    let mut p = IdlePressure::default();
    let t = std::time::Instant::now();
    let full = IDLE_BYTES;
    assert!(!p.pressure(t, 1, full, IdleBudget::Compact));
    assert!(!p.pressure(t + Duration::from_secs(2), 50000, 7000000, IdleBudget::Compact));
    assert!(!p.pressure(t + Duration::from_secs(4), 50050, full, IdleBudget::Compact));
    p.observe(false, IdleBudget::Compact);
    assert!(!p.pressure(t + Duration::from_secs(6), 95000, full, IdleBudget::Compact));
    assert!(p.pressure(t + Duration::from_secs(8), 120000, full, IdleBudget::Compact));
    assert!(!p.pressure(t + Duration::from_secs(10), 135000, full, IdleBudget::Compact));
    assert!(!p.pressure(t + Duration::from_secs(12), 158000, full, IdleBudget::Compact));
    assert!(!p.pressure(t + Duration::from_secs(18), 158010, full, IdleBudget::Compact));
    assert!(p.pressure(t + Duration::from_secs(20), 161010, full, IdleBudget::Compact));
}

/// Let text rendering and Windows Search run together without evicting each
/// other's pages. This is a ceiling, not an allocation. SearchRest restores it.
pub fn typing_limit(start: bool) {
    // Start holds both sides of the animated page switch plus the search
    // index and icon textures. No effect on the idle or startup budgets.
    let mib = if start { 80 } else { 40 };
    set_limit(true, mib * 1024 * 1024);
}

/// The shared GPU device keeps a smaller working set between interactions.
/// Panels and Start still lift this limit immediately when opened.
pub fn frost_rest() {
    set_limit(true, 32 * 1024 * 1024);
}

fn set_limit(on: bool, max: usize) {
    use windows::Win32::System::Memory::*;
    let flags = QUOTA_LIMITS_HARDWS_MIN_DISABLE | if on { QUOTA_LIMITS_HARDWS_MAX_ENABLE } else { QUOTA_LIMITS_HARDWS_MAX_DISABLE };
    unsafe {
        if let Err(e) = SetProcessWorkingSetSizeEx(GetCurrentProcess(), 204800, max, flags) {
            eprintln!("Working set limit: {e}");
        }
    }
}

/// Tells a copy that is started after a crash how many there were in a row.
const CRASHES: &str = "TBETTER_CRASHES";

fn spawn(how: &str, pid: u32, crashes: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).env(CRASHES, crashes.to_string()).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
fn crashes() -> u32 {
    let n = std::env::var(CRASHES).ok().and_then(|n| n.parse().ok()).unwrap_or(0);
    // Nothing that is started from here has to know.
    std::env::remove_var(CRASHES);
    n
}
pub fn start() {
    spawn("--guard", std::process::id(), crashes());
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid, crashes());
}

/// Come back after a crash, but not in circles, and not when somebody ended it on purpose. Says how many crashes in a row
/// that makes. After the third the taskbar stays with Windows.
fn again(code: u32, lived: Duration, before: u32) -> Option<u32> {
    let crashed = code == PANIC || code >= 0xC000_0000;
    let row = if lived < Duration::from_secs(60 * 60) { before + 1 } else { 1 };
    (crashed && lived > Duration::from_secs(60) && row < 3).then_some(row)
}

/// Everything we have changed about Explorer.
pub fn give_back() {
    tbetter_platform::indicator::restore();
    let rooms = taskbar::hidden().then(taskbar::Rooms::now);
    taskbar::restore();
    if let Some(rooms) = rooms {
        rooms.follow_soon();
    }
}

/// The guard itself.
pub fn watch(pid: u32) {
    let before = crashes();
    // It may have ended before we could look. Then nobody knows how, but the taskbar is still to be put back.
    let end = unsafe {
        OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok().map(|p| {
            let limited = tbetter_core::config::Config::load(&util::data_dir().join("config.toml")).general.limit_ram;
            // Holds almost nothing in memory while it waits.
            let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
            let since = Instant::now();
            if limited { ram_limit(true, true); }
            WaitForSingleObject(p, INFINITE);
            if limited { ram_limit(false, true); }
            let mut code = 0;
            let _ = GetExitCodeProcess(p, &mut code);
            let _ = CloseHandle(p);
            (code, since.elapsed())
        })
    };
    // The next copy may be there already, or come at any time. It looks after the taskbar itself.
    let put_back = || {
        if !running() {
            give_back();
        }
        std::thread::sleep(Duration::from_secs(2));
        if !running() {
            taskbar::settle();
        }
    };
    if !running() {
        if end.is_some_and(|(code, _)| code != 0) && util::data_dir().join("Pointers").exists() {
            crate::cursors::restore();
        }
        tbetter_platform::wins::peek(None);
    }
    put_back();
    let row = end.and_then(|(code, lived)| again(code, lived, before));
    if let (Some(row), false, Ok(exe)) = (row, running(), std::env::current_exe()) {
        let _ = Command::new(exe).env(CRASHES, row.to_string()).spawn();
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back.
    for _ in 0..300 {
        if !taskbar::hidden() || running() {
            break;
        }
        put_back();
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    let dir = util::data_dir();
    let legacy = dir.file_name().is_some_and(|v| v.eq_ignore_ascii_case(tbetter_core::legacy::ID)) || util::portable_home().is_some();
    let key = if legacy { tbetter_core::legacy::MUTEX } else { "TBetterShell" };
    HSTRING::from(format!("Local\\{key}-{id:016x}"))
}
fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_crash_that_did_not_come_at_once_is_followed_by_a_new_start() {
        let (soon, late) = (Duration::from_secs(5), Duration::from_secs(300));
        assert!(again(PANIC, late, 0).is_some() && again(0xC000_0005, late, 0).is_some());
        assert!(again(PANIC, soon, 0).is_none() && again(0xC000_0005, soon, 0).is_none());
        assert!(again(0, late, 0).is_none() && again(1, late, 0).is_none(), "ended by somebody");
    }
    #[test]
    fn whoever_keeps_crashing_leaves_the_taskbar_to_windows() {
        let (late, day) = (Duration::from_secs(300), Duration::from_secs(86_400));
        assert_eq!([0, 1, 2].map(|n| again(PANIC, late, n)), [Some(1), Some(2), None]);
        assert_eq!(again(PANIC, day, 2), Some(1), "it went well for long");
    }
}
