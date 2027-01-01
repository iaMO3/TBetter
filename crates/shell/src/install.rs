//! Everything written outside the data folder: starting with Windows, the installed copy, and
//! the connection to Claude Code. All of it belongs to the current user and can be undone.
use crate::win::{call, Call};
use tbetter_core::i18n::{pair, tr};
use tbetter_core::store::write_atomic;
use tbetter_core::{legacy, APP};
use tbetter_platform::{apps, taskbar, util};
use std::io::{Read, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::System::Threading::{CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, DETACHED_PROCESS};
use windows::Win32::UI::WindowsAndMessaging::*;

type Done = windows::core::Result<()>;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
/// Task Manager's switch for it.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const REMOVE: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\TBetter";

fn run_id() -> &'static str {
    if util::reg_text(HKEY_CURRENT_USER, RUN, legacy::ID).is_some() && util::reg_text(HKEY_CURRENT_USER, RUN, APP).is_none() { legacy::ID } else { APP }
}
fn remove_key() -> &'static str {
    if util::reg_text(HKEY_CURRENT_USER, legacy::UNINSTALL, "DisplayVersion").is_some() && util::reg_text(HKEY_CURRENT_USER, REMOVE, "DisplayVersion").is_none() { legacy::UNINSTALL } else { REMOVE }
}

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
fn wrong(m: impl std::fmt::Display) -> Error {
    Error::new(E_FAIL, m.to_string())
}

// Optional, per-user sign-in task created by Enable-EarlyStart.ps1.
const START: &str = r"Software\TBetter\SignIn";
fn sign_in_key() -> &'static str {
    if util::reg_text(HKEY_CURRENT_USER, START, "Task").is_some() { START } else { legacy::SIGN_IN }
}
pub fn early_task() -> Option<String> {
    util::reg_text(HKEY_CURRENT_USER, sign_in_key(), "Task").filter(|name| {
        name.strip_prefix("TBetter - S-1-").or_else(|| name.strip_prefix(legacy::TASK)).is_some_and(|id| {
            !id.is_empty() && id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
        })
    })
}

/// Whether what stands there still starts something.
fn starts(entry: &str) -> bool {
    let there = |p: &str| Path::new(p).is_file();
    there(&tbetter_core::removal::split(entry, there).0)
}
pub fn autostart() -> bool {
    if early_task().is_some() {
        return true;
    }
    let off = util::reg_bytes(HKEY_CURRENT_USER, APPROVED, run_id()).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0));
    !off && util::reg_text(HKEY_CURRENT_USER, RUN, run_id()).is_some_and(|e| starts(&e))
}
/// The copy that was to start with Windows is gone or lies elsewhere now: then it is this one. Another copy that is
/// still there was chosen, and stays.
pub fn mend_autostart() {
    if early_task().is_some() { return; }
    if util::reg_text(HKEY_CURRENT_USER, RUN, run_id()).is_some_and(|e| !starts(&e)) {
        let _ = util::reg_set_text(HKEY_CURRENT_USER, RUN, run_id(), &format!("\"{}\"", exe().display()));
    }
}
pub fn set_autostart(on: bool) -> Done {
    set_startup(on, &exe())
}
fn set_startup(on: bool, path: &Path) -> Done {
    if let Some(task) = early_task() {
        if on {
            return Ok(());
        }
        let scheduler = folder("SystemRoot", r"System32\schtasks.exe");
        let result = Command::new(scheduler)
            .args(["/Delete", "/TN", &task, "/F"])
            .creation_flags(CREATE_NO_WINDOW.0)
            .output()
            .map_err(wrong)?;
        if !result.status.success() {
            // A task removed manually must not block uninstall. Disable the entry point too.
            eprintln!("{}", String::from_utf8_lossy(&result.stderr));
        }
        util::reg_delete(HKEY_CURRENT_USER, sign_in_key(), "Task");
    }
    util::reg_delete(HKEY_CURRENT_USER, APPROVED, run_id());
    if on {
        util::reg_set_text(HKEY_CURRENT_USER, RUN, run_id(), &format!("\"{}\"", path.display()))
    } else {
        util::reg_delete(HKEY_CURRENT_USER, RUN, run_id());
        Ok(())
    }
}

fn folder(var: &str, rest: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(var).unwrap_or_default()).join(rest)
}
// Existing sign-in tasks, pins and updater rollbacks reference the original path.
fn install_path() -> PathBuf {
    let legacy = folder("LOCALAPPDATA", legacy::INSTALL);
    if legacy.is_file() { legacy } else { folder("LOCALAPPDATA", r"Programs\TBetter\TBetter.exe") }
}
fn home() -> PathBuf {
    install_path().parent().unwrap().to_path_buf()
}
fn shortcut() -> PathBuf {
    folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\TBetter.lnk")
}

/// Ask the running copy to leave, and wait until its file is free.
fn stop(file: &Path) -> Done {
    call(Call::Quit);
    for _ in 0..60 {
        if !file.exists() || std::fs::OpenOptions::new().write(true).open(file).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(wrong(tr("TBetter is still running")))
}

/// Use the installed battery monitor when present. Otherwise install the verified
/// per-user BatteryHub release alongside the dock and select its tray icon mode.
fn install_battery() -> Done {
    const SETTINGS: &str = r"Software\WirelessBattery";
    const SETUP: &str = "BatteryHub-Setup-1.1.5.exe";
    const DIGEST: &str = "5884c52f559130b5ecfc4b8c2d94eeabde9725a44ecd83ab12a2a36016680957";
    let existing = util::reg_text(HKEY_CURRENT_USER, RUN, "WirelessBattery")
        .map(|s| PathBuf::from(s.trim_matches('"')))
        .is_some_and(|path| path.is_file());
    let programs = folder("LOCALAPPDATA", "Programs");
    let hub = programs.join("BatteryHub").join("BatteryHub.exe");
    if existing || hub.is_file() || programs.join("Wireless Battery").join("WirelessBattery.exe").is_file() {
        return Ok(());
    }
    let installer = exe().with_file_name(SETUP);
    let bytes = std::fs::read(&installer).map_err(wrong)?;
    if util::sha256(&bytes) != DIGEST {
        return Err(wrong("The bundled BatteryHub installer failed verification."));
    }
    let status = Command::new(&installer)
        .args(["/CURRENTUSER", "/VERYSILENT", "/NORESTART", "/TASKS=autostart", "/SUPPRESSMSGBOXES"])
        .status().map_err(wrong)?;
    if !status.success() || !hub.is_file() {
        return Err(wrong("BatteryHub setup did not finish."));
    }
    util::reg_set_u32(HKEY_CURRENT_USER, SETTINGS, "TaskbarWidget", 0)?;
    Command::new(hub).spawn().map_err(wrong)?;
    Ok(())
}

/// The shared build uses local Windows pins and never carries another user's data.
pub fn setup(confirm: bool) -> Done {
    use tbetter_core::config::{Config, Hide, Island, MotionSpeed, MotionStyle};
    if confirm {
        let message = w!("Install TBetter and BatteryHub for this Windows account?\n\nTBetter will replace the Windows taskbar. BatteryHub supplies wireless device readings. Both start at sign-in. Existing Wireless Battery installations are kept.\n\nMove the pointer to the bottom edge to reveal the dock. You can remove the apps in Settings > Apps > Installed apps.");
        if unsafe { MessageBoxW(None, message, w!("TBetter Setup"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2 | MB_SETFOREGROUND) } != IDYES {
            return Ok(());
        }
        install_battery()?;
    }
    if let Some(pid) = call(Call::Quit) {
        if !crate::guard::ended(pid, Duration::from_secs(10)) {
            return Err(wrong(tr("TBetter is still running")));
        }
    }
    let config = util::data_dir().join("config.toml");
    let mut cfg = Config::load(&config);
    if !config.exists() {
        cfg.general.size = 88.0;
        cfg.general.welcomed = true;
        cfg.look.style = MotionStyle::Calm;
        cfg.look.speed = MotionSpeed::Relaxed;
        cfg.bar.order = vec![Island::Pill, Island::Apps, Island::Tray, Island::Status, Island::Ai];
    }
    cfg.general.replace_taskbar = true;
    cfg.general.updates = false;
    cfg.bar.hide = Hide::Always;
    cfg.bar.reserve_space = false;
    cfg.bar.reserve_portrait = false;
    cfg.save(&config).map_err(wrong)?;
    install()?;
    set_startup(true, &install_path())
}

/// Whether this is the installed copy, and not one that runs from where it was downloaded to.
pub fn installed() -> bool {
    exe() == install_path()
}
/// Install from inside the running program. A second process does it, as this one has to leave for the installed copy.
pub fn begin() -> Done {
    Command::new(exe()).arg("--install").spawn().map(drop).map_err(wrong)
}
fn refresh_shortcut(path: &str) -> Done {
    apps::write_link(&shortcut(), path, "", tr("A shell for Windows 11"))?;
    let old = shortcut().with_file_name(legacy::LINK);
    if apps::link_target(&old.to_string_lossy()).is_some_and(|target| target.eq_ignore_ascii_case(path)) {
        let _ = std::fs::remove_file(old);
    }
    Ok(())
}

/// Copy this program to the user's programs, with a shortcut and an entry in Installed apps.
pub fn install() -> Done {
    // Shortcuts are written by a COM object.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? };
    let (from, to) = (exe(), install_path());
    if from != to {
        stop(&to)?;
        std::fs::create_dir_all(home()).map_err(wrong)?;
        std::fs::copy(&from, &to).map_err(wrong)?;
    }
    let path = to.to_string_lossy();
    refresh_shortcut(&path)?;
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    for (k, v) in [
        ("DisplayName", APP),
        ("DisplayVersion", env!("CARGO_PKG_VERSION")),
        ("Publisher", env!("CARGO_PKG_AUTHORS")),
        ("DisplayIcon", &path),
        ("InstallLocation", &home().to_string_lossy()),
        ("UninstallString", &format!("\"{path}\" --uninstall")),
    ] {
        util::reg_set_text(HKEY_CURRENT_USER, remove_key(), k, v)?;
    }
    for (k, v) in [("EstimatedSize", size), ("NoModify", 1), ("NoRepair", 1)] {
        util::reg_set_u32(HKEY_CURRENT_USER, remove_key(), k, v)?;
    }
    if from != to {
        // From now on Windows starts the installed copy, not the downloaded one.
        if util::reg_text(HKEY_CURRENT_USER, RUN, run_id()).is_some() {
            util::reg_set_text(HKEY_CURRENT_USER, RUN, run_id(), &format!("\"{path}\""))?;
        }
        let spawn = |flags: u32| Command::new(&to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(flags).spawn();
        let base = CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0;
        spawn(base | CREATE_BREAKAWAY_FROM_JOB.0).or_else(|_| spawn(base)).map_err(wrong)?;
    }
    Ok(())
}

/// After an update: *Installed apps* in Windows should show the version that is there now.
pub fn refresh() {
    let to = install_path();
    if exe() != to || util::reg_text(HKEY_CURRENT_USER, remove_key(), "DisplayVersion").is_none() {
        return;
    }
    // In-app updates skip the installer. Migrate only links to this copy,
    // leaving manually removed shortcuts and unrelated apps untouched.
    let old = shortcut().with_file_name(legacy::LINK);
    if old.is_file() && apps::link_target(&old.to_string_lossy()).is_some_and(|p| p.eq_ignore_ascii_case(&to.to_string_lossy())) {
        let _ = refresh_shortcut(&to.to_string_lossy());
    }
    let size = to.metadata().map(|m| m.len() / 1024).unwrap_or(0) as u32;
    let _ = util::reg_set_text(HKEY_CURRENT_USER, remove_key(), "DisplayName", APP);
    let _ = util::reg_set_text(HKEY_CURRENT_USER, remove_key(), "DisplayVersion", env!("CARGO_PKG_VERSION"));
    let _ = util::reg_set_u32(HKEY_CURRENT_USER, remove_key(), "EstimatedSize", size);
}

/// Undo all of it. Settings and lists are deleted only when the user says so.
pub fn uninstall() -> Done {
    let ask = |text: &str, kind| unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(APP), kind | MB_SETFOREGROUND) };
    if ask(tr("Remove TBetter from this computer?"), MB_YESNO | MB_ICONQUESTION) != IDYES {
        return Ok(());
    }
    let to = install_path();
    call(Call::Quit);
    std::thread::sleep(Duration::from_millis(1500));
    taskbar::restore();
    if claude_undo().is_ok() {
        // Both were only there to give the status line back.
        for f in [earlier_line(), before_us(&claude_settings())] {
            let _ = std::fs::remove_file(f);
        }
    }
    set_autostart(false)?;
    let _ = std::fs::remove_file(shortcut());
    crate::update::clean_beside(&to);
    util::reg_delete_tree(HKEY_CURRENT_USER, remove_key());
    // A folder chosen by a variable may hold more than our files.
    let ours = util::portable_home().is_none() && util::data_dir().exists();
    if ours && ask(tr("Delete your settings, notes and lists too?"), MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2) == IDYES {
        let _ = std::fs::remove_dir_all(util::data_dir());
    } else if ours {
        tbetter_core::store::forget(&util::data_dir());
    }
    ask(tr("TBetter has been removed."), MB_OK | MB_ICONINFORMATION);
    if exe() == to {
        // A running program cannot delete itself, so a command does it a moment later:
        // this one file, and its folder if nothing else is in it.
        let line = format!("/C ping -n 4 127.0.0.1 >nul & del /q \"{}\" & rmdir \"{}\"", to.display(), home().display());
        Command::new(util::system("cmd.exe")).raw_arg(line).current_dir(std::env::temp_dir()).creation_flags(CREATE_NO_WINDOW.0).spawn().map_err(wrong)?;
    } else {
        let _ = std::fs::remove_file(&to);
        let _ = std::fs::remove_dir(home());
    }
    Ok(())
}

pub fn failed(e: &Error) {
    if std::env::var_os("TBETTER_TEST").or_else(|| std::env::var_os(legacy::TEST)).is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("TBetter"), MB_OK | MB_ICONERROR);
    }
}

// Claude Code tells its status line command how much of the limits is used. Being that command
// is the documented way to know, and needs no access to the user's account.

const FLAG: &str = "--claude-statusline";

fn claude_settings() -> PathBuf {
    std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).unwrap_or_else(|| folder("USERPROFILE", ".claude")).join("settings.json")
}
/// Whose limits a status line tells. Who has several accounts gives each a folder of its own; the usual one is where every program is sent.
fn claude_account() -> String {
    let usual = util::reg_text(HKEY_CURRENT_USER, "Environment", "CLAUDE_CONFIG_DIR").map_or_else(|| folder("USERPROFILE", ".claude"), PathBuf::from);
    let dir = std::env::var_os("CLAUDE_CONFIG_DIR").map(PathBuf::from).filter(|d| *d != usual);
    dir.map_or(String::new(), |d| tbetter_core::usage::claude_account(&d.to_string_lossy()))
}
/// How the settings of Claude Code were before TBetter first changed them.
fn before_us(settings: &Path) -> PathBuf {
    let previous = settings.with_extension(legacy::BACKUP);
    if previous.is_file() { previous } else { settings.with_extension("json.before-tbetter") }
}
/// The status line the user had before, which keeps working.
fn earlier_line() -> PathBuf {
    util::data_dir().join("claude-line.txt")
}
fn read_settings() -> Result<serde_json::Map<String, serde_json::Value>, String> {
    let p = claude_settings();
    match std::fs::read_to_string(&p) {
        Ok(t) if t.trim().is_empty() => Ok(Default::default()),
        Ok(t) => match serde_json::from_str(t.trim_start_matches('\u{feff}')) {
            Ok(serde_json::Value::Object(m)) => Ok(m),
            // Better not to touch a file we do not understand.
            _ => Err(pair(tr("This file cannot be read"), p.display())),
        },
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Default::default()),
        Err(e) => Err(e.to_string()),
    }
}
fn write_settings(m: serde_json::Map<String, serde_json::Value>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(&serde_json::Value::Object(m)).map_err(|e| e.to_string())?;
    write_atomic(&claude_settings(), (text + "\n").as_bytes()).map_err(|e| e.to_string())
}
fn line_of(m: &serde_json::Map<String, serde_json::Value>) -> Option<&str> {
    m.get("statusLine")?.get("command")?.as_str()
}
/// Connected, and to a copy of TBetter that is still there: whoever moves or deletes it can connect again.
pub fn claude_ready() -> bool {
    read_settings().is_ok_and(|m| line_of(&m).is_some_and(|l| l.contains(FLAG) && copy(l).is_none_or(|p| p.is_file())))
}
/// Which copy of TBetter a status line runs. `None` if that is not plain to see: whoever has put a command of their own around it knows better.
fn copy(line: &str) -> Option<&Path> {
    let before = line.split_once(FLAG)?.0.trim();
    let p = before.strip_prefix('"').and_then(|p| p.strip_suffix('"')).unwrap_or(before);
    (Path::new(p).is_absolute() && !p.contains('"') && p.matches(':').count() == 1).then_some(Path::new(p))
}
/// Called only when the user asks for it.
pub fn claude_setup() -> Result<(), String> {
    let mut m = read_settings()?;
    let p = claude_settings();
    if !p.parent().is_some_and(|d| d.is_dir()) {
        return Err(tr("Claude Code was not found on this computer").into());
    }
    match line_of(&m) {
        Some(c) if c.contains(FLAG) => {}
        Some(c) => write_atomic(&earlier_line(), c.as_bytes()).map_err(|e| e.to_string())?,
        None => {
            let _ = std::fs::remove_file(earlier_line());
        }
    }
    let copy = before_us(&p);
    if p.exists() && !copy.exists() {
        std::fs::copy(&p, &copy).map_err(|e| e.to_string())?;
    }
    // Runs in whatever shell Claude Code uses: forward slashes work in all of them.
    let path = util::short_path(&exe()).replace('\\', "/");
    let path = if path.contains(' ') { format!("\"{path}\"") } else { path };
    let mut line = m.get("statusLine").and_then(|l| l.as_object()).cloned().unwrap_or_default();
    line.insert("type".into(), "command".into());
    line.insert("command".into(), format!("{path} {FLAG}").into());
    m.insert("statusLine".into(), line.into());
    write_settings(m)
}
/// Give the user their own status line back, and forget what Claude Code told.
pub fn claude_undo() -> Result<(), String> {
    for (_, f) in tbetter_core::store::claude_files(&util::data_dir()) {
        let _ = std::fs::remove_file(f);
    }
    let mut m = read_settings()?;
    if !line_of(&m).is_some_and(|c| c.contains(FLAG)) {
        return Ok(());
    }
    match std::fs::read_to_string(earlier_line()) {
        Ok(c) => m["statusLine"]["command"] = c.into(),
        Err(_) => {
            m.shift_remove("statusLine");
        }
    }
    write_settings(m)
}

/// Windows would look in its own folder first and find the `bash` of its Linux subsystem there.
fn git_bash() -> Option<PathBuf> {
    let windows = std::env::var("SystemRoot").unwrap_or("C:\\Windows".into()).to_lowercase();
    let path = std::env::var_os("PATH")?;
    let told = std::env::var_os("CLAUDE_CODE_GIT_BASH_PATH").map(PathBuf::from);
    let found = std::env::split_paths(&path).filter(|d| {
        let d = d.to_string_lossy().to_lowercase();
        !d.starts_with(&windows) && !d.contains("windowsapps")
    });
    told.into_iter().chain(found.map(|d| d.join("bash.exe"))).find(|p| p.is_file())
}

/// The status line itself: remember the limits, then print what the user's own line prints.
pub fn claude_line() {
    let mut json = String::new();
    let _ = std::io::stdin().read_to_string(&mut json);
    let plan = tbetter_core::usage::claude(&json, util::now());
    let file = crate::jobs::claude_file(&claude_account());
    if let Some(note) = tbetter_core::usage::claude_note(&std::fs::read_to_string(&file).unwrap_or_default(), &json) {
        let _ = write_atomic(&file, note.as_bytes());
    }
    if let Ok(line) = std::fs::read_to_string(earlier_line()) {
        let bash = (std::env::var_os("MSYSTEM").is_some() || std::env::var_os("SHELL").is_some()).then(git_bash).flatten();
        let args = if bash.is_some() { &["-c"][..] } else { &["-NoProfile", "-Command"][..] };
        let mut c = Command::new(bash.unwrap_or_else(|| util::system(r"WindowsPowerShell\v1.0\powershell.exe").into()));
        c.args(args).arg(line).stdin(Stdio::piped()).creation_flags(CREATE_NO_WINDOW.0);
        if let Ok(mut p) = c.spawn() {
            if let Some(mut i) = p.stdin.take() {
                let _ = i.write_all(json.as_bytes());
            }
            let _ = p.wait();
            return;
        }
    }
    let v: serde_json::Value = serde_json::from_str(&json).unwrap_or_default();
    let ai = tbetter_core::config::Config::load(&crate::app::file("config.toml")).ai;
    let what = if ai.count == tbetter_core::config::Count::Left { "left" } else { "used" };
    let mut out = v.pointer("/model/display_name").and_then(|m| m.as_str()).unwrap_or("Claude").to_string();
    for w in plan.iter().flat_map(|p| &p.windows) {
        out += &format!(" · {} {:.0}% {what}", if w.length < 86400 { "5h" } else { "7d" }, ai.shown(w.used / 100.0) * 100.0);
    }
    println!("{out}");
}

#[cfg(test)]
mod tests {
    use super::{copy, starts};
    use std::path::Path;

    #[test]
    fn notices_that_the_copy_to_start_is_gone() {
        let here = std::env::current_exe().unwrap().display().to_string();
        assert!(starts(&format!("\"{here}\"")) && starts(&here) && starts(&format!("\"{here}\" --later")));
        for gone in [format!("\"{here}.gone.exe\""), String::new(), r#""C:\Nowhere\TBetter.exe"#.into()] {
            assert!(!starts(&gone), "{gone}");
        }
    }
    #[test]
    fn knows_which_copy_a_status_line_runs() {
        assert_eq!(copy("C:/Apps/TBetter.exe --claude-statusline"), Some(Path::new("C:/Apps/TBetter.exe")));
        assert_eq!(copy("\"C:/My Apps/TBetter.exe\" --claude-statusline"), Some(Path::new("C:/My Apps/TBetter.exe")));
        for own in [
            "bash -c 'C:/Apps/TBetter.exe --claude-statusline | head -1'",
            "& \"C:/Apps/TBetter.exe\" --claude-statusline",
            "C:/wrap.exe C:/Apps/TBetter.exe --claude-statusline",
            "~/TBetter.exe --claude-statusline",
            "ccusage statusline",
        ] {
            assert_eq!(copy(own), None, "{own}");
        }
    }
}
