//! Minimal HID access without C dependencies: hidraw on Linux, SetupAPI/HID.dll on Windows.

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::{enumerate, HidDevice};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use self::windows::{enumerate, HidDevice};

#[cfg(not(any(windows, target_os = "linux")))]
mod unsupported {
    use super::DeviceInfo;
    pub struct HidDevice;
    impl HidDevice {
        pub fn open(_: &str) -> std::io::Result<Self> {
            Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "platform not supported"))
        }
        pub fn write(&mut self, _: &[u8]) -> std::io::Result<()> { unreachable!() }
        pub fn read_timeout(&mut self, _: &mut [u8], _: u32) -> std::io::Result<usize> { unreachable!() }
    }
    pub fn enumerate(_: u16) -> Vec<DeviceInfo> { vec![] }
}
#[cfg(not(any(windows, target_os = "linux")))]
pub use unsupported::{enumerate, HidDevice};

#[derive(Debug, Clone)]
pub struct DeviceInfo {
    pub path: String,
    pub vendor_id: u16,
    pub product_id: u16,
    pub serial: String,
    pub product: String,
    pub usage_page: u16,
}
