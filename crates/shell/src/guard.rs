//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;

/// Reserve some headroom under ten decimal MB for working set fluctuations.
pub fn ram_limit(on: bool, helper: bool) {
    // Use the full advertised 10 MB budget. 9.25 MiB plus 256 KiB for
    // the recovery process is 9,961,472 bytes across both processes.
    let max = if !on { 1_413_120 } else if helper { 64 * 4096 } else { 2368 * 4096 };
    set_limit(on, max);
}

/// 15 MiB plus the 256 KiB recovery process stays below 16 decimal MB.
pub fn idle_limit(on: bool, low_cpu: bool, panels_closed: bool) {
    if on && low_cpu {
        // Drop the startup/interaction peak once on returning to idle. Lowering a
        // full working set directly to its hard maximum leaves no room for the
        // tray and media callbacks. Never do this on a timer loop or mid-panel.
        if panels_closed {
            unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }
        }
        set_limit(true, 15 * 1024 * 1024);
    } else {
        ram_limit(on, false);
    }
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
    pub fn observe(&mut self, idle: bool) {
        use windows::Win32::System::ProcessStatus::*;
        if !idle {
            self.previous = None;
            return;
        }
        let now = std::time::Instant::now();
        if self.previous.is_some_and(|(t, _)| now.duration_since(t) < Duration::from_secs(1)) { return; }
        let mut info = PROCESS_MEMORY_COUNTERS::default();
        let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
        if unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), &mut info, size) }.as_bool()
            && self.pressure(now, info.PageFaultCount, info.WorkingSetSize) {
            // Leave space for the active pages to settle under the same cap.
            unsafe { let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX); }
        }
    }

    fn pressure(&mut self, now: std::time::Instant, faults: u32, resident: usize) -> bool {
        let Some((when, old)) = self.previous.replace((now, faults)) else { return false };
        if resident < 14 * 1024 * 1024 || now.duration_since(when) > Duration::from_secs(6)
            || faults.wrapping_sub(old) < 8192
            || self.recovered.is_some_and(|t| now.duration_since(t) < Duration::from_secs(20)) {
            return false;
        }
        self.recovered = Some(now);
        self.previous = None;
        true
    }
}

#[test]
fn pressure_ignores_growth_input_and_repeated_trims() {
    let mut p = IdlePressure::default();
    let t = std::time::Instant::now();
    let full = 15 * 1024 * 1024;
    assert!(!p.pressure(t, 1, full));
    assert!(!p.pressure(t + Duration::from_secs(2), 50000, 7000000));
    assert!(!p.pressure(t + Duration::from_secs(4), 50050, full));
    p.observe(false);
    assert!(!p.pressure(t + Duration::from_secs(6), 95000, full));
    assert!(p.pressure(t + Duration::from_secs(8), 120000, full));
    assert!(!p.pressure(t + Duration::from_secs(10), 135000, full));
    assert!(!p.pressure(t + Duration::from_secs(12), 158000, full));
}

/// Let text rendering and Windows Search run together without evicting each
/// other's pages. This is a ceiling, not an allocation. SearchRest restores it.
pub fn typing_limit() {
    set_limit(true, 40 * 1024 * 1024);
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

fn spawn(how: &str, pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub fn start() {
    spawn("--guard", std::process::id());
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid);
}

/// The guard itself.
pub fn watch(pid: u32) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return taskbar::restore();
        };
        let limited = smooth_core::config::Config::load(&util::data_dir().join("config.toml")).general.limit_ram;
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        if limited { ram_limit(true, true); }
        WaitForSingleObject(p, INFINITE);
        if limited { ram_limit(false, true); }
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        if code.0 != 0 && util::data_dir().join("Pointers").exists() {
            crate::cursors::restore();
        }
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    if (code == PANIC || code >= 0xC000_0000) && lived > 60 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\SmoothShell-{id:016x}"))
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
