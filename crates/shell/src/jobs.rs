//! Work done away from the interface: files, network, pictures. Each job sends its result back.
use smooth_core::agents::Agent;
use smooth_core::color::Color;
use smooth_core::date::{self, Date};
use smooth_core::feeds::{self, Town, Weather};
use smooth_core::i18n::tr;
use smooth_core::ics::{self, Event};
use smooth_core::removal::Remove;
use smooth_core::stash::{is_shot, Picture, StashKind};
use smooth_core::usage::{self, Plan};
use smooth_platform as os;
use smooth_platform::image::Pixels;
use smooth_platform::util::{data_dir, hwnd, thread, to_local};
use smooth_platform::Post;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Everything that arrives from other threads.
pub enum Msg {
    LoadPhoto(String),
    ThemePhoto(String, Option<Pixels>),
    Ring(crate::connections::Response),
    Desk(crate::connections::Response),
    Key(os::keys::Key),
    Track(Option<os::media::Track>),
    Players(Vec<os::media::Player>),
    Levels(os::audio::Levels),
    Sound(os::audio::Sound),
    Net(os::net::Net),
    Screens(Vec<os::power::Screen>),
    PowerSnapshot(u64, Option<os::power::Mode>, Vec<os::power::Plan>),
    KeyboardCharge(os::ak820::Status),
    InUse(os::privacy::InUse),
    Notes(os::notify::Event),
    Tray(os::tray::Event),
    Windows(os::wins::Change),
    Stats(os::stats::Stats, Option<Vec<os::stats::Process>>),
    Copied(Copied),
    /// The pointer moves with something dragged out of the stash.
    Dragged,
    /// It has been let go; `true` when somebody took it.
    Taken(bool),
    Icon(String, Option<Pixels>),
    LibraryIcons(u64, Vec<(String, Pixels)>),
    /// The id and the name of an app that is gone, or what went wrong.
    Uninstalled(String, String, Result<(), String>),
    Apps(Vec<os::apps::App>, Vec<smooth_core::search::Name>),
    /// Installed apps changed on this computer.
    AppsChanged,
    /// What is pinned to the Windows taskbar.
    Pins(Vec<smooth_core::tasks::Shortcut>),
    Name(String, String),
    Recent(Vec<(String, String)>),
    Files(u64, String, Vec<os::files::Hit>),
    Weather(Option<Weather>),
    Towns(Vec<Town>),
    Events(Vec<Event>),
    Github(Vec<(Date, u8, u32)>),
    LimitFiles,
    Limits(Vec<Plan>, Found),
    Release(crate::update::Answer),
    /// How much of the new version is here, 0–1.
    Fetched(f32),
    /// It is in place, or what went wrong.
    Updated(Result<(), String>),
    /// The threads of T3 Code, if they could be read.
    Agents(Option<Vec<Agent>>),
    /// A small picture of the desktop, its colour, and blurred ones for glass, by screen.
    Wallpaper(Pixels, Option<Color>, Vec<(isize, Pixels)>),
    Wallpapers(Vec<String>),
    ChosenIcon(String, String),
    /// Colour under the pointer while picking; `true` when it was clicked.
    Picked(Option<(Color, i32, i32, bool)>),
}

/// A way back to the interface's thread, which it wakes up.
#[derive(Clone)]
pub struct Link {
    tx: Sender<Msg>,
    host: isize,
    woken: Arc<AtomicBool>,
}
impl Link {
    pub fn new(host: isize) -> (Link, Receiver<Msg>) {
        let (tx, rx) = channel();
        (Link { tx, host, woken: Default::default() }, rx)
    }
    pub fn send(&self, m: Msg) {
        let _ = self.tx.send(m);
        // One wake-up is enough for any number of messages.
        if !self.woken.swap(true, SeqCst) {
            unsafe {
                let _ = PostMessageW(Some(hwnd(self.host)), crate::win::WAKE, WPARAM(0), LPARAM(0));
            }
        }
    }
    /// Call before reading the messages.
    pub fn awake(&self) {
        self.woken.store(false, SeqCst);
    }
    pub fn post<T: 'static>(&self, wrap: fn(T) -> Msg) -> Post<T> {
        let me = Mutex::new(self.clone());
        Arc::new(move |v| me.lock().unwrap().send(wrap(v)))
    }
}

pub enum PowerRequest {
    Refresh,
    Mode(os::power::Mode),
    Plan(u128),
}

/// One ordered stream for reads and writes. Opening Quick repeatedly can reuse
/// a pending read. A new user choice invalidates every earlier snapshot.
#[derive(Default)]
pub struct PowerRequests {
    tx: Option<Sender<(u64, PowerRequest)>>,
    revision: u64,
    pending: bool,
}
impl PowerRequests {
    pub fn send(&mut self, link: &Link, request: PowerRequest) {
        if self.pending && matches!(request, PowerRequest::Refresh) {
            return;
        }
        self.revision = self.revision.wrapping_add(1);
        let tx = self.tx.get_or_insert_with(|| {
            let link = link.clone();
            let (tx, rx) = channel::<(u64, PowerRequest)>();
            thread("power plans", move || {
                while let Ok(mut job) = rx.recv() {
                    loop {
                        match job.1 {
                            PowerRequest::Refresh => {}
                            PowerRequest::Mode(m) => {
                                os::power::set_mode(m);
                            }
                            PowerRequest::Plan(id) => {
                                os::power::set_plan(id);
                            }
                        }
                        match rx.try_recv() {
                            Ok(next) => job = next,
                            Err(_) => break,
                        }
                    }
                    link.send(Msg::PowerSnapshot(job.0, os::power::mode(), os::power::plans()));
                }
            });
            tx
        });
        self.pending = tx.send((self.revision, request)).is_ok();
        if !self.pending {
            self.tx = None;
        }
    }

    pub fn accept(&mut self, revision: u64) -> bool {
        if !self.pending || revision != self.revision {
            return false;
        }
        self.pending = false;
        true
    }
}

#[test]
fn power_requests_merge_reads_and_ignore_stale_replies() {
    // Inject a channel so the test never touches the machine's power settings.
    let (tx, rx) = channel();
    let (link, _messages) = Link::new(0);
    let mut requests = PowerRequests { tx: Some(tx), ..Default::default() };
    requests.send(&link, PowerRequest::Refresh);
    requests.send(&link, PowerRequest::Refresh);
    requests.send(&link, PowerRequest::Plan(7));
    requests.send(&link, PowerRequest::Mode(os::power::Mode::Efficiency));
    assert!(matches!(rx.try_recv(), Ok((1, PowerRequest::Refresh))));
    assert!(matches!(rx.try_recv(), Ok((2, PowerRequest::Plan(7)))));
    assert!(matches!(rx.try_recv(), Ok((3, PowerRequest::Mode(os::power::Mode::Efficiency)))));
    assert!(rx.try_recv().is_err());
    assert!(!requests.accept(1));
    assert!(!requests.accept(2));
    assert!(requests.accept(3));
    assert!(!requests.accept(3));
}

/// Loads pictures. Windows takes some 35 ms for one icon of a store app, hence several threads.
pub struct Loader(Sender<String>);
impl Loader {
    pub fn new(link: &Link, limited: bool) -> Loader {
        let (tx, rx) = channel::<String>();
        let rx = Arc::new(Mutex::new(rx));
        // Avoid competing for the same small working set while loading shell icons.
        for _ in 0..(if limited { 1 } else { 4 }) {
            let (rx, link) = (rx.clone(), link.clone());
            thread("pictures", move || {
                use windows::Win32::System::Threading::*;
                unsafe { let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL); }
                loop {
                    let Ok(key) = rx.lock().unwrap().recv() else { return };
                    let p = crate::icons::load(&key);
                    link.send(Msg::Icon(key, p));
                }
            });
        }
        Loader(tx)
    }
    pub fn load(&self, key: String) {
        let _ = self.0.send(key);
    }
}

pub struct Copied {
    pub kind: StashKind,
    pub picture: Option<Picture>,
    /// A small version of a screenshot, to show at once.
    pub small: Option<Pixels>,
    pub at: (i32, i32),
    pub lightshot: bool,
}

/// Reads what was copied, when told that something was. Programs may take their time to hand it over,
/// and a big picture takes a while to save.
pub fn clips(link: &Link) -> Sender<(i32, i32)> {
    let (tx, rx) = channel::<(i32, i32)>();
    let link = link.clone();
    thread("clipboard", move || {
        let mut sequence = 0;
        while let Ok(mut at) = rx.recv() {
            // Of several in a row only the last is still there.
            while let Ok(latest) = rx.try_recv() { at = latest; }
            // What we copied ourselves is already where it belongs.
            if os::clipboard::owner() == link.host {
                continue;
            }
            // Asked first: the program may be gone once its picture has been read.
            let from = os::clipboard::owner_program().unwrap_or_default();
            let plain = |kind| Some(Copied { kind, picture: None, small: None, at, lightshot: false });
            let c = os::clipboard::read_changed(0, &mut sequence).and_then(|c| match c {
                os::clipboard::Clip::Text(t) => plain(StashKind::Text(t)),
                os::clipboard::Clip::Files(f) => plain(StashKind::Files(f)),
                os::clipboard::Clip::Image(p) => keep_picture(&p, None, &from, at),
                os::clipboard::Clip::Png(b) => keep_picture(&os::image::decode(&b, 0).ok()?, Some(&b), &from, at),
            });
            if let Some(c) = c {
                link.send(Msg::Copied(c));
            }
        }
    });
    tx
}
/// The longer side of a picture that is looked at closely.
pub const BIG: u32 = 720;
/// Save a picture that was copied. It gets a name that says something wherever it is dragged to, in a
/// folder of its own.
fn keep_picture(p: &Pixels, png: Option<&[u8]>, from: &str, at: (i32, i32)) -> Option<Copied> {
    let shot = is_shot(from, os::keys::since_snip());
    let dir = data_dir().join("stash");
    // The same picture gets the same name, so copying it twice keeps it once.
    let sum = p.bgra.as_chunks::<8>().0.iter().fold(p.w as u64 * 31 + p.h as u64, |h, c| (h.rotate_left(5) ^ u64::from_le_bytes(*c)).wrapping_mul(0x517c_c1b7_2722_0a95));
    let own = dir.join(format!("{sum:016x}"));
    // Versions before 0.4 had no folders.
    let old = own.with_extension("png");
    let there = || std::fs::read_dir(&own).ok()?.flatten().map(|e| e.path()).find(|p| p.extension().is_some_and(|e| e == "png"));
    let path = match Some(old).filter(|o| o.exists()).or_else(there) {
        Some(p) => p,
        None => {
            std::fs::create_dir_all(&own).ok()?;
            let what = if shot { tr("Screenshot") } else { tr("Picture") };
            let path = own.join(format!("{what} {}.png", date::stamp(os::util::local_now())));
            match png {
                Some(b) => smooth_core::store::write_atomic(&path, b).ok()?,
                None => os::image::save_png(&path, p).ok()?,
            }
            path
        }
    };
    let k = (BIG as f32 / p.w.max(p.h) as f32).min(1.0);
    Some(Copied {
        at,
        lightshot: os::util::file_stem(from).eq_ignore_ascii_case("lightshot"),
        picture: Some(Picture { w: p.w, h: p.h, bytes: path.metadata().map_or(0, |m| m.len()), shot }),
        small: shot.then(|| p.shrink((p.w as f32 * k) as u32, (p.h as f32 * k) as u32)),
        kind: StashKind::Image(path.to_string_lossy().into_owned()),
    })
}

/// Measures the computer when asked: `Some(true)` also lists what takes the most memory, `Some(false)` processor.
pub fn stats(link: &Link) -> Sender<Option<bool>> {
    let (tx, rx) = channel::<Option<bool>>();
    let link = link.clone();
    thread("stats", move || {
        let mut s = os::stats::Sampler::default();
        while let Ok(mut top) = rx.recv() {
            while let Ok(t) = rx.try_recv() {
                top = t;
            }
            let now = s.sample();
            link.send(Msg::Stats(now, top.map(|m| s.top(6, m))));
        }
    });
    tx
}

static APPS: AtomicU64 = AtomicU64::new(0);
pub fn apps(link: &Link) {
    let link = link.clone();
    let turn = APPS.fetch_add(1, SeqCst) + 1;
    thread("apps", move || {
        // Quick to read, so the bar does not wait for the list of apps to have its pins.
        link.send(Msg::Pins(os::apps::taskbar_pins()));
        let mut v = os::apps::installed();
        for g in os::apps::steam() {
            // Steam puts shortcuts of its own into the Start menu.
            if !v.iter().any(|a| a.name == g.name) {
                v.push(g);
            }
        }
        v.sort_by_cached_key(|a| a.name.chars().flat_map(|c| smooth_core::search::fold(c).to_lowercase()).collect::<String>());
        // A newer scan has started in the meantime.
        if APPS.load(SeqCst) == turn {
            let names = v.iter().map(|a| smooth_core::search::Name::new(&a.name)).collect();
            link.send(Msg::Apps(v, names));
        }
    });
}
/// Remove an app, and tell when it is gone. An uninstaller asks questions and starts others to do the
/// work, so what counts is the list of Windows. After ten minutes nobody waits any more.
pub fn uninstall(link: &Link, a: os::apps::App) {
    let link = link.clone();
    thread("uninstall", move || {
        let there = || match &a.remove {
            Remove::Entry(e) => os::apps::listed(e),
            Remove::Steam(_) => os::apps::steam().iter().any(|g| g.id == a.id),
            _ => false,
        };
        let done = match os::apps::uninstall(&a.remove) {
            Ok(false) => return,
            Ok(true) => {
                let mut turns = 0;
                while there() {
                    turns += 1;
                    if turns > 300 {
                        return;
                    }
                    std::thread::sleep(Duration::from_secs(2));
                }
                Ok(())
            }
            Err(e) => Err(e),
        };
        link.send(Msg::Uninstalled(a.id, a.name, done));
    });
}
pub fn describe(link: &Link, exe: String) {
    let link = link.clone();
    thread("name", move || {
        let name = os::wins::describe(&exe);
        link.send(Msg::Name(exe, name));
    });
}
pub fn recent(link: &Link) {
    let link = link.clone();
    thread("recent", move || link.send(Msg::Recent(os::apps::recent(6))));
}
pub fn wallpapers(link: &Link) {
    let link = link.clone();
    thread("wallpapers", move || link.send(Msg::Wallpapers(os::wallpaper::choices(60))));
}

static QUERY: AtomicU64 = AtomicU64::new(0);
/// Invalidate outstanding index reads at edit time rather than waiting
/// for the next debounce, including on Escape and one-character queries.
pub fn cancel_files() {
    QUERY.fetch_add(1, SeqCst);
}

pub fn current_query(turn: u64) -> bool {
    QUERY.load(SeqCst) == turn
}

pub fn files(link: &Link, query: String) {
    let link = link.clone();
    let turn = QUERY.fetch_add(1, SeqCst) + 1;
    thread("files", move || {
        const MAX: usize = 8;
        // Something else may be typed in the meantime.
        let current = || current_query(turn);
        if !current() { return; }
        let mut hits = os::files::search(&query, MAX).unwrap_or_default();
        if !current() { return; }
        if hits.len() == MAX {
            link.send(Msg::Files(turn, query, hits));
            return;
        }
        if !hits.is_empty() {
            link.send(Msg::Files(turn, query.clone(), hits.clone()));
        }
        if current() {
            let more = os::files::elsewhere_while(&query, MAX - hits.len(), current);
            if !more.is_empty() && current() {
                hits.extend(more);
                link.send(Msg::Files(turn, query, hits));
            }
        }
    });
}

pub fn weather(link: &Link, t: &Town) {
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.3}&longitude={:.3}&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,weather_code,is_day&hourly=temperature_2m,weather_code,precipitation_probability&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=7",
        t.lat, t.lon
    );
    let link = link.clone();
    thread("weather", move || link.send(Msg::Weather(os::web::get(&url).ok().and_then(|j| feeds::weather(&j)))));
}
pub fn towns(link: &Link, name: &str) {
    let lang = if smooth_core::i18n::polish() { "pl" } else { "en" };
    let url = format!("https://geocoding-api.open-meteo.com/v1/search?count=6&language={lang}&name={}", smooth_core::search::encode(name));
    let link = link.clone();
    thread("towns", move || link.send(Msg::Towns(os::web::get(&url).map(|j| feeds::towns(&j)).unwrap_or_default())));
}
/// Calendars from last year to next year; a calendar that cannot be fetched keeps its last copy.
pub fn calendars(link: &Link, urls: Vec<String>) {
    let link = link.clone();
    thread("calendars", move || {
        let today = Date::of(os::util::local_now());
        let dir = data_dir().join("calendars");
        let _ = std::fs::create_dir_all(&dir);
        let mut all = vec![];
        for u in &urls {
            let copy = dir.join(format!("{:016x}.ics", hash(u)));
            let text = match os::web::get(u) {
                Ok(t) if t.contains("BEGIN:VCALENDAR") => {
                    let _ = smooth_core::store::write_atomic(&copy, t.as_bytes());
                    t
                }
                _ => std::fs::read_to_string(&copy).unwrap_or_default(),
            };
            all.extend(ics::events(&text, today.add(-60), today.add(370), &to_local));
        }
        all.sort_by_key(|e| e.start);
        link.send(Msg::Events(all));
    });
}
fn hash(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}
pub fn github(link: &Link, user: &str) {
    if user.is_empty() || !user.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return;
    }
    let url = format!("https://github.com/users/{user}/contributions");
    let link = link.clone();
    thread("github", move || {
        if let Ok(t) = os::web::get(&url) {
            link.send(Msg::Github(feeds::contributions(&t)));
        }
    });
}

/// Where the status line command leaves what Claude Code told it.
pub fn claude_file() -> PathBuf {
    data_dir().join("claude.json")
}
fn age(p: &std::path::Path) -> Option<i64> {
    Some(p.metadata().ok()?.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs() as i64)
}
/// What the search for limits came upon.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Found {
    /// Accounts T3 Code knows; `None` when it is not on this PC.
    pub t3: Option<usize>,
    /// Accounts in each source of one's own.
    pub own: Vec<usize>,
}

/// Where T3 Code keeps the state of its providers, one file for each.
fn t3_files() -> Option<Vec<PathBuf>> {
    let dir = std::fs::read_dir(os::agents::root()?.join("caches")).ok()?;
    let mut v: Vec<_> = dir.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
    v.sort();
    Some(v)
}
pub fn agents(link: &Link) {
    let link = link.clone();
    thread("agents", move || {
        let rows = os::agents::root().and_then(|r| os::agents::read(&r));
        link.send(Msg::Agents(rows.map(|r| smooth_core::agents::agents(&r))));
    });
}
/// Reads the limits the tools left on this computer, and whatever else the settings name.
/// Windows signals writes on the local usage sources. No polling while idle.
pub fn watch_limits(link: Link) {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::WAIT_OBJECT_0;
    use windows::Win32::Storage::FileSystem::*;
    use windows::Win32::System::Threading::{WaitForMultipleObjects, INFINITE};
    thread("usage changes", move || unsafe {
        let home = std::env::var_os("USERPROFILE").map(PathBuf::from);
        let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
        let desktop = roaming.map(|p| p.join("Claude"));
        let paths = [
            (home.map(|p| p.join(r".codex\sessions")), true),
            (desktop.clone(), false),
            (os::agents::root().map(|p| p.join("caches")), false),
            (Some(data_dir()), false),
        ];
        let mut handles = Vec::new();
        let mut sources = Vec::new();
        for (index, (dir, tree)) in paths.into_iter().enumerate() {
            let Some(path) = dir else { continue };
            let flags = FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE;
            if let Ok(h) = FindFirstChangeNotificationW(&HSTRING::from(path.as_os_str()), tree, flags) {
                if !h.is_invalid() {
                    handles.push(h);
                    sources.push(index);
                }
            }
        }
        let stamp = |p: &std::path::Path| p.metadata().ok().and_then(|m| Some((m.len(), m.modified().ok()?)));
        let desktop = desktop.map(|p| p.join("plan-usage-history.json"));
        let mut last = [desktop.as_deref().and_then(stamp), stamp(&claude_file())];
        while !handles.is_empty() {
            let i = WaitForMultipleObjects(&handles, false, INFINITE).0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
            let Some(&h) = handles.get(i) else { break };
            if FindNextChangeNotification(h).is_err() { break; }
            let n = sources[i];
            // These folders also contain unrelated files, including our own state.
            if n == 1 || n == 3 {
                let new = if n == 1 { desktop.as_deref().and_then(stamp) } else { stamp(&claude_file()) };
                if std::mem::replace(&mut last[n / 2], new) == new { continue; }
            }
            link.send(Msg::LimitFiles);
            std::thread::sleep(Duration::from_millis(350));
        }
        for h in handles { let _ = FindCloseChangeNotification(h); }
    });
}

/// Reuse one worker across writes and collapse queued requests to the newest configuration.
pub fn limits_worker(link: &Link) -> Sender<smooth_core::config::Ai> {
    let link = link.clone();
    let (tx, rx) = channel::<smooth_core::config::Ai>();
    let mut recent = Vec::new();
    thread("limits", move || while let Ok(mut cfg) = rx.recv() {
        while let Ok(newer) = rx.try_recv() { cfg = newer; }
        let f = claude_file();
        let mut all: Vec<Plan> = std::fs::read_to_string(&f).ok().and_then(|t| usage::claude(&t, age(&f)?)).into_iter().collect();
        if let Some(root) = std::env::var_os("APPDATA").filter(|_| cfg.accounts.get("claude") != Some(&smooth_core::config::Seat::Hidden)) {
            let file = PathBuf::from(root).join("Claude").join("plan-usage-history.json");
            if file.metadata().is_ok_and(|m| m.len() < 4_194_304) {
                if let Ok(json) = std::fs::read_to_string(file) {
                    all.extend(usage::desktop_claude(&json, os::util::now()));
                }
            }
        }
        if cfg.codex {
            all.extend(recent_codex(&mut recent));
        }
        let files = t3_files();
        let mut t3: Vec<Plan> = files.iter().flatten().filter_map(|f| usage::t3(&std::fs::read_to_string(f).ok()?)).collect();
        // It reads all accounts together, so one that stayed behind was removed there.
        let newest = t3.iter().map(|p| p.seen).max().unwrap_or(0);
        t3.retain(|p| p.seen > newest - 86400);
        let mut found = Found { t3: files.map(|_| t3.len()), own: vec![] };
        if cfg.t3 {
            all.extend(t3);
        }
        for s in &cfg.sources {
            let own = match s.starts_with("https://") {
                true => usage::own(&fetched(s), s, os::util::now()),
                false => std::fs::read_to_string(s).map(|t| usage::own(&t, s, age(s.as_ref()).unwrap_or(0))).unwrap_or_default(),
            };
            found.own.push(own.len());
            all.extend(own);
        }
        all = usage::merge(all);
        // Claude and Codex first, accounts of one service together.
        let maker: Vec<String> = all.iter().map(|p| p.maker.clone()).collect();
        all.sort_by_key(|p| match p.id.as_str() {
            "claude" => 0,
            "codex" => 1,
            _ => 2 + maker.iter().position(|m| *m == p.maker).unwrap_or(0),
        });
        link.send(Msg::Limits(all, found));
    });
    tx
}
/// A page, asked for at most every five minutes.
fn fetched(url: &str) -> String {
    static KEPT: Mutex<Vec<(String, Instant, String)>> = Mutex::new(vec![]);
    let mut kept = KEPT.lock().unwrap();
    if let Some(k) = kept.iter().find(|k| k.0 == url && k.1.elapsed().as_secs() < 290) {
        return k.2.clone();
    }
    let text = os::web::get(url).unwrap_or_default();
    kept.retain(|k| k.0 != url);
    kept.push((url.into(), Instant::now(), text.clone()));
    text
}
#[test]
#[ignore = "reads local Codex quota metadata and installed AI icon paths"]
fn local_ai_sources() {
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_MULTITHREADED};
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap(); }
    let cfg = smooth_core::config::Config::load(&crate::app::file("config.toml"));
    assert!(cfg.bar.all_screens && cfg.general.limit_ram);
    let p = codex().expect("Codex usage");
    println!("Codex usage {:?} percent, follow = {}, only pinned = {}", p.main(cfg.ai.number, os::util::now()).unwrap().used, cfg.ai.follow_active, cfg.ai.only_pinned);
    if cfg.ai.only_pinned {
        let plans = [p, Plan { id: "claude".into(), maker: "Claude".into(), ..Default::default() }, Plan { id: "gemini".into(), maker: "Gemini".into(), ..Default::default() }];
        use smooth_core::config::Seat;
        assert_eq!(usage::seats(&cfg.ai, &plans), vec![Seat::Bar, Seat::Hidden, Seat::Panel]);
    }
    for (key, path) in cfg.bar.icons.iter().filter(|(k, _)| k.starts_with("ai:")) {
        assert!(crate::icons::load(path).is_some(), "Could not load {key}");
        println!("{key} OK");
    }
    unsafe { CoUninitialize(); }
}
pub(crate) fn codex() -> Option<Plan> {
    recent_codex(&mut Vec::new())
}

// Keep only the parsed usage and file identity for the last five candidates.
// A notification from another session should not re-read half a megabyte
// of unchanged history. Never retain chat contents or cache an I/O failure.
struct UsageSnapshot {
    path: PathBuf,
    modified: std::time::SystemTime,
    length: u64,
    seen: i64,
    plan: Option<Plan>,
}

fn recent_codex(recent: &mut Vec<UsageSnapshot>) -> Option<Plan> {
    let root = PathBuf::from(std::env::var_os("USERPROFILE")?).join(r".codex\sessions");
    // Year, month, day: the newest folders are the last ones by name.
    let newest = |p: &PathBuf| {
        let mut v: Vec<PathBuf> = std::fs::read_dir(p).into_iter().flatten().flatten().map(|e| e.path()).collect();
        v.sort();
        v.reverse();
        v
    };
    let days = newest(&root).into_iter().take(2).flat_map(|y| newest(&y).into_iter().take(2)).flat_map(|m| newest(&m).into_iter().take(4));
    // Windows supplies timestamps with directory entries. Reopening every
    // path for its timestamp faults in thousands of pages during a busy chat.
    let mut files: Vec<_> = days.take(6).flat_map(|day| std::fs::read_dir(day).into_iter().flatten().flatten())
        .filter_map(|entry| {
            let info = entry.metadata().ok()?;
            if !info.is_file() { return None; }
            let modified = info.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
            Some((modified.as_secs() as i64, entry.path()))
        })
        .collect();
    if files.len() > 5 {
        files.select_nth_unstable_by(5, |a, b| b.cmp(a));
        files.truncate(5);
    }
    files.sort_unstable_by(|a, b| b.cmp(a));
    recent.retain(|s| files.iter().any(|(_, path)| path == &s.path));
    let mut tail = Vec::new();
    files.iter().find_map(|(at, path)| cached_usage(recent, path, *at, &mut tail))
}

fn cached_usage(recent: &mut Vec<UsageSnapshot>, path: &std::path::Path, seen: i64, tail: &mut Vec<u8>) -> Option<Plan> {
    let mut file = std::fs::File::open(path).ok()?;
    let info = file.metadata().ok()?;
    let length = info.len();
    let Ok(modified) = info.modified() else { return codex_tail(&mut file, length, seen, tail) };
    if let Some(i) = recent.iter().position(|s| s.path == path) {
        let old = &recent[i];
        if old.modified == modified && old.length == length && old.seen == seen {
            return old.plan.clone();
        }
        recent.swap_remove(i);
    }
    let plan = read_usage(&mut file, length, seen, tail).ok()?;
    recent.push(UsageSnapshot { path: path.into(), modified, length, seen, plan: plan.clone() });
    plan
}

/// Extend a single snapshot backwards. Keep the previous suffix intact so
/// even a record crossing a read boundary is parsed without a second read.
fn codex_tail(file: &mut (impl std::io::Read + std::io::Seek), len: u64, at: i64, tail: &mut Vec<u8>) -> Option<Plan> {
    read_usage(file, len, at, tail).ok().flatten()
}

fn read_usage(file: &mut (impl std::io::Read + std::io::Seek), len: u64, at: i64, tail: &mut Vec<u8>) -> std::io::Result<Option<Plan>> {
    tail.clear();
    for cap in [32 << 10, 128 << 10, 512 << 10] {
        let n = len.min(cap) as usize;
        let extra = n - tail.len();
        file.seek(std::io::SeekFrom::Start(len - n as u64))?;
        tail.resize(n, 0);
        tail.copy_within(..n - extra, extra);
        file.read_exact(&mut tail[..extra])?;
        if let Some(plan) = usage::codex(&String::from_utf8_lossy(tail), at) {
            return Ok(Some(plan));
        }
        if len <= cap { break; }
    }
    Ok(None)
}

#[test]
fn usage_cache_invalidates_on_append_and_replacement() {
    let path = std::env::temp_dir().join(format!("smooth-test-usage-{}-{}.jsonl", std::process::id(), os::util::now()));
    let mut recent = vec![];
    let mut buf = vec![];
    let record = r#"{"rate_limits":{"primary":{"used_percent":46,"resets_at":99}}}"#;
    std::fs::write(&path, "{}").unwrap();
    assert!(cached_usage(&mut recent, &path, 1, &mut buf).is_none());
    buf.clear();
    assert!(cached_usage(&mut recent, &path, 1, &mut buf).is_none());
    assert!(buf.is_empty());
    std::fs::write(&path, format!("{{}}\n{record}")).unwrap();
    let p = cached_usage(&mut recent, &path, 1, &mut buf).unwrap();
    assert_eq!(p.windows[0].used, 46.);
    buf.clear();
    assert_eq!(cached_usage(&mut recent, &path, 1, &mut buf), Some(p));
    assert!(buf.is_empty());
    std::fs::write(&path, "[]").unwrap();
    assert!(cached_usage(&mut recent, &path, 2, &mut buf).is_none());
    assert_eq!(recent.len(), 1);
    std::fs::remove_file(path).unwrap();
}

#[test]
fn usage_tail_preserves_split_records_and_discards_previous_files() {
    let record = r#"{"rate_limits":{"primary":{"used_percent":46,"resets_at":99}}}"#;
    let mut tail = Vec::new();
    for boundary in [32 << 10, 128 << 10] {
        let data = format!("{record}\n{}", "x".repeat(boundary - 16));
        let mut file = std::io::Cursor::new(data.as_bytes());
        let plan = codex_tail(&mut file, data.len() as u64, 8, &mut tail).unwrap();
        assert_eq!(plan.windows[0].used, 46.0);
        assert!(codex_tail(&mut std::io::Cursor::new(b"{}"), 2, 9, &mut tail).is_none());
    }
}

/// `screens`: the ones that need a blurred picture, as id, x, y, width, height.
pub fn wallpaper(link: &Link, main: (i32, i32), screens: Vec<(isize, i32, i32, i32, i32)>) {
    let link = link.clone();
    thread("wallpaper", move || {
        let small = os::wallpaper::pixels(&os::wallpaper::current(main.0, main.1), 320, 180);
        let accent = smooth_core::color::accent_bgra(&small.bgra);
        let blurred = screens
            .into_iter()
            .map(|(id, x, y, w, h)| {
                let mut p = os::wallpaper::pixels(&os::wallpaper::current(x + w / 2, y + h / 2), (w / 8).max(1) as u32, (h / 8).max(1) as u32);
                p.blur(9);
                (id, p)
            })
            .collect();
        link.send(Msg::Wallpaper(small, accent, blurred));
    });
}

/// Let the user choose a picture for an app.
pub fn choose_icon(link: &Link, id: String) {
    let link = link.clone();
    thread("icon", move || {
        if let Some(p) = crate::pick::file() {
            link.send(Msg::ChosenIcon(id, p));
        }
    });
}
