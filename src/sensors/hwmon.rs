//! Linux /sys/class/hwmon: temperatures, fans (incl. AIO pump), power, AMD GPU.
use super::Snapshot;
use std::fs;
use std::path::Path;

fn rd(p: &Path) -> Option<String> {
    fs::read_to_string(p).ok().map(|s| s.trim().to_string())
}
fn num(p: &Path) -> Option<f64> {
    rd(p)?.parse().ok()
}
fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>().trim_matches('_').to_string()
}

pub fn read(s: &mut Snapshot) {
    let Ok(rdir) = fs::read_dir("/sys/class/hwmon") else { return };
    let mut dirs: Vec<_> = rdir.flatten().map(|e| e.path()).collect();
    dirs.sort();
    let mut seen = std::collections::HashMap::<String, u32>::new();
    for d in dirs {
        let chip = rd(&d.join("name")).unwrap_or_else(|| "hwmon".into());
        let n = seen.entry(chip.clone()).or_insert(0);
        let chip_id = if *n == 0 { slug(&chip) } else { format!("{}{}", slug(&chip), n) };
        *n += 1;
        let group = format!("hwmon {chip}");
        let Ok(files) = fs::read_dir(&d) else { continue };
        let mut files: Vec<String> = files.flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
        files.sort();
        for f in &files {
            let Some(base) = f.strip_suffix("_input") else { continue };
            let label = rd(&d.join(format!("{base}_label"))).unwrap_or_else(|| base.to_string());
            let id = format!("hwmon.{chip_id}.{}", slug(&label));
            let Some(v) = num(&d.join(f)) else { continue };
            if base.starts_with("temp") {
                s.put(id, format!("{chip} {label}"), &group, v / 1000.0, "°C");
            } else if base.starts_with("fan") {
                s.put(id, format!("{chip} {label}"), &group, v, "RPM");
            } else if base.starts_with("power") {
                s.put(id, format!("{chip} {label}"), &group, v / 1e6, "W");
            } else if base.starts_with("in") {
                s.put(id, format!("{chip} {label}"), &group, v / 1000.0, "V");
            }
        }
        for f in &files {
            if let Some(base) = f.strip_suffix("_average").filter(|b| b.starts_with("power")) {
                if let Some(v) = num(&d.join(f)) {
                    s.put(format!("hwmon.{chip_id}.{base}"), format!("{chip} {base}"), &group, v / 1e6, "W");
                }
            }
        }
        if chip == "amdgpu" {
            let dev = d.join("device");
            let p = if s.get("gpu.temp").is_none() { "gpu" } else { "gpu_amd" };
            for (l, k) in [("edge", "temp"), ("junction", "hotspot"), ("mem", "mem_temp")] {
                if let Some(r) = s.get(&format!("hwmon.{chip_id}.{l}")).map(|r| r.value) {
                    s.put(format!("{p}.{k}"), format!("AMD GPU {l}"), "AMD GPU", r, "°C");
                }
            }
            if let Some(v) = num(&dev.join("gpu_busy_percent")) {
                s.put(format!("{p}.usage"), "AMD GPU usage", "AMD GPU", v, "%");
            }
            if let (Some(u), Some(t)) = (num(&dev.join("mem_info_vram_used")), num(&dev.join("mem_info_vram_total"))) {
                s.put(format!("{p}.mem_usage"), "AMD VRAM usage", "AMD GPU", 100.0 * u / t.max(1.0), "%");
                s.put(format!("{p}.mem_used"), "AMD VRAM used", "AMD GPU", u / 1073741824.0, "GB");
            }
            if let Some(w) = num(&d.join("power1_average")).or_else(|| num(&d.join("power1_input"))) {
                s.put(format!("{p}.power"), "AMD GPU power", "AMD GPU", w / 1e6, "W");
            }
        }
    }
}
