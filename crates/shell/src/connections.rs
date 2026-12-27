//! On-demand integrations. Workers hand results back only to the panel that requested them.
use crate::{
    app::file,
    desk::{button, field, pager, text, Action, Tool},
    jobs::{Link, Msg},
    state::{Act, Field, State},
    ui::{Kind, Ui},
};
use mailparse::MailHeaderMap;
use smooth_core::{edit::TextBox, store, Rect};
use smooth_platform::util;
use std::{
    fs,
    io::Write,
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    time::Instant,
};
use windows::{
    core::{PCWSTR, PWSTR},
    Win32::{
        Security::Credentials::*,
        System::Registry::HKEY_CURRENT_USER,
        UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath, KF_FLAG_DEFAULT},
    },
};
#[derive(Clone)]
pub enum Request {
    Downloads,
    TimedText(String, String, u64),
    Phones,
    Device(String),
    Inbox,
    Message(u32),
    Leave(isize),
    Ring,
    Share,
    SendText,
    Dismiss(usize),
    Reply(usize),
    Read(usize),
}
use Request::*;
type Result<T> = std::result::Result<T, &'static str>;
#[derive(Default, Clone)]
struct Notice {
    reply: String,
    key: String,
    read: String,
    path: String,
}
#[derive(Default)]
pub struct Response {
    pub id: u64,
    pub status: String,
    pub lines: Vec<String>,
    device: String,
    devices: Vec<String>,
    notices: Vec<Notice>,
    sample: Option<(Instant, Vec<(String, u64)>)>,
    pub frac: f32,
    pub total: String,
    pub timed_text: Option<String>,
    uids: Vec<u32>,
}
fn fetch(ui: &mut Ui, r: Rect, label: &str, req: Request) {
    if !ui.st.desk.busy {
        button(ui, r, label, Action::Fetch(req));
    }
}
pub fn draw(ui: &mut Ui, mut a: Rect, t: Tool) {
    let d = &ui.st.desk;
    let r = &d.response;
    match t {
        Tool::Transfers => {
            let mut top = a.cut_top(103.);
            let g = top.cut_left(104.);
            ui.p.ring(g.cx(), g.cy(), 37., 5., r.frac, ui.c.accent, ui.c.card);
            ui.center(&r.lines.len().to_string(), g, 18., 600, ui.c.text);
            button(ui, top.cut_right(110.).center(110., 48.), "Refresh", Action::Refresh);
            ui.text(&r.total, top, 17., 600, ui.c.text);
            text(ui, a.cut_top(36.), "Downloads folder and Steam · Ring shows progress where the total is known");
        }
        Tool::Mail => {
            let mut row = a.cut_top(47.);
            field(ui, row.cut_left(row.w * 0.55), 7, "Email address");
            field(ui, row, 8, "IMAP host · auto for Gmail, Yahoo, iCloud");
            let mut row = a.cut_top(47.);
            fetch(ui, row.cut_right(100.), "Inbox", Inbox);
            if !d.busy {
                button(ui, row.cut_right(110.), "Forget", Action::Forget);
            }
            field(ui, row, 9, "App password · leave blank to reuse");
            text(ui, a.cut_top(36.), "Inbox saves credentials in Windows Credential Manager · Select a message to preview plain text");
        }
        Tool::Phone => {
            let mut row = a.cut_top(48.);
            fetch(ui, row.cut_right(100.), "Refresh", Phones);
            if r.device.is_empty() {
                ui.button(row.inset(3., 3.), None, "Get KDE Connect", Kind::Normal, Act::Url("https://kdeconnect.kde.org/download.html".into()));
                text(ui, a.cut_top(40.), "Pair an Android device in KDE Connect, then choose it here.");
                for device in r.devices.iter().take(7) {
                    fetch(ui, a.cut_top(47.), device, Device(device.clone()));
                }
                return;
            }
            fetch(ui, row.cut_right(80.), "Ring", Ring);
            text(ui, row, &r.device);
            let mut row = a.cut_top(48.);
            fetch(ui, row.cut_right(110.), "Send file", Share);
            field(ui, row, 5, "Full path of the file to send");
            let mut row = a.cut_top(48.);
            fetch(ui, row.cut_right(110.), "Send text", SendText);
            field(ui, row, 6, "Paste text to share or write a reply");
            let mut row = a.cut_top(42.);
            for msg in ["On my way", "Thanks!", "I'll call you back"] {
                button(ui, row.cut_left(a.w / 3.), msg, Action::QuickText(msg));
            }
            text(ui, a.cut_top(30.), "Select Reply next to the intended recipient. Requires compatible KDE actions.");
        }
        _ => return,
    }
    let per = ((a.h - 43.) / 48.).floor().max(1.) as usize;
    let off = pager(ui, a.cut_bottom(40.), r.lines.len(), per);
    for (i, line) in r.lines.iter().enumerate().skip(off).take(per) {
        let mut row = a.cut_top(48.);
        if let Some(&id) = r.uids.get(i).filter(|id| **id > 0) {
            fetch(ui, row.cut_right(79.), "Read", Message(id));
        }
        if let Some(n) = r.notices.get(i) {
            if !n.path.is_empty() {
                fetch(ui, row.cut_right(63.), "Clear", Dismiss(i));
            }
            if !n.reply.is_empty() {
                fetch(ui, row.cut_right(87.), "Reply", Reply(i));
            }
            if !n.read.is_empty() {
                fetch(ui, row.cut_right(117.), &n.read, Read(i));
            }
        }
        let row = row.inset(3., 3.);
        ui.p.fill(row, 10., ui.c.card);
        text(ui, row, line);
    }
}
fn host(email: &str, server: &str) -> Result<String> {
    let (local, domain) = email.split_once('@').ok_or("Enter an email address.")?;
    if local.is_empty() || domain.is_empty() || email.len() > 254 || !email.bytes().all(|c| c.is_ascii_alphanumeric() || b"._+-@".contains(&c)) || domain.contains('@') {
        return Err("Check the address.");
    }
    let name = if server.is_empty() {
        match domain.to_ascii_lowercase().as_str() {
            "gmail.com" | "googlemail.com" => "imap.gmail.com",
            "icloud.com" | "me.com" | "mac.com" => "imap.mail.me.com",
            "yahoo.com" | "ymail.com" => "imap.mail.yahoo.com",
            _ => return Err("Enter the IMAP server supplied by your provider."),
        }
    } else {
        server
    };
    if name.len() > 253 || !name.contains('.') || !name.split('.').all(|s| !s.is_empty() && s.len() <= 63 && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')) {
        return Err("Enter a host name only.");
    }
    Ok(name.to_ascii_lowercase())
}
fn target(email: &str, h: &str) -> Vec<u16> {
    format!("SmoothEnhanced/IMAP/{h}/{email}\0").encode_utf16().collect()
}
fn password(email: &str, h: &str) -> Option<String> {
    unsafe {
        let mut ptr = std::ptr::null_mut();
        CredReadW(PCWSTR(target(email, h).as_ptr()), CRED_TYPE_GENERIC, None, &mut ptr).ok()?;
        let cred = &*ptr;
        let value = if cred.CredentialBlobSize > 0 && !cred.CredentialBlob.is_null() {
            String::from_utf8(std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize).to_vec()).ok()
        } else {
            None
        };
        CredFree(ptr.cast());
        value
    }
}
fn remember(email: &str, h: &str, pass: &str) -> bool {
    let mut target = target(email, h);
    let mut user: Vec<_> = email.encode_utf16().chain([0]).collect();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target.as_mut_ptr()),
        UserName: PWSTR(user.as_mut_ptr()),
        CredentialBlobSize: pass.len() as u32,
        CredentialBlob: pass.as_ptr().cast_mut(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        ..Default::default()
    };
    unsafe { CredWriteW(&c, 0).is_ok() }
}
pub fn prefill(st: &mut State) {
    let (e, h): (String, String) = store::load(&file("mail.json"));
    for (i, s) in [(7, e), (8, h)] {
        st.drafts.insert(Field::Desk(i), TextBox::new(&s));
    }
}
pub fn forget(st: &mut State) {
    let (e, h): (String, String) = store::load(&file("mail.json"));
    if !e.is_empty() && password(&e, &h).is_some() && unsafe { CredDeleteW(PCWSTR(target(&e, &h).as_ptr()), CRED_TYPE_GENERIC, None) }.is_err() {
        st.desk.info = "Unable to remove the saved password.".into();
        return;
    }
    let _ = fs::remove_file(file("mail.json"));
    for i in 7..=9 {
        st.drafts.remove(&Field::Desk(i));
    }
    st.desk.response = Response::default();
    st.desk.info = "Saved mailbox removed.".into();
}
fn imap(e: &str, h: &str, p: &str, req: &str) -> Result<Vec<u8>> {
    if p.is_empty() || p.len() > 1024 || p.chars().any(char::is_control) {
        return Err("Enter a valid app password.");
    }
    let pwd = p.replace('\\', "\\\\").replace('"', "\\\"");
    let sys = std::env::var_os("SystemRoot").ok_or("Windows folder unavailable.")?;
    let mut child = Command::new(PathBuf::from(sys).join("System32/curl.exe"))
        .creation_flags(0x08000000)
        .args(["-q", "--silent", "--max-time", "16", "--connect-timeout", "6", "--max-filesize", "1048576", "--proto", "=imaps", "--noproxy", "*", "--config", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "Windows curl with IMAPS is required.")?;
    let input = format!("user = \"{e}:{pwd}\"\nurl = \"imaps://{h}/INBOX\"\nrequest = \"{req}\"\n");
    let _ = child.stdin.take().unwrap().write_all(input.as_bytes());
    let out = child.wait_with_output().map_err(|_| "Cannot read the mailbox.")?;
    if !out.status.success() {
        return Err("IMAP connection failed. Check the server and provider app password.");
    }
    Ok(out.stdout)
}
fn headers(bytes: &[u8]) -> Vec<String> {
    let s = String::from_utf8_lossy(bytes);
    let mut rows = vec![];
    for part in s.split("\r\n\r\n") {
        let mut lines = part
            .lines()
            .skip_while(|l| {
                let x = l.to_ascii_lowercase();
                !x.starts_with("from:") && !x.starts_with("subject:")
            })
            .peekable();
        if lines.peek().is_none() {
            continue;
        }
        let raw = lines.collect::<Vec<_>>().join("\r\n");
        if let Ok((hs, _)) = mailparse::parse_headers(raw.as_bytes()) {
            let get = |k| hs.get_first_value(k).unwrap_or_default();
            rows.push(format!("{}    ·    {}", get("From"), get("Subject")));
        }
    }
    rows.reverse();
    rows
}
fn messages(bytes: &[u8]) -> Vec<(u32, String)> {
    let raw = String::from_utf8_lossy(bytes);
    let mut out = vec![];
    for message in raw.split("\r\n* ") {
        let Some((envelope, _)) = message.split_once("\r\n") else { continue };
        let id = envelope.split_once("UID ").and_then(|(_, t)| t.split_ascii_whitespace().next()?.parse::<u32>().ok()).unwrap_or(0);
        if let Some(text) = headers(message.as_bytes()).into_iter().next() {
            out.push((id, text));
        }
    }
    out.reverse();
    out
}
fn plain(mail: &mailparse::ParsedMail<'_>) -> Option<String> {
    if mail.ctype.mimetype == "text/plain" {
        return mail.get_body().ok();
    }
    mail.subparts.iter().find_map(plain)
}
fn preview(data: &[u8]) -> Result<Vec<String>> {
    let cut = data.windows(2).position(|p| p == b"\r\n").ok_or("No preview returned.")?;
    let len = std::str::from_utf8(&data[..cut]).ok().and_then(|s| s.rsplit_once('{')).and_then(|(_, n)| n.trim_end_matches('}').parse::<usize>().ok()).ok_or("No message body returned.")?;
    let bytes = data.get(cut + 2..).ok_or("No message body returned.")?;
    let message = mailparse::parse_mail(&bytes[..bytes.len().min(len)]).map_err(|_| "Could not decode this message.")?;
    let raw = plain(&message).ok_or("No plain text part. Open this message in your mail app.")?;
    let mut rows = vec![];
    for line in raw.lines().map(str::trim).filter(|x| !x.is_empty()).take(128) {
        let chars: Vec<_> = line.chars().filter(|c| !c.is_control()).take(8000).collect();
        for part in chars.chunks(56) {
            rows.push(part.iter().collect());
            if rows.len() >= 160 {
                return Ok(rows);
            }
        }
    }
    Ok(rows)
}
fn read_mail(r: &mut Response, uid: u32) -> Result<()> {
    if uid == 0 {
        return Err("Refresh Inbox first.");
    }
    let (email, server): (String, String) = store::load(&file("mail.json"));
    let h = host(&email, &server)?;
    let pass = password(&email, &h).ok_or("Reconnect this mailbox first.")?;
    let bytes = imap(&email, &h, &pass, &format!("UID FETCH {uid} (BODY.PEEK[]<0.196608>)"))?;
    r.lines = preview(&bytes)?;
    r.status = "Plain-text preview · Inbox returns to your messages".into();
    Ok(())
}
fn inbox(r: &mut Response, e: String, server: String, new: String) -> Result<()> {
    let h = host(&e, &server)?;
    let p = if new.is_empty() { password(&e, &h).ok_or("Enter an app password from your email provider.")? } else { new };
    let list = imap(&e, &h, &p, "UID SEARCH ALL")?;
    let search = String::from_utf8_lossy(&list);
    let mut ids = search
        .lines()
        .find_map(|l| l.strip_prefix("* SEARCH"))
        .ok_or("Could not parse IMAP search.")?
        .split_ascii_whitespace()
        .rev()
        .filter_map(|s| s.parse::<u32>().ok())
        .take(15)
        .map(|n| n.to_string())
        .collect::<Vec<_>>();
    if !ids.is_empty() {
        ids.reverse();
        let data = imap(&e, &h, &p, &format!("UID FETCH {} (BODY.PEEK[HEADER.FIELDS (FROM SUBJECT)])", ids.join(",")))?;
        (r.uids, r.lines) = messages(&data).into_iter().unzip();
        if r.lines.is_empty() {
            return Err("No readable headers returned by this server.");
        }
    }
    if !remember(&e, &h, &p) {
        return Err("Credential Manager could not save this account.");
    }
    let (old, prev): (String, String) = store::load(&file("mail.json"));
    store::save(&file("mail.json"), &(&e, &h)).map_err(|_| "Cannot save mailbox settings.")?;
    if !old.is_empty() && (old != e || prev != h) {
        unsafe {
            let _ = CredDeleteW(PCWSTR(target(&old, &prev).as_ptr()), CRED_TYPE_GENERIC, None);
        }
    }
    r.status = format!("{} recent messages · click Inbox to refresh", r.lines.len());
    Ok(())
}

fn kde_bin(names: &[&str]) -> Result<PathBuf> {
    for base in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].into_iter().filter_map(std::env::var_os).map(PathBuf::from) {
        for folder in ["KDE Connect/bin", "KDE Connect", "Programs/KDE Connect/bin", "KDE/bin", "Qt/bin"] {
            for name in names {
                let p = base.join(folder).join(name);
                if p.is_file() {
                    return Ok(p);
                }
            }
        }
    }
    for folder in std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()) {
        for name in names {
            let p = folder.join(name);
            if p.is_file() {
                return Ok(p);
            }
        }
    }
    Err("Install KDE Connect with its CLI and pair a device first.")
}
fn call(bin: &std::path::Path, args: &[&str]) -> Result<String> {
    let out = Command::new(bin).args(args).creation_flags(0x08000000).stdin(Stdio::null()).output().map_err(|_| "Could not start KDE Connect.")?;
    if !out.status.success() {
        return Err("KDE Connect could not complete the request. Check pairing and permissions.");
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}
impl Response {
    pub fn successor(&mut self) -> Self {
        Self { sample: self.sample.take(), ..Default::default() }
    }
    pub fn demo_phone(&mut self) {
        self.device = "Studio phone".into();
        self.lines = vec!["Messages   ·   Nina    Are we meeting at six?".into(), "Calendar   ·   Design review starts soon".into()];
        self.notices = vec![Notice { reply: "sample".into(), read: "Mark read".into(), ..Default::default() }];
    }
}
fn valid(s: &str) -> bool {
    !s.is_empty() && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
fn phone(r: &mut Response, req: Request, value: String) -> Result<()> {
    let cli = kde_bin(&["kdeconnect-cli.exe"])?;
    let ids = call(&cli, &["--list-available", "--id-only"])?;
    r.devices = ids.lines().filter(|s| valid(s)).map(str::to_owned).collect();
    if matches!(req, Phones) {
        r.device.clear();
        r.lines.clear();
        r.notices.clear();
    }
    if let Device(device) = &req {
        r.device = device.clone();
    }
    if r.device.is_empty() && r.devices.len() == 1 {
        r.device = r.devices[0].clone();
    }
    let id = &r.device;
    if !r.devices.contains(id) {
        r.device.clear();
        return Err("Select a paired device on this network.");
    }
    let db = kde_bin(&["qdbus.exe", "qdbus6.exe", "qdbus-qt6.exe"]);
    let root = format!("/modules/kdeconnect/devices/{id}/notifications");
    let bus = |path: &str, cmd: &str, args: &[&str]| {
        let mut v = vec!["org.kde.kdeconnect", path, cmd];
        v.extend(args);
        call(db.as_ref().map_err(|_| "Install qdbus for notification actions.")?, &v)
    };
    match req {
        Ring => {
            call(&cli, &["--device", id, "--ring"])?;
            r.status = "Ring requested".into();
        }
        Share => {
            let path = PathBuf::from(value.trim().trim_matches('"'));
            if !path.is_absolute() || !path.is_file() {
                return Err("Choose an existing file by its full path.");
            }
            call(&cli, &["--device", id, "--share", &path.to_string_lossy()])?;
            r.status = "File handed to KDE Connect".into();
        }
        SendText => {
            if value.trim().is_empty() {
                return Err("Enter or paste text to send.");
            }
            call(&cli, &["--device", id, "--share-text", &value])?;
            r.status = "Text sent to KDE Connect".into();
        }
        Dismiss(i) => {
            let n = r.notices.get(i).ok_or("Refresh notifications.")?;
            if n.path.is_empty() || bus(&n.path, "internalId", &[])? != n.key {
                return Err("Refresh notifications.");
            }
            bus(&n.path, "dismiss", &[])?;
            r.notices.remove(i);
            r.lines.remove(i);
            r.status = "Dismissal requested".into();
        }
        Reply(i) | Read(i) => {
            let n = r.notices.get(i).ok_or("Refresh notifications.")?;
            if matches!(req, Reply(_)) {
                if n.reply.is_empty() || value.trim().is_empty() {
                    return Err("Write a reply first.");
                }
                bus(&root, "sendReply", &[&n.reply, value.trim()])?;
            } else {
                if n.read.is_empty() || n.key.is_empty() {
                    return Err("Refresh notifications.");
                }
                bus(&root, "sendAction", &[&n.key, &n.read])?;
            }
            r.status = "Action sent to KDE Connect".into();
        }
        _ => {
            r.notices.clear();
            r.lines.clear();
            if let Ok(ids) = bus(&root, "activeNotifications", &[]) {
                for n in ids.lines().filter(|s| valid(s)).take(16) {
                    let path = format!("{root}/{n}");
                    let get = |k| bus(&path, k, &[]).unwrap_or_default();
                    let line = get("ticker");
                    if line.is_empty() {
                        continue;
                    }
                    r.lines.push(line);
                    r.notices.push(Notice {
                        reply: get("replyId"),
                        key: get("internalId"),
                        path: if get("dismissable") == "true" { path.clone() } else { String::new() },
                        read: get("actions").lines().find(|s| matches!(s.to_ascii_lowercase().as_str(), "mark as read" | "mark read" | "mute call" | "silence call")).unwrap_or_default().into(),
                    });
                }
            }
            if r.lines.is_empty() {
                r.lines = call(&cli, &["--device", id, "--list-notifications"])?.lines().take(64).map(str::to_owned).collect();
            }
            r.status = "Paired via KDE Connect".into();
        }
    }
    Ok(())
}
fn steam(s: &str, k: &str) -> Option<String> {
    s.lines().find_map(|l| {
        let mut v = l.split('"');
        v.next()?;
        if !v.next()?.eq_ignore_ascii_case(k) {
            return None;
        }
        v.next()?;
        Some(v.next()?.to_string())
    })
}
fn timed_text(r: &mut Response, title: &str, artist: &str, duration: u64) -> Result<()> {
    use smooth_core::search::encode;
    if title.trim().is_empty() || artist.trim().is_empty() {
        return Err("This track has no title or artist.");
    }
    let url = format!("https://lrclib.net/api/search?track_name={}&artist_name={}", encode(title), encode(artist));
    let response = smooth_platform::web::get(&url).map_err(|_| "Could not reach LRCLIB.")?;
    let rows: Vec<serde_json::Value> = serde_json::from_str(&response).map_err(|_| "Unexpected lyrics response.")?;
    let best = rows
        .iter()
        .filter_map(|v| {
            let distance = duration.abs_diff(v["duration"].as_f64()? as u64);
            let line = v["syncedLyrics"].as_str()?;
            ((duration == 0 || distance <= 6) && !line.is_empty() && line.len() < 524288).then_some((distance, line))
        })
        .min_by_key(|x| x.0)
        .ok_or("No timed lyrics found. You can add a local LRC file.")?;
    r.timed_text = Some(best.1.into());
    r.status = "Timed text from LRCLIB".into();
    Ok(())
}
pub fn downloads(r: &mut Response) {
    let mut items = vec![];
    let mut known = std::collections::HashMap::new();
    let mut done = 0.;
    let mut total = 0.;
    if let Ok(path) = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None) } {
        for f in fs::read_dir(util::take(path)).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            if [".crdownload", ".part", ".partial", ".!qb", ".!ut", ".aria2"].iter().any(|s| name.to_ascii_lowercase().ends_with(s)) {
                if let Ok(m) = f.metadata() {
                    if m.is_file() {
                        items.push((name, m.len()));
                    }
                }
            }
        }
    }
    if let Some(dir) = util::reg_text(HKEY_CURRENT_USER, r"Software\Valve\Steam", "SteamPath") {
        let base = PathBuf::from(dir).join("steamapps");
        let mut dirs = vec![base.clone()];
        if let Ok(s) = fs::read_to_string(base.join("libraryfolders.vdf")) {
            for path in s.lines().filter_map(|l| steam(l, "path")) {
                let p = PathBuf::from(path.replace("\\\\", "\\")).join("steamapps");
                if !dirs.contains(&p) {
                    dirs.push(p);
                }
            }
        }
        for dir in dirs {
            for f in fs::read_dir(dir).into_iter().flatten().flatten() {
                if f.path().extension().is_none_or(|e| e != "acf") {
                    continue;
                }
                if let Ok(s) = fs::read_to_string(f.path()) {
                    let val = |k| steam(&s, k).and_then(|n| n.parse::<u64>().ok()).unwrap_or_default();
                    let (a, b) = (val("BytesDownloaded"), val("BytesToDownload"));
                    if a < b {
                        done += a as f32;
                        total += b as f32;
                        let name = format!("Steam · {}", steam(&s, "name").unwrap_or_default());
                        known.insert(name.clone(), b);
                        items.push((name, a));
                    }
                }
            }
        }
    }
    items.sort();
    let mut sum = 0.;
    let mut rate = 0.;
    for (name, n) in &items {
        let speed =
            r.sample.as_ref().and_then(|(at, prev)| prev.iter().find(|(s, _)| s == name).map(|(_, old)| n.saturating_sub(*old) as f64 / at.elapsed().as_secs_f64().max(0.1))).unwrap_or_default()
                / 1048576.;
        rate += speed;
        sum += *n as f64 / 1048576.;
        let mut progress = String::new();
        if let Some(&b) = known.get(name) {
            progress = format!(" · {:.0}%", 100. * *n as f64 / b as f64);
            if speed > 0. {
                progress.push_str(&format!(" · {} left", smooth_core::date::countdown(((b - *n) as f64 / 1048576. / speed).ceil() as i64)));
            }
        }
        r.lines.push(format!("{speed:.1} MiB/s   ·   {:.1} MiB{progress}   ·   {name}", *n as f64 / 1048576.));
    }
    r.sample = Some((Instant::now(), items));
    r.frac = if total > 0. { done / total } else { 0. };
    r.total = if r.lines.is_empty() { "No partial downloads detected".into() } else { format!("{rate:.1} MiB/s   ·   {sum:.1} MiB on disk") };
    r.status = "Estimates from partial files. Paused files can appear here.".into();
}
fn disconnect(w: isize) -> windows::core::Result<()> {
    use windows::{
        core::BSTR,
        Win32::{
            System::{Com::*, Variant::VARIANT},
            UI::{Accessibility::*, WindowsAndMessaging::GetWindowThreadProcessId},
        },
    };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(util::hwnd(w), Some(&mut pid));
        if !util::process_path(pid).is_some_and(|p| util::file_stem(&p).eq_ignore_ascii_case("discord")) {
            return Err(windows::core::Error::empty());
        }
        let api: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER)?;
        let root = api.ElementFromHandle(util::hwnd(w))?;
        for name in ["Disconnect", "Leave Call", "Leave call"] {
            let c = api.CreatePropertyCondition(UIA_NamePropertyId, &VARIANT::from(BSTR::from(name)))?;
            if let Ok(b) = root.FindFirst(TreeScope_Descendants, &c) {
                if b.CurrentControlType()? == UIA_ButtonControlTypeId && b.CurrentIsEnabled()?.as_bool() && !b.CurrentIsOffscreen()?.as_bool() {
                    let invoke: IUIAutomationInvokePattern = b.GetCurrentPatternAs(UIA_InvokePatternId)?;
                    return invoke.Invoke();
                }
            }
        }
        Err(windows::core::Error::empty())
    }
}
pub fn dispatch(st: &mut State, link: Link, req: Request) {
    if st.desk.busy {
        return;
    }
    let get = |n| st.draft(Field::Desk(n)).to_owned();
    let (email, server) = (get(7), get(8));
    let input = match req {
        Inbox => get(9),
        Reply(_) | SendText => get(6),
        Share => get(5),
        _ => String::new(),
    };
    st.drafts.remove(&Field::Desk(9));
    let d = &mut st.desk;
    d.busy = true;
    let mut r =
        if matches!(req, Reply(_) | Read(_) | Ring | Share | SendText | Dismiss(_)) { std::mem::take(&mut d.response) } else { Response { sample: d.response.sample.take(), ..Default::default() } };
    r.id = d.generation;
    util::thread("Desktop tools", move || {
        let result = match req {
            Downloads => {
                downloads(&mut r);
                Ok(())
            }
            TimedText(t, a, d) => timed_text(&mut r, &t, &a, d),
            Message(id) => read_mail(&mut r, id),
            Inbox => inbox(&mut r, email.trim().into(), server.trim().into(), input),
            Leave(w) => disconnect(w).map(|_| r.status = "Disconnect requested".into()).map_err(|_| "Open Discord and make sure its Disconnect button is visible."),
            _ => phone(&mut r, req, input),
        };
        if let Err(e) = result {
            r.status = e.into();
        }
        link.send(Msg::Desk(r));
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_injected_addresses() {
        assert_eq!(host("a@gmail.com", "").unwrap(), "imap.gmail.com");
        for bad in ["a@b.com\n", "a:p@h", "user@x@y"] {
            assert!(host(bad, "x.com").is_err())
        }
        assert!(host("a@gmail.com", "a.com/b").is_err());
    }
    #[test]
    fn message_boundaries() {
        let data = b"* 1 FETCH (UID 21 BODY[HEADER] {20}\r\nSubject: Start\r\n\r\n)\r\n* 2 FETCH (UID 84 BODY[HEADER] {20}\r\nSubject: End\r\n\r\n)\r\n";
        assert_eq!(messages(data).iter().map(|x| x.0).collect::<Vec<_>>(), vec![84, 21]);
        assert_eq!(preview(b"* 3 FETCH (UID 22 BODY[] {9}\r\n\r\nWelcome\r\n)").unwrap(), vec!["Welcome"]);
    }
    #[test]
    fn decodes_mail() {
        assert_eq!(headers(b"* 1 FETCH (\r\nFrom: Ada\r\nSubject: =?UTF-8?Q?Hello_World?=\r\n\r\n)\r\n"), vec!["Ada    ·    Hello World"]);
    }
    #[test]
    fn steam_counters() {
        assert_eq!(steam("\t\"BytesDownloaded\"\t\t\"890\"", "bytesDownloaded").unwrap(), "890");
    }
}
