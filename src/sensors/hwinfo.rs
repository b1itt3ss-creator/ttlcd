//! HWiNFO "Shared Memory Support" reader (Windows). Works without admin rights while HWiNFO
//! runs with Settings > "Shared Memory Support" enabled. Gives CPU temperature, fans, pump,
//! motherboard sensors, etc.
#![cfg_attr(not(windows), allow(dead_code))]
use super::Snapshot;

const SIG_ACTIVE: u32 = 0x5369_5748; // "HWiS"

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>().split('_').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("_")
}

fn cstr(b: &[u8]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    // ANSI (Windows-1252 for the characters HWiNFO uses, e.g. 0xB0 = '°')
    b[..n].iter().map(|&c| c as char).collect()
}

fn u32_at(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn f64_at(b: &[u8], o: usize) -> Option<f64> {
    Some(f64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// Parse a copy of the shared memory block.
pub fn parse(m: &[u8], s: &mut Snapshot) -> bool {
    if u32_at(m, 0) != Some(SIG_ACTIVE) {
        return false;
    }
    let (Some(so), Some(ss), Some(sn), Some(ro), Some(rs), Some(rn)) = (u32_at(m, 20), u32_at(m, 24), u32_at(m, 28), u32_at(m, 32), u32_at(m, 36), u32_at(m, 40)) else { return false };
    let sensors: Vec<String> = (0..sn as usize)
        .map(|i| {
            let e = so as usize + i * ss as usize;
            let user = m.get(e + 136..e + 264).map(cstr).unwrap_or_default();
            if user.is_empty() { m.get(e + 8..e + 136).map(cstr).unwrap_or_default() } else { user }
        })
        .collect();
    let mut seen = std::collections::HashSet::new();
    for i in 0..rn as usize {
        let e = ro as usize + i * rs as usize;
        let (Some(kind), Some(si), Some(value)) = (u32_at(m, e), u32_at(m, e + 4), f64_at(m, e + 284)) else { continue };
        if kind == 0 {
            continue;
        }
        let orig = m.get(e + 12..e + 140).map(cstr).unwrap_or_default();
        let user = m.get(e + 140..e + 268).map(cstr).unwrap_or_default();
        let label = if user.is_empty() { orig } else { user };
        let mut unit = m.get(e + 268..e + 284).map(cstr).unwrap_or_default();
        if kind == 1 && unit.contains('C') {
            unit = "°C".into();
        }
        let sensor = sensors.get(si as usize).cloned().unwrap_or_default();
        let mut id = format!("hwinfo.{}.{}", slug(&sensor), slug(&label));
        let mut k = 2;
        while !seen.insert(id.clone()) {
            id = format!("hwinfo.{}.{}_{k}", slug(&sensor), slug(&label));
            k += 1;
        }
        s.put(id, format!("{label}"), &format!("HWiNFO {sensor}"), value, &unit);
    }
    true
}

#[cfg(windows)]
pub fn read(s: &mut Snapshot) -> bool {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Memory::*;
    let name: Vec<u16> = "Global\\HWiNFO_SENS_SM2".encode_utf16().chain(Some(0)).collect();
    unsafe {
        let h = OpenFileMappingW(FILE_MAP_READ, 0, name.as_ptr());
        if h.is_null() {
            return false;
        }
        let v = MapViewOfFile(h, FILE_MAP_READ, 0, 0, 0);
        let mut ok = false;
        if !v.Value.is_null() {
            let mut info: MEMORY_BASIC_INFORMATION = std::mem::zeroed();
            VirtualQuery(v.Value, &mut info, std::mem::size_of::<MEMORY_BASIC_INFORMATION>());
            let len = info.RegionSize.min(64 * 1024 * 1024);
            let copy = std::slice::from_raw_parts(v.Value as *const u8, len).to_vec();
            ok = parse(&copy, s);
            UnmapViewOfFile(v);
        }
        CloseHandle(h);
        ok
    }
}

#[cfg(not(windows))]
pub fn read(_: &mut Snapshot) -> bool {
    false
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_shared_memory_layout() {
        // header + 1 sensor + 2 readings, laid out like HWiNFO_SENSORS_SHARED_MEM2 (pack 1)
        let (so, ss, ro, rs) = (44usize, 264usize, 44 + 264, 316usize);
        let mut m = vec![0u8; ro + 2 * rs];
        m[0..4].copy_from_slice(&0x5369_5748u32.to_le_bytes());
        for (o, v) in [(20, so), (24, ss), (28, 1), (32, ro), (36, rs), (40, 2)] {
            m[o..o + 4].copy_from_slice(&(v as u32).to_le_bytes());
        }
        m[so + 8..so + 8 + 28].copy_from_slice(b"CPU [#0]: AMD Ryzen 7 5700X3");
        let mut put = |i: usize, kind: u32, label: &[u8], unit: &[u8], val: f64| {
            let e = ro + i * rs;
            m[e..e + 4].copy_from_slice(&kind.to_le_bytes());
            m[e + 12..e + 12 + label.len()].copy_from_slice(label);
            m[e + 268..e + 268 + unit.len()].copy_from_slice(unit);
            m[e + 284..e + 292].copy_from_slice(&val.to_le_bytes());
        };
        put(0, 1, b"CPU (Tctl/Tdie)", &[0xB0, b'C'], 47.5);
        put(1, 7, b"Total CPU Usage", b"%", 12.0);
        let mut s = super::Snapshot::default();
        assert!(super::parse(&m, &mut s));
        let t = s.get("hwinfo.cpu_0_amd_ryzen_7_5700x3.cpu_tctl_tdie").expect("temp");
        assert_eq!((t.value, t.unit.as_str()), (47.5, "°C"));
        super::super::derive_aliases(&mut s);
        assert_eq!(s.get("cpu.temp").unwrap().value, 47.5);
    }
}
