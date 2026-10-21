//! NVIDIA GPUs through NVML (loaded at runtime: nvml.dll / libnvidia-ml.so.1). No-op without it.
use super::Snapshot;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;

pub struct Nvidia {
    nvml: Option<Nvml>,
    retry_at: std::time::Instant,
}

impl Nvidia {
    pub fn new() -> Self {
        let mut s = Self { nvml: None, retry_at: std::time::Instant::now() };
        s.try_init();
        s
    }
    fn try_init(&mut self) {
        self.nvml = Nvml::init().ok().or_else(|| {
            // Linux distributions often ship only the versioned soname
            #[cfg(target_os = "linux")]
            {
                Nvml::builder().lib_path(std::ffi::OsStr::new("libnvidia-ml.so.1")).init().ok()
            }
            #[cfg(not(target_os = "linux"))]
            {
                None
            }
        });
        self.retry_at = std::time::Instant::now() + std::time::Duration::from_secs(60);
    }

    pub fn read(&mut self, s: &mut Snapshot) -> bool {
        if self.nvml.is_none() {
            if std::time::Instant::now() > self.retry_at {
                self.try_init();
            }
            return false;
        }
        let nvml = self.nvml.as_ref().unwrap();
        let n = nvml.device_count().unwrap_or(0);
        for i in 0..n {
            let Ok(d) = nvml.device_by_index(i) else { continue };
            let p = if i == 0 { "gpu".to_string() } else { format!("gpu{i}") };
            let name = d.name().unwrap_or_else(|_| "GPU".into());
            let g = format!("GPU {}", if i == 0 { name.clone() } else { format!("{i} {name}") });
            if let Ok(t) = d.temperature(TemperatureSensor::Gpu) {
                s.put(format!("{p}.temp"), format!("{name} temperatura"), &g, t as f64, "°C");
            }
            if let Ok(u) = d.utilization_rates() {
                s.put(format!("{p}.usage"), format!("{name} uso"), &g, u.gpu as f64, "%");
                s.put(format!("{p}.mem_busy"), format!("{name} controlador memória"), &g, u.memory as f64, "%");
            }
            if let Ok(m) = d.memory_info() {
                s.put(format!("{p}.mem_usage"), format!("{name} VRAM uso"), &g, 100.0 * m.used as f64 / m.total.max(1) as f64, "%");
                s.put(format!("{p}.mem_used"), format!("{name} VRAM usada"), &g, m.used as f64 / 1073741824.0, "GB");
            }
            if let Ok(w) = d.power_usage() {
                s.put(format!("{p}.power"), format!("{name} potência"), &g, w as f64 / 1000.0, "W");
            }
            if let Ok(f) = d.fan_speed(0) {
                s.put(format!("{p}.fan"), format!("{name} ventoinha"), &g, f as f64, "%");
            }
            if let Ok(c) = d.clock_info(Clock::Graphics) {
                s.put(format!("{p}.clock"), format!("{name} clock"), &g, c as f64, "MHz");
            }
            if let Ok(c) = d.clock_info(Clock::Memory) {
                s.put(format!("{p}.mem_clock"), format!("{name} clock memória"), &g, c as f64, "MHz");
            }
        }
        n > 0
    }
}
