//! Discord desktop owns these controls. Never synthesize keys or fall back to
//! changing Windows audio if the client isn't exposing its voice panel.
use crate::{
    app::App,
    desk::{Action, Tool},
    jobs::{Link, Msg},
    state::{Act, State, What},
    ui::{g, Kind, Ui},
    views::topic,
};
use tbetter_core::{color::Color, Rect};
use tbetter_platform::{util, wins};
use std::{
    sync::mpsc::{self, SyncSender},
    time::Duration,
};
use windows::{
    core::{Interface, Result as WinResult, BSTR},
    Win32::{
        System::{Com::*, Variant::VARIANT},
        UI::{
            Accessibility::*,
            WindowsAndMessaging::{GetWindowThreadProcessId, IsWindowVisible},
        },
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Mic,
    Deafen,
    Leave,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Voice {
    pub window: isize,
    pub muted: Option<bool>,
    pub deaf: Option<bool>,
    pub leave: bool,
}

#[derive(Default)]
pub struct Panel {
    pub voice: Option<Voice>,
    channel: Option<SyncSender<Command>>,
    pending: Option<Command>,
    error: Option<&'static str>,
}

pub fn call_client(path: &str) -> bool {
    discord(path) || path.rsplit(['\\', '/']).next().is_some_and(|name| name.eq_ignore_ascii_case("Discord"))
}

fn discord(path: &str) -> bool {
    let name = path.rsplit(['\\', '/']).next().unwrap_or("");
    ["Discord.exe", "DiscordCanary.exe", "DiscordPTB.exe"].iter().any(|s| name.eq_ignore_ascii_case(s))
}

fn windows() -> Vec<isize> {
    wins::all()
        .into_iter()
        .filter(|&w| unsafe { IsWindowVisible(w).as_bool() && wins::class(w) == "Chrome_WidgetWin_1" && verified(util::id(w)) })
        .map(util::id)
        .collect()
}

fn verified(w: isize) -> bool {
    let mut pid = 0;
    unsafe {
        GetWindowThreadProcessId(util::hwnd(w), Some(&mut pid));
    }
    pid != 0 && util::process_path(pid).is_some_and(|p| discord(&p))
}

struct Switch {
    button: IUIAutomationElement,
    flag: Option<IUIAutomationTogglePattern>,
    on: bool,
}

impl Switch {
    fn read(button: IUIAutomationElement, name: &str, main: bool) -> Option<Self> {
        unsafe {
            let flag = button.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId).ok();
            let on = if let Some(pattern) = &flag {
                match pattern.CurrentToggleState().ok()? {
                    state if state == ToggleState_On => true,
                    state if state == ToggleState_Off => false,
                    _ => return None,
                }
            } else {
                // The pop-out's mic is an Invoke button with a changing name.
                if main {
                    return None;
                }
                name == "Unmute"
            };
            Some(Self { button, flag, on })
        }
    }
    fn press(&self) -> WinResult<()> {
        unsafe {
            if let Some(flag) = &self.flag {
                flag.Toggle()
            } else {
                self.button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)?.Invoke()
            }
        }
    }
}

#[derive(Default)]
struct Controls {
    window: isize,
    mic: Option<Switch>,
    phones: Option<Switch>,
    disconnect: Option<IUIAutomationInvokePattern>,
}

impl Controls {
    fn voice(&self) -> Voice {
        Voice { window: self.window, muted: self.mic.as_ref().map(|m| m.on), deaf: self.phones.as_ref().map(|m| m.on), leave: self.disconnect.is_some() }
    }

    fn press(&self, cmd: Command) -> Option<()> {
        if !verified(self.window) {
            return None;
        }
        match cmd {
            Command::Mic => self.mic.as_ref()?.press(),
            Command::Deafen => self.phones.as_ref()?.press(),
            Command::Leave => unsafe { self.disconnect.as_ref()?.Invoke() },
        }
        .ok()
    }
}

struct Client {
    api: IUIAutomation,
    condition: IUIAutomationCondition,
    cache: IUIAutomationCacheRequest,
}

impl Client {
    fn new() -> WinResult<Self> {
        unsafe {
            let api: IUIAutomation = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
            if let Ok(timed) = api.cast::<IUIAutomation2>() {
                let _ = timed.SetConnectionTimeout(800);
                let _ = timed.SetTransactionTimeout(800);
            }
            let named = |name: &str| api.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)));
            let mut condition = named("Mute")?;
            for name in ["Unmute", "Deafen", "Undeafen", "Disconnect", "Leave Call", "Leave call"] {
                condition = api.CreateOrCondition(&condition, &named(name)?)?;
            }
            let button = api.CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(UIA_ButtonControlTypeId.0))?;
            let condition = api.CreateAndCondition(&button, &condition)?;
            let cache = api.CreateCacheRequest()?;
            for prop in [UIA_NamePropertyId, UIA_ClassNamePropertyId, UIA_IsEnabledPropertyId, UIA_IsOffscreenPropertyId] {
                cache.AddProperty(prop)?;
            }
            Ok(Self { api, condition, cache })
        }
    }

    fn scan(&self, window: isize) -> WinResult<Controls> {
        unsafe {
            let root = self.api.ElementFromHandle(util::hwnd(window))?;
            let buttons = root.FindAllBuildCache(TreeScope_Descendants, &self.condition, &self.cache)?;
            let mut controls = Controls { window, ..Default::default() };
            let mut leave = None;
            for i in 0..buttons.Length()? {
                let b = buttons.GetElement(i)?;
                if !b.CachedIsEnabled()?.as_bool() || b.CachedIsOffscreen()?.as_bool() {
                    continue;
                }
                let name = b.CachedName()?.to_string();
                let class = b.CachedClassName()?.to_string();
                let has = |prefix: &str| class.split_ascii_whitespace().any(|x| x.starts_with(prefix));
                let main = has("audioButtonWithMenu_");
                match name.as_str() {
                    "Mute" | "Unmute" if main || (has("centerButton_") && controls.mic.is_none()) => controls.mic = Switch::read(b, &name, main),
                    "Deafen" | "Undeafen" if main => controls.phones = Switch::read(b, &name, true),
                    "Disconnect" | "Leave Call" | "Leave call" => {
                        // An app integration can also have a Disconnect button.
                        // Only the user's voice panel may end a call.
                        if self
                            .api
                            .ControlViewWalker()?
                            .GetParentElement(&b)?
                            .CurrentClassName()?
                            .to_string()
                            .split_ascii_whitespace()
                            .any(|c| c.starts_with("panels_"))
                        {
                            leave = b.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId).ok();
                        }
                    }
                    _ => {}
                }
            }
            if controls.phones.is_some() {
                controls.disconnect = leave;
            }
            Ok(controls)
        }
    }

    fn find(&self, preferred: isize) -> Controls {
        let mut handles = windows();
        handles.sort_by_key(|&w| w != preferred);
        let mut best = Controls::default();
        for w in handles {
            if let Ok(found) = self.scan(w) {
                if found.phones.is_some() {
                    return found;
                }
                if best.mic.is_none() {
                    best = found;
                }
            }
        }
        best
    }
}

const UNAVAILABLE: &str = "Open Discord and make sure its voice controls are visible.";
pub struct Update {
    generation: u64,
    voice: Voice,
    command: Option<Command>,
    error: Option<&'static str>,
}

// One COM apartment while the panel is open. Dropping the sender on close
// wakes the worker immediately. A taskbar click alone does a single operation.
fn worker(link: Link, generation: u64, mut command: Option<Command>, receive: Option<mpsc::Receiver<Command>>) {
    util::thread("Discord controls", move || {
        let Ok(client) = Client::new() else {
            link.send(Msg::Discord(Update { generation, voice: Voice::default(), command, error: Some(UNAVAILABLE) }));
            return;
        };
        let mut last: Option<Voice> = None;
        loop {
            let mut controls = client.find(last.map_or(0, |v| v.window));
            let mut error = None;
            if let Some(cmd) = command {
                let before = controls.voice();
                // Never turn the mic back on because a stale Mute label
                // survived a state change in Discord. Re-read instead.
                if last.is_some_and(|seen| seen.window != before.window || changed(cmd, seen, before)) {
                    error = Some("Voice controls changed in Discord. Check the current state.");
                } else if controls.press(cmd).is_none() {
                    error = Some(UNAVAILABLE);
                } else {
                    // Discord commits both switch values asynchronously on deafen.
                    for ms in [60, 140, 300] {
                        std::thread::sleep(Duration::from_millis(ms));
                        controls = client.find(before.window);
                        if changed(cmd, before, controls.voice()) {
                            break;
                        }
                    }
                    if !changed(cmd, before, controls.voice()) {
                        error = Some("Discord hasn’t confirmed the change. Check the call in Discord.");
                    }
                }
            }
            let voice = controls.voice();
            if last != Some(voice) || command.is_some() {
                link.send(Msg::Discord(Update { generation, voice, command, error }));
                last = Some(voice);
            }
            let Some(rx) = &receive else {
                break;
            };
            command = match rx.recv_timeout(Duration::from_millis(1500)) {
                Ok(cmd) => Some(cmd),
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
                Err(mpsc::RecvTimeoutError::Timeout) => None,
            };
        }
    });
}

fn changed(cmd: Command, before: Voice, after: Voice) -> bool {
    match cmd {
        Command::Mic => after.muted.is_some() && before.muted != after.muted,
        Command::Deafen => after.deaf.is_some() && before.deaf != after.deaf,
        Command::Leave => before.leave && !after.leave && after.window == before.window,
    }
}

impl App {
    pub fn watch_discord(&mut self) {
        let (tx, rx) = mpsc::sync_channel(1);
        self.st.desk.discord = Panel { channel: Some(tx), ..Default::default() };
        worker(self.link.clone(), self.st.desk.generation, None, Some(rx));
    }
    pub fn discord_click(&mut self, cmd: Command) {
        let d = &mut self.st.desk;
        if d.discord.pending.is_some() {
            return;
        }
        d.discord.pending = Some(cmd);
        d.discord.error = None;
        if d.discord.channel.as_ref().is_none_or(|tx| tx.try_send(cmd).is_err()) {
            worker(self.link.clone(), d.generation, Some(cmd), None);
        }
    }
    pub fn discord_result(&mut self, u: Update) {
        if self.st.desk.generation != u.generation {
            return;
        }
        let open = self.panel() == Some(&What::Desk(Tool::Calls));
        let panel = &mut self.st.desk.discord;
        if u.command.is_some() {
            panel.pending = None;
        }
        if open {
            panel.voice = Some(u.voice);
            panel.error = u.error;
            self.dirty |= topic::VIEW | topic::PILL;
        } else if let (Some(_), Some(error)) = (u.command, u.error) {
            self.say("Discord", error);
        }
    }
}

fn app(st: &State) -> Option<&tbetter_platform::apps::App> {
    st.apps.iter().find(|a| a.name.eq_ignore_ascii_case("Discord") || discord(&a.target))
}

pub fn logo(ui: &Ui, r: Rect) {
    let st = ui.st;
    // Prefer the client using the mic when desktop, PTB and Canary coexist.
    let active = st.in_use.microphone.iter().find(|s| discord(s));
    let client = active.and_then(|s| s.rsplit(['\\', '/']).next());
    let bitmap = active
        .filter(|s| s.contains(['\\', '/']))
        .and_then(|path| st.icon(path))
        .or_else(|| {
            let window = st.wins.iter().find(|w| {
                let name = w.exe.rsplit(['\\', '/']).next().unwrap_or("");
                client.map_or_else(|| discord(name), |exe| exe.eq_ignore_ascii_case(name))
            })?;
            st.icon(&window.exe)
        })
        .or_else(|| app(st).and_then(|a| st.icon(&a.id)));
    if let Some(bitmap) = bitmap {
        ui.p.image_fit(&bitmap, r, 1.);
    } else {
        ui.p.icon(g::HEADPHONES, r, r.h * 0.76, ui.c.text);
    }
}

fn glyph(ui: &Ui, r: Rect, cmd: Command, on: bool, size: f32, color: Color) {
    let icon = match cmd {
        Command::Mic if on => g::MIC_OFF,
        Command::Mic => g::MIC,
        Command::Deafen => g::HEADPHONES,
        Command::Leave => '\u{E778}', // HangUp
    };
    ui.p.icon(icon, r, size, color);
    if cmd == Command::Deafen && on {
        let d = size * 0.43;
        ui.p.outline(&[(r.cx() - d, r.cy() - d), (r.cx() + d, r.cy() + d)], 1.9, color, None);
    }
}

pub fn shortcut(ui: &mut Ui, r: Rect, cmd: Command) {
    let v = ui.st.desk.discord.voice.unwrap_or_default();
    let (label, active) = match cmd {
        Command::Mic => ("Toggle Discord mute", v.muted),
        Command::Deafen => ("Toggle Discord deafen", v.deaf),
        Command::Leave => return,
    };
    let on = active == Some(true);
    glyph(ui, r, cmd, on, 16., if on { ui.c.bad } else { ui.c.text });
    ui.spot(r, label, 10., Act::Desk(Action::Discord(cmd))).tip = Some(label.into());
}

fn tile(ui: &mut Ui, r: Rect, cmd: Command, active: Option<bool>) {
    let c = ui.c;
    let on = active == Some(true);
    let label = match (cmd, on) {
        (Command::Mic, false) => tbetter_core::i18n::tr("Mute"),
        (Command::Mic, true) => tbetter_core::i18n::tr("Unmute"),
        (Command::Deafen, false) => tbetter_core::i18n::tr("Deafen"),
        (Command::Deafen, true) => tbetter_core::i18n::tr("Undeafen"),
        (Command::Leave, _) => tbetter_core::i18n::tr("Disconnect"),
    };
    let enabled = active.is_some();
    let end = cmd == Command::Leave;
    let red = enabled && (end || on);
    let ink = if !enabled {
        c.faint
    } else if red {
        c.bad
    } else {
        c.text
    };
    ui.plate(r, 15., if red { c.bad.alpha(0.15) } else { c.track });
    glyph(ui, r.center(36., 34.).offset(0., -11.), cmd, on, 23., ink);
    let label_rect = r.center(r.w - 4., 22.).offset(0., 16.);
    ui.center(if ui.st.desk.discord.pending == Some(cmd) { "…" } else { label }, label_rect, 13., 600, ink);
    if enabled {
        let spot = ui.spot(r, label, 15., Act::Desk(Action::Discord(cmd)));
        if !end {
            spot.role = crate::ui::Role::Toggle(on);
        }
    }
}

pub fn draw(ui: &mut Ui, mut a: Rect, foot: Rect) {
    use crate::state::Quick;
    let (st, c) = (ui.st, ui.c);
    let panel = &st.desk.discord;
    let v = panel.voice.unwrap_or_default();
    let count = st.sound.inputs.len();
    let h = ((a.h - 35. * count.clamp(1, 3) as f32) / 240.).clamp(0.76, 1.);
    let mut card = a.cut_top(68. * h);
    ui.wash(card, 16., tbetter_core::color::rgb(0x5865f2), 0.08);
    card = card.inset(12., 0.);
    logo(ui, card.cut_left(42.).center(38., 38.));
    card.cut_left(10.);
    let open = if v.window != 0 {
        Some(Act::Window(v.window))
    } else {
        st.wins.iter().find(|w| discord(&w.exe)).map(|w| Act::Window(w.hwnd)).or_else(|| app(st).map(|a| Act::Launch(a.id.clone())))
    };
    if let Some(action) = open {
        let width = if card.w < 275. { 40. } else { 120. };
        let button = card.cut_right(width).center(width, 34.);
        if width < 100. {
            ui.icon_button(button, g::WINDOW, tbetter_core::i18n::tr("Open Discord"), action);
        } else {
            ui.button(button, Some(g::WINDOW), tbetter_core::i18n::tr("Open Discord"), Kind::Normal, action);
        }
        card.cut_right(5.);
    }
    let status = if panel.voice.is_none() {
        tbetter_core::i18n::tr("Checking voice controls…")
    } else if v.leave {
        tbetter_core::i18n::tr("Voice connected")
    } else if v.muted.is_some() || v.deaf.is_some() {
        tbetter_core::i18n::tr("Voice controls available")
    } else {
        tbetter_core::i18n::tr("Voice controls unavailable")
    };
    let mut title = card.center(card.w, 43.);
    ui.text("Discord", title.cut_top(23.), 17., 600, c.text);
    let dot = title.cut_left(14.);
    ui.p.circle(dot.cx() - 2., dot.cy(), 3.5, if v.leave { c.good } else { c.dim });
    ui.text(status, title, 12., 500, c.dim);
    a.cut_top(9. * h);
    let cols = a.cut_top(78. * h).columns(3, 9.);
    tile(ui, cols[0], Command::Mic, v.muted);
    tile(ui, cols[1], Command::Deafen, v.deaf);
    tile(ui, cols[2], Command::Leave, v.leave.then_some(false));
    let mut heading = a.cut_top(43. * h);
    ui.text(tbetter_core::i18n::tr("Windows audio"), heading.cut_left(121.), 14., 600, c.text);
    ui.right(tbetter_core::i18n::tr("Affects other apps"), heading, 12., 400, c.dim);
    let sound = a.cut_top(39. * h).columns(3, 8.);
    ui.button(sound[0], Some(g::MIC), tbetter_core::i18n::tr("Toggle mic"), Kind::Normal, Act::Desk(Action::Mic)).tip = Some(tbetter_core::i18n::tr("Toggle the Windows communications microphone").into());
    ui.button(sound[1], Some(if st.sound.muted { g::MUTE } else { g::SPEAKER }), if st.sound.muted { tbetter_core::i18n::tr("Unmute PC") } else { tbetter_core::i18n::tr("Mute PC") }, Kind::Normal, Act::Mute);
    ui.button(sound[2], Some(g::SLIDERS), tbetter_core::i18n::tr("Mixer"), Kind::Normal, Act::Open(What::Quick(Quick::Sound)));
    a.cut_top(7. * h);
    let per = ((a.h / 32.).floor() as usize).clamp(1, 3);
    let error = panel.error.or_else(|| (panel.voice.is_some() && (v.muted.is_none() || v.deaf.is_none())).then_some(UNAVAILABLE));
    let page = if count > per && error.is_some() { a.cut_bottom(34.) } else { foot };
    let per = if count > per && error.is_some() { per.saturating_sub(1).max(1) } else { per };
    let row_h = (a.h / per as f32).min(44.);
    let off = crate::desk::pager(ui, page, count, per);
    for dev in st.sound.inputs.iter().skip(off).take(per) {
        let row = a.cut_top(row_h.min(a.h)).inset(0., 2.);
        let chosen = st.sound.input == dev.id;
        let mut body = row.inset(13., 0.);
        ui.plate(row, 12., if chosen { c.accent.alpha(0.12) } else { c.card });
        ui.p.icon(g::MIC, body.cut_left(21.), 15., if chosen { c.accent } else { c.dim });
        body.cut_left(6.);
        if chosen {
            ui.p.icon(g::CHECK, body.cut_right(23.), 15., c.accent);
        }
        ui.text(&dev.name, body, 13., 500, c.text);
        ui.spot(row, &dev.name, 12., Act::Desk(Action::Input(dev.id.clone())));
    }
    if let Some(msg) = error {
        ui.text(msg, foot, 12., 500, c.warn);
    } else if count <= per {
        let mut line = foot;
        ui.p.icon(g::MIC, line.cut_left(23.), 13., c.dim);
        let names = st.in_use.microphone.iter().take(4).map(|n| util::file_stem(n)).collect::<Vec<_>>();
        ui.text(
            &if names.is_empty() { tbetter_core::i18n::tr("No microphone activity detected").to_string() } else { tbetter_core::i18n::tr("Using the mic · {}").replace("{}", &names.join(", ")) },
            line,
            12.,
            400,
            c.dim,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_discord_desktop_clients() {
        for path in [r"C:\apps\Discord.exe", "DiscordPTB.EXE", "discordcanary.exe"] {
            assert!(discord(path));
        }
        for path in ["Discord.exe.bak", "NotDiscord.exe", r"C:\Discord.exe\Update.exe", "chrome.exe"] {
            assert!(!discord(path));
        }
    }
    #[test]
    fn confirm_the_requested_switch() {
        let live = Voice { window: 1, muted: Some(false), deaf: Some(false), leave: true };
        let muted = Voice { muted: Some(true), ..live };
        assert!(changed(Command::Mic, live, muted));
        assert!(!changed(Command::Deafen, live, muted));
        assert!(!changed(Command::Mic, muted, Voice::default()));
        assert!(!changed(Command::Leave, live, Voice::default()));
        assert!(changed(Command::Leave, live, Voice { leave: false, ..live }));
        assert!(changed(Command::Deafen, live, Voice { deaf: Some(true), ..muted }));
    }
    #[test]
    #[ignore = "reads Discord desktop accessibility controls without activating them"]
    fn inspect_discord() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let client = Client::new().unwrap();
        let now = std::time::Instant::now();
        let controls = client.find(0);
        let v = controls.voice();
        println!("Read only {:?} in {:?}", v, now.elapsed());
        assert!(v.muted.is_some() && v.deaf.is_some());
    }
}
