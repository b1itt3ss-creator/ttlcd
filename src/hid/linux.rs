use super::DeviceInfo;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;

pub struct HidDevice {
    f: File,
}

impl HidDevice {
    pub fn open(path: &str) -> io::Result<Self> {
        let f = OpenOptions::new().read(true).write(true).open(path)?;
        Ok(Self { f })
    }

    /// `report` = report ID (0) + payload. The kernel (usbhid) drops a leading 0 report ID.
    pub fn write(&mut self, report: &[u8]) -> io::Result<()> {
        let n = self.f.write(report)?;
        if n != report.len() {
            return Err(io::Error::new(io::ErrorKind::WriteZero, "short hidraw write"));
        }
        Ok(())
    }

    /// Reads one input report (without report ID). Returns 0 on timeout.
    pub fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: u32) -> io::Result<usize> {
        let mut p = libc::pollfd { fd: self.f.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        let r = unsafe { libc::poll(&mut p, 1, timeout_ms as i32) };
        if r < 0 {
            let e = io::Error::last_os_error();
            if e.kind() == io::ErrorKind::Interrupted {
                return Ok(0);
            }
            return Err(e);
        }
        if r == 0 {
            return Ok(0);
        }
        if p.revents & (libc::POLLERR | libc::POLLHUP | libc::POLLNVAL) != 0 {
            return Err(io::Error::new(io::ErrorKind::BrokenPipe, "device disconnected"));
        }
        self.f.read(buf)
    }
}

fn uevent(dir: &std::path::Path) -> Option<(u16, u16, String, String)> {
    let s = fs::read_to_string(dir.join("device/uevent")).ok()?;
    let mut ids = None;
    let (mut name, mut uniq) = (String::new(), String::new());
    for l in s.lines() {
        if let Some(v) = l.strip_prefix("HID_ID=") {
            // bus:vendor:product (hex, 4+8+8)
            let p: Vec<&str> = v.split(':').collect();
            if p.len() == 3 {
                ids = Some((u32::from_str_radix(p[1], 16).ok()? as u16, u32::from_str_radix(p[2], 16).ok()? as u16));
            }
        } else if let Some(v) = l.strip_prefix("HID_NAME=") {
            name = v.to_string();
        } else if let Some(v) = l.strip_prefix("HID_UNIQ=") {
            uniq = v.to_string();
        }
    }
    let (v, p) = ids?;
    Some((v, p, name, uniq))
}

/// Usage page of the first top-level collection (from the binary report descriptor).
fn usage_page(dir: &std::path::Path) -> u16 {
    let Ok(d) = fs::read(dir.join("device/report_descriptor")) else { return 0 };
    let mut i = 0;
    while i < d.len() {
        let b = d[i];
        let size = match b & 3 { 3 => 4, n => n as usize };
        if b & 0xfc == 0x04 {
            let mut v = 0u32;
            for k in 0..size.min(d.len() - i - 1) {
                v |= (d[i + 1 + k] as u32) << (8 * k);
            }
            return v as u16;
        }
        i += 1 + size;
    }
    0
}

pub fn enumerate(vendor: u16) -> Vec<DeviceInfo> {
    let mut out = vec![];
    let Ok(rd) = fs::read_dir("/sys/class/hidraw") else { return out };
    for e in rd.flatten() {
        let dir = e.path();
        if let Some((v, p, name, uniq)) = uevent(&dir) {
            if v == vendor {
                out.push(DeviceInfo {
                    path: format!("/dev/{}", e.file_name().to_string_lossy()),
                    vendor_id: v,
                    product_id: p,
                    serial: uniq,
                    product: name,
                    usage_page: usage_page(&dir),
                });
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}
