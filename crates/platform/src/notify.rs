//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::toast::{face, lines, link, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::path::Path;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::sync::Arc;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender, TryRecvError};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Threading::{CreateEventW, SetEvent, WaitForMultipleObjects};
use std::time::Duration;
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    let dir = std::env::var_os("LOCALAPPDATA")?;
    let db = Db::open(&Path::new(&dir).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))?;
    let mut out = vec![];
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
    })
}

/// Unpackaged programs do not receive NotificationChanged reliably. Use Windows'
/// directory signal as a hint, keeping a periodic resync and the explicit refresh path.
struct Changes(windows::Win32::Foundation::HANDLE);

impl Changes {
    fn open() -> Option<Self> {
        use windows::Win32::Storage::FileSystem::*;
        let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications");
        let flags = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let handle = unsafe { FindFirstChangeNotificationW(&HSTRING::from(path.as_os_str()), false, flags) }.ok()?;
        (!handle.is_invalid()).then_some(Self(handle))
    }
    fn rearm(&self) -> bool {
        unsafe { windows::Win32::Storage::FileSystem::FindNextChangeNotification(self.0).is_ok() }
    }
}

impl Drop for Changes {
    fn drop(&mut self) {
        unsafe { let _ = windows::Win32::Storage::FileSystem::FindCloseChangeNotification(self.0); }
    }
}

/// Wake the listener on a command or Windows notification database write.
/// The event is auto-reset. Always drain pending commands before waiting.
pub struct Commands {
    tx: Sender<Cmd>,
    wake: Option<Arc<OwnedHandle>>,
}

impl Commands {
    pub fn send(&self, cmd: Cmd) -> std::result::Result<(), std::sync::mpsc::SendError<Cmd>> {
        self.tx.send(cmd)?;
        if let Some(event) = &self.wake {
            unsafe { let _ = SetEvent(HANDLE(event.as_raw_handle())); }
        }
        Ok(())
    }
}

fn next_command(rx: &Receiver<Cmd>, wake: Option<&OwnedHandle>, changes: &mut Option<Changes>, retry: bool)
    -> std::result::Result<Cmd, RecvTimeoutError>
{
    let (Some(event), Some(files)) = (wake, changes.as_ref()) else {
        return rx.recv_timeout(Duration::from_millis(1500));
    };
    loop {
        match rx.try_recv() {
            Ok(cmd) => return Ok(cmd),
            Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
            Err(TryRecvError::Empty) => {}
        }
        // Explicit commands interrupt this wait. Keep the original short
        // retry for an incomplete read and resync periodically as a fallback.
        let handles = [HANDLE(event.as_raw_handle()), files.0];
        let wait = unsafe { WaitForMultipleObjects(&handles, false, if retry { 1500 } else { 45_000 }) };
        if wait == WAIT_OBJECT_0 { continue; }
        if wait == WAIT_TIMEOUT { return Err(RecvTimeoutError::Timeout); }
        if wait.0 != WAIT_OBJECT_0.0 + 1 || !files.rearm() {
            *changes = None;
        }
        // Merge writes in the same burst before touching the WinRT list.
        return rx.recv_timeout(Duration::from_millis(500));
    }
}

pub fn start(post: Post<Event>) -> Commands {
    let (tx, rx) = channel();
    let wake = unsafe { CreateEventW(None, false, false, None).ok().map(|e| Arc::new(OwnedHandle::from_raw_handle(e.0))) };
    let commands = Commands { tx, wake: wake.clone() };
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let (mut looked, mut late): (Vec<u32>, u32) = (vec![], 0);
        let mut seen: Option<HashSet<u32>> = None;
        let mut changes = Changes::open();
        let mut first = true;
        loop {
            let retry = std::mem::take(&mut first) || late != 0;
            match next_command(&rx, wake.as_deref(), &mut changes, retry) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                }
                Ok(Cmd::Look) => {}
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if !allowed(l.GetAccessStatus()) {
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else { continue };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            if seen.is_some() && ids.len() == looked.len() && ids.iter().all(|i| looked.contains(i)) {
                continue;
            }
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            looked = if late == 0 { ids } else { vec![] };
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = seen.as_ref().map_or(vec![], |s| ids.difference(s).copied().collect());
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    commands
}
