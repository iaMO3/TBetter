//! Battery status from the stock AK820 Pro 2.4 GHz receiver, off the UI thread.
//! Only the vendor status collection is opened. Never read a keyboard input collection.
use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::IO::*;
use windows::Win32::UI::Input::*;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Status {
    #[default]
    Absent,
    Unavailable,
    Level(u8),
}

fn path() -> Option<String> {
    unsafe {
        let size = size_of::<RAWINPUTDEVICELIST>() as u32;
        let mut count = 0;
        if GetRawInputDeviceList(None, &mut count, size) != 0 || count == 0 {
            return None;
        }
        let mut devices = vec![RAWINPUTDEVICELIST::default(); count as usize];
        let n = GetRawInputDeviceList(Some(devices.as_mut_ptr()), &mut count, size);
        if n == u32::MAX {
            return None;
        }
        for d in devices.into_iter().take(n as usize).filter(|d| d.dwType == RIM_TYPEHID) {
            let mut len = size_of::<RID_DEVICE_INFO>() as u32;
            let mut info = RID_DEVICE_INFO { cbSize: len, ..Default::default() };
            if GetRawInputDeviceInfoW(Some(d.hDevice), RIDI_DEVICEINFO, Some(&mut info as *mut _ as _), &mut len) == u32::MAX || info.dwType != RIM_TYPEHID {
                continue;
            }
            let hid = info.Anonymous.hid;
            if (hid.dwVendorId, hid.dwProductId, hid.usUsagePage, hid.usUsage) != (0x0c45, 0xfdfd, 0xff60, 0x61) {
                continue;
            }
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let got = GetRawInputDeviceInfoW(Some(d.hDevice), RIDI_DEVICENAME, Some(buf.as_mut_ptr() as _), &mut len);
            if got == u32::MAX {
                continue;
            }
            let path = crate::util::text(&buf);
            // MI_04 uses 65-byte reports and is not the battery interface.
            if path.to_ascii_lowercase().contains("vid_0c45&pid_fdfd&mi_03") {
                return Some(path);
            }
        }
        None
    }
}

fn decode(reply: &[u8; 33]) -> Option<u8> {
    let sum = reply[1..32].iter().fold(0u8, |a, v| a.wrapping_add(*v));
    (reply[..4] == [0, 0x20, 1, 0] && sum == reply[32] && (1..=100).contains(&reply[4])).then_some(reply[4])
}

fn level(path: &str) -> Option<u8> {
    let file = std::fs::OpenOptions::new().read(true).write(true).custom_flags(FILE_FLAG_OVERLAPPED.0).open(path).ok()?;
    let h = HANDLE(file.as_raw_handle());
    // One outstanding request, with the file handle itself as the wait object.
    let transfer = |buf: &mut [u8; 33], send: bool| unsafe {
        let mut op = OVERLAPPED::default();
        let result = if send { WriteFile(h, Some(buf), None, Some(&mut op)) } else { ReadFile(h, Some(buf), None, Some(&mut op)) };
        if let Err(e) = result {
            if e.code() != ERROR_IO_PENDING.to_hresult() {
                return None;
            }
        }
        let mut size = 0;
        if GetOverlappedResultEx(h, &op, &mut size, 250, false).is_err() {
            let _ = CancelIoEx(h, Some(&op));
            let _ = GetOverlappedResult(h, &op, &mut size, true);
            return None;
        }
        (size == 33).then_some(())
    };
    // Stock receiver protocol, order 0x20 requests the current charge.
    // https://github.com/deddroid/ak820-rs/blob/main/docs/PROTOCOL.md
    let mut report = [0u8; 33];
    report[1] = 0x20;
    report[2] = 1;
    report[32] = 0x21;
    transfer(&mut report, true)?;
    report.fill(0);
    transfer(&mut report, false)?;
    decode(&report)
}

/// Milliseconds of awake time since boot, excluding sleep and hibernation.
pub fn awake_ms() -> u64 {
    unsafe extern "system" { fn QueryUnbiasedInterruptTime(time: *mut u64) -> i32; }
    let mut ticks = 0;
    unsafe { QueryUnbiasedInterruptTime(&mut ticks); }
    ticks / 10_000
}

pub fn status() -> Status {
    let Some(device) = path() else { return Status::Absent };
    level(&device).map_or(Status::Unavailable, Status::Level)
}

#[test]
fn accepts_only_valid_battery_replies() {
    let mut r = [0u8; 33];
    r[1..4].copy_from_slice(&[0x20, 1, 0]);
    r[32] = 0x21;
    assert_eq!(decode(&r), None);
    r[4] = 72;
    assert_eq!(decode(&r), None);
    r[32] += 72;
    assert_eq!(decode(&r), Some(72));
    r[4] = 114;
    r[32] = 0x21 + 114;
    assert_eq!(decode(&r), None);
}

#[test]
#[ignore = "requires AK820 Pro receiver"]
fn connected_receiver_status() {
    let device = status();
    println!("AK820 Pro: {device:?}");
    assert_ne!(device, Status::Absent);
}
