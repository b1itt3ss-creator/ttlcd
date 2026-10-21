use super::DeviceInfo;
use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::*;
use windows_sys::Win32::Devices::HumanInterfaceDevice::*;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::IO::*;

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn from_wide(b: &[u16]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

unsafe fn open_handle(path: &str, access: u32, overlapped: bool) -> io::Result<HANDLE> {
    let w = wide(path);
    let h = CreateFileW(
        w.as_ptr(),
        access,
        FILE_SHARE_READ | FILE_SHARE_WRITE,
        null(),
        OPEN_EXISTING,
        if overlapped { FILE_FLAG_OVERLAPPED } else { 0 },
        null_mut(),
    );
    if h == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error());
    }
    Ok(h)
}

struct Caps {
    usage_page: u16,
    in_len: usize,
    out_len: usize,
}

unsafe fn caps(h: HANDLE) -> Option<Caps> {
    let mut pp: PHIDP_PREPARSED_DATA = 0;
    if HidD_GetPreparsedData(h, &mut pp) == 0 {
        return None;
    }
    let mut c: HIDP_CAPS = std::mem::zeroed();
    let ok = HidP_GetCaps(pp, &mut c) == HIDP_STATUS_SUCCESS;
    HidD_FreePreparsedData(pp);
    ok.then(|| Caps { usage_page: c.UsagePage, in_len: c.InputReportByteLength as usize, out_len: c.OutputReportByteLength as usize })
}

pub fn enumerate(vendor: u16) -> Vec<DeviceInfo> {
    let mut out = vec![];
    unsafe {
        let mut guid: GUID = std::mem::zeroed();
        HidD_GetHidGuid(&mut guid);
        let set = SetupDiGetClassDevsW(&guid, null(), null_mut(), DIGCF_PRESENT | DIGCF_DEVICEINTERFACE);
        if set as isize == INVALID_HANDLE_VALUE as isize {
            return out;
        }
        let mut idx = 0;
        loop {
            let mut data: SP_DEVICE_INTERFACE_DATA = std::mem::zeroed();
            data.cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DATA>() as u32;
            if SetupDiEnumDeviceInterfaces(set, null(), &guid, idx, &mut data) == 0 {
                break;
            }
            idx += 1;
            let mut req = 0u32;
            SetupDiGetDeviceInterfaceDetailW(set, &data, null_mut(), 0, &mut req, null_mut());
            if req == 0 {
                continue;
            }
            let mut buf = vec![0u64; (req as usize).div_ceil(8)];
            let detail = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*detail).cbSize = std::mem::size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &data, detail, req, null_mut(), null_mut()) == 0 {
                continue;
            }
            let pptr = std::ptr::addr_of!((*detail).DevicePath) as *const u16;
            let plen = (req as usize - 4) / 2;
            let path = from_wide(std::slice::from_raw_parts(pptr, plen));
            let Ok(h) = open_handle(&path, 0, false) else { continue };
            let mut attr: HIDD_ATTRIBUTES = std::mem::zeroed();
            attr.Size = std::mem::size_of::<HIDD_ATTRIBUTES>() as u32;
            if HidD_GetAttributes(h, &mut attr) != 0 && attr.VendorID == vendor {
                let mut s = [0u16; 128];
                let serial = if HidD_GetSerialNumberString(h, s.as_mut_ptr() as *mut c_void, 256) != 0 { from_wide(&s) } else { String::new() };
                let mut p = [0u16; 128];
                let product = if HidD_GetProductString(h, p.as_mut_ptr() as *mut c_void, 256) != 0 { from_wide(&p) } else { String::new() };
                let usage_page = caps(h).map(|c| c.usage_page).unwrap_or(0);
                out.push(DeviceInfo { path, vendor_id: attr.VendorID, product_id: attr.ProductID, serial, product, usage_page });
            }
            CloseHandle(h);
        }
        SetupDiDestroyDeviceInfoList(set);
    }
    out
}

pub struct HidDevice {
    h: HANDLE,
    wev: HANDLE,
    rev: HANDLE,
    out_len: usize,
    rbuf: Box<[u8]>,
    rov: Box<OVERLAPPED>,
    read_pending: bool,
}

unsafe impl Send for HidDevice {}

impl HidDevice {
    pub fn open(path: &str) -> io::Result<Self> {
        unsafe {
            let h = open_handle(path, GENERIC_READ | GENERIC_WRITE, true)?;
            let c = caps(h).unwrap_or(Caps { usage_page: 0, in_len: 1025, out_len: 1025 });
            let wev = CreateEventW(null(), 1, 0, null());
            let rev = CreateEventW(null(), 1, 0, null());
            let mut rov: Box<OVERLAPPED> = Box::new(std::mem::zeroed());
            rov.hEvent = rev;
            Ok(Self { h, wev, rev, out_len: c.out_len.max(1), rbuf: vec![0u8; c.in_len.max(2)].into_boxed_slice(), rov, read_pending: false })
        }
    }

    /// `report` = report ID + payload; padded/truncated to the device output report length.
    pub fn write(&mut self, report: &[u8]) -> io::Result<()> {
        let mut tmp;
        let data = if report.len() == self.out_len {
            report
        } else {
            tmp = vec![0u8; self.out_len];
            let n = report.len().min(self.out_len);
            tmp[..n].copy_from_slice(&report[..n]);
            &tmp[..]
        };
        unsafe {
            let mut ov: OVERLAPPED = std::mem::zeroed();
            ov.hEvent = self.wev;
            ResetEvent(self.wev);
            if WriteFile(self.h, data.as_ptr(), data.len() as u32, null_mut(), &mut ov) == 0 {
                let e = GetLastError();
                if e != ERROR_IO_PENDING {
                    return Err(io::Error::from_raw_os_error(e as i32));
                }
                if WaitForSingleObject(self.wev, 1000) != WAIT_OBJECT_0 {
                    CancelIoEx(self.h, &ov);
                    let mut n = 0;
                    GetOverlappedResult(self.h, &ov, &mut n, 1);
                    return Err(io::Error::new(io::ErrorKind::TimedOut, "hid write timeout"));
                }
            }
            let mut n = 0u32;
            if GetOverlappedResult(self.h, &ov, &mut n, 0) == 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }

    /// Reads one input report (report ID stripped). Returns 0 on timeout; a pending read
    /// is kept across calls so no report is lost.
    pub fn read_timeout(&mut self, buf: &mut [u8], timeout_ms: u32) -> io::Result<usize> {
        unsafe {
            if !self.read_pending {
                ResetEvent(self.rev);
                let ovp: *mut OVERLAPPED = &mut *self.rov;
                if ReadFile(self.h, self.rbuf.as_mut_ptr(), self.rbuf.len() as u32, null_mut(), ovp) == 0 {
                    let e = GetLastError();
                    if e != ERROR_IO_PENDING {
                        return Err(io::Error::from_raw_os_error(e as i32));
                    }
                }
                self.read_pending = true;
            }
            if WaitForSingleObject(self.rev, timeout_ms) != WAIT_OBJECT_0 {
                return Ok(0);
            }
            let mut n = 0u32;
            let ok = GetOverlappedResult(self.h, &*self.rov, &mut n, 0);
            self.read_pending = false;
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            let n = n as usize;
            if n <= 1 {
                return Ok(0);
            }
            // first byte is the report ID (0 = device without numbered reports)
            let src = &self.rbuf[1..n];
            let m = src.len().min(buf.len());
            buf[..m].copy_from_slice(&src[..m]);
            Ok(m)
        }
    }
}

impl Drop for HidDevice {
    fn drop(&mut self) {
        unsafe {
            if self.read_pending {
                CancelIoEx(self.h, &*self.rov);
                let mut n = 0;
                GetOverlappedResult(self.h, &*self.rov, &mut n, 1);
            }
            CloseHandle(self.h);
            CloseHandle(self.wev);
            CloseHandle(self.rev);
        }
    }
}
