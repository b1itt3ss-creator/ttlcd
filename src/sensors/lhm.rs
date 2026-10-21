//! LibreHardwareMonitor "Remote Web Server" (Options > Remote Web Server > Run), data.json.
//! Gives Windows users CPU/motherboard temperatures, fans, pump and liquid sensors.
use super::Snapshot;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

fn http_get(url: &str) -> Option<String> {
    let rest = url.strip_prefix("http://")?;
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    let path = if path == "/" || path.is_empty() { "/data.json" } else { path };
    let hp = if hostport.contains(':') { hostport.to_string() } else { format!("{hostport}:80") };
    let addr = hp.to_socket_addrs().ok()?.next()?;
    let mut s = TcpStream::connect_timeout(&addr, Duration::from_millis(300)).ok()?;
    s.set_read_timeout(Some(Duration::from_millis(800))).ok()?;
    write!(s, "GET {path} HTTP/1.0\r\nHost: {hostport}\r\nConnection: close\r\n\r\n").ok()?;
    let mut b = Vec::new();
    s.read_to_end(&mut b).ok()?;
    let t = String::from_utf8_lossy(&b).to_string();
    t.find("\r\n\r\n").map(|i| t[i + 4..].to_string())
}

fn parse_value(v: &str) -> Option<(f64, String)> {
    let v = v.trim();
    let num: String = v.chars().take_while(|c| c.is_ascii_digit() || *c == ',' || *c == '.' || *c == '-').collect();
    let x: f64 = num.replace(',', ".").parse().ok()?;
    let unit = v[num.len()..].trim().to_string();
    Some((x, unit))
}

fn slug(s: &str) -> String {
    s.chars().map(|c| if c.is_ascii_alphanumeric() { c.to_ascii_lowercase() } else { '_' }).collect::<String>().split('_').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("_")
}

fn is_hardware(n: &serde_json::Value, depth: usize) -> bool {
    // tree: Sensor(0) > computer(1) > hardware(2) > [sub-hardware(3)] > group > sensor
    if depth == 2 {
        return true;
    }
    // sub-hardware (e.g. SuperIO chip under the motherboard): its children are groups that contain
    // sensors, while a sensor group's children are leaf sensors (no children)
    depth == 3
        && n["SensorId"].as_str().is_none()
        && n["Children"].as_array().map_or(false, |c| c.iter().any(|g| g["Children"].as_array().map_or(false, |gc| !gc.is_empty())))
}

fn walk(n: &serde_json::Value, path: &mut Vec<String>, hw: &str, s: &mut Snapshot) {
    let text = n["Text"].as_str().unwrap_or("");
    let has_children = n["Children"].as_array().map_or(false, |c| !c.is_empty());
    let hw_name = if is_hardware(n, path.len()) { if path.len() == 3 { format!("{hw} {text}") } else { text.to_string() } } else { hw.to_string() };
    if !has_children {
        if let Some(v) = n["Value"].as_str() {
            if let Some((x, unit)) = parse_value(v) {
                let kind = n["Type"].as_str().unwrap_or("");
                let hwslug = if hw_name.to_lowercase().contains("cpu") || hw_name.to_lowercase().contains("ryzen") || hw_name.to_lowercase().contains("intel core") { "cpu".to_string() } else { slug(&hw_name) };
                let id = format!("lhm.{}.{}{}", hwslug, slug(text), if kind.is_empty() { String::new() } else { format!("_{}", slug(kind)) });
                let id = id.replace("_temperature", "").replace("_load", "_load").replace("__", "_");
                let unit = match unit.as_str() { "°C" | "C" => "°C".to_string(), u => u.to_string() };
                s.put(id, format!("{hw_name} {text}"), &format!("LHM {hw_name}"), x, &unit);
            }
        }
    }
    if let Some(ch) = n["Children"].as_array() {
        path.push(text.to_string());
        for c in ch {
            walk(c, path, &hw_name, s);
        }
        path.pop();
    }
}

pub fn read(url: &str, s: &mut Snapshot) -> bool {
    let Some(body) = http_get(url) else { return false };
    parse(&body, s)
}

pub fn parse(body: &str, s: &mut Snapshot) -> bool {
    let Ok(j) = serde_json::from_str::<serde_json::Value>(body) else { return false };
    walk(&j, &mut vec![], "", s);
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn parses_lhm_tree() {
        let j = r#"{"id":0,"Text":"Sensor","ImageURL":"","Children":[{"id":1,"Text":"PC","ImageURL":"images_icon/computer.png","Children":[
          {"id":2,"Text":"AMD Ryzen 7 5700X3D","ImageURL":"images_icon/cpu.png","Children":[
            {"id":3,"Text":"Temperatures","ImageURL":"images_icon/temperature.png","Children":[
              {"id":4,"Text":"Core (Tctl/Tdie)","Value":"45,3 °C","SensorId":"/amdcpu/0/temperature/2","Type":"Temperature","ImageURL":"images/transparent.png","Children":[]}]},
            {"id":5,"Text":"Load","ImageURL":"images_icon/load.png","Children":[
              {"id":6,"Text":"CPU Total","Value":"7,5 %","SensorId":"/amdcpu/0/load/0","Type":"Load","ImageURL":"images/transparent.png","Children":[]}]}]},
          {"id":7,"Text":"ASUS B550","ImageURL":"images_icon/mainboard.png","Children":[
            {"id":8,"Text":"Nuvoton NCT6798D","ImageURL":"images_icon/chip.png","Children":[
              {"id":9,"Text":"Fans","ImageURL":"images_icon/fan.png","Children":[
                {"id":10,"Text":"Fan #2","Value":"2650 RPM","SensorId":"/lpc/nct6798d/0/fan/1","Type":"Fan","ImageURL":"images/transparent.png","Children":[]}]}]}]}]}]}"#;
        let mut s = super::Snapshot::default();
        super::parse(j, &mut s);
        let t = s.get("lhm.cpu.core_tctl_tdie").expect("cpu temp");
        assert!((t.value - 45.3).abs() < 1e-6 && t.unit == "°C");
        assert!(s.get("lhm.cpu.cpu_total_load").is_some());
        let fan = s.order.iter().find(|id| id.contains("fan_2")).expect("fan");
        assert!(fan.starts_with("lhm.asus_b550_nuvoton_nct6798d"), "{fan}");
        super::super::derive_aliases(&mut s);
        assert_eq!(s.get("cpu.temp").unwrap().value, 45.3);
    }
}
