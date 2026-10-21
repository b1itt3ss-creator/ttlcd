//! Thermaltake TT LCD USB-HID protocol (VID 0x264A, PID 0x2348 and siblings).
//! See docs/PROTOCOL.md. Every output report = report ID 0x00 + 1024 bytes.
//!
//! Control frame:  5A | esc(LEN_be16 | DATA | CKSUM) | 5A   (esc: 5A->5B01, 5B->5B02)
//! Image block:    5C | LEN_be16 | ts&0xFF | total_be16 | index_be16 | 01 | 15x00 | <=1000 JPEG bytes

pub const REPORT_SIZE: usize = 1024;
pub const CTRL: u8 = 0x5a;
const ESC: u8 = 0x5b;
const RT: u8 = 0x5c;
pub const RT_HEADER: usize = 24;
pub const RT_DATA: usize = REPORT_SIZE - RT_HEADER; // 1000

fn sum(b: &[u8]) -> u8 {
    b.iter().fold(0u8, |a, &c| a.wrapping_add(c))
}

pub fn escape(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len() + 8);
    for &c in b {
        match c {
            CTRL => o.extend_from_slice(&[ESC, 1]),
            ESC => o.extend_from_slice(&[ESC, 2]),
            _ => o.push(c),
        }
    }
    o
}

pub fn unescape(b: &[u8]) -> Vec<u8> {
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == ESC && i + 1 < b.len() {
            o.push(match b[i + 1] {
                1 => CTRL,
                2 => ESC,
                3 => RT,
                n => n,
            });
            i += 2;
        } else {
            o.push(b[i]);
            i += 1;
        }
    }
    o
}

/// Text request: "POST <cmd> 1\r\nSeqNumber=..\r\nDate=..\r\n[ContentType/Length]\r\n<body>"
pub fn build_request(cmd: &str, seq: u32, body: Option<&str>, date_ms: u64) -> Vec<u8> {
    let mut s = format!("POST {cmd} 1\r\nSeqNumber={seq}\r\nDate={date_ms}\r\n");
    if let Some(b) = body {
        s += &format!("ContentType=json\r\nContentLength={}\r\n", b.len());
    }
    s += "\r\n";
    let mut v = s.into_bytes();
    if let Some(b) = body {
        v.extend_from_slice(b.as_bytes());
    }
    v
}

pub fn pack_control(data: &[u8]) -> Vec<u8> {
    let len = data.len() + 5;
    assert!(len <= 0xffff, "control frame too large");
    let mut inner = Vec::with_capacity(len - 2);
    inner.extend_from_slice(&(len as u16).to_be_bytes());
    inner.extend_from_slice(data);
    let ck = sum(&inner);
    inner.push(ck);
    let mut f = Vec::with_capacity(len + 8);
    f.push(CTRL);
    f.extend_from_slice(&escape(&inner));
    f.push(CTRL);
    f
}

/// Split a frame into 1025-byte output reports (report ID 0 + zero padded payload).
pub fn to_reports(frame: &[u8]) -> Vec<[u8; REPORT_SIZE + 1]> {
    frame
        .chunks(REPORT_SIZE)
        .map(|c| {
            let mut r = [0u8; REPORT_SIZE + 1];
            r[1..1 + c.len()].copy_from_slice(c);
            r
        })
        .collect()
}

#[derive(Debug, Clone, Default)]
pub struct Response {
    pub code: u16,
    pub ack: Option<u32>,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Response {
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_str(&self.body).ok()
    }
}

pub fn parse_response(data: &[u8]) -> Response {
    let sep = data.windows(4).position(|w| w == b"\r\n\r\n");
    let head = String::from_utf8_lossy(&data[..sep.unwrap_or(data.len())]).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let code = first.split_whitespace().nth(1).and_then(|c| c.parse().ok()).unwrap_or(0);
    let mut r = Response { code, ..Default::default() };
    for l in lines {
        if let Some((k, v)) = l.split_once('=') {
            if k == "AckNumber" {
                r.ack = v.trim().parse().ok();
            }
            r.headers.push((k.to_string(), v.to_string()));
        }
    }
    if let Some(p) = sep {
        let mut body = &data[p + 4..];
        if let Some(cl) = r.headers.iter().find(|(k, _)| k == "ContentLength").and_then(|(_, v)| v.parse::<usize>().ok()) {
            body = &body[..cl.min(body.len())];
        }
        r.body = String::from_utf8_lossy(body).to_string();
    }
    r
}

/// Incremental reader for input reports (frames may span reports, are zero padded).
#[derive(Default)]
pub struct FrameReader {
    buf: Vec<u8>,
}

impl FrameReader {
    pub fn push(&mut self, chunk: &[u8]) -> Vec<Response> {
        self.buf.extend_from_slice(chunk);
        let mut out = vec![];
        loop {
            let Some(start) = self.buf.iter().position(|&c| c == CTRL) else {
                self.buf.clear();
                break;
            };
            self.buf.drain(..start);
            let Some(end) = self.buf[1..].iter().position(|&c| c == CTRL).map(|p| p + 1) else {
                if self.buf.len() > 128 * 1024 {
                    self.buf.clear();
                }
                break;
            };
            let inner = unescape(&self.buf[1..end]);
            let ok = inner.len() >= 3
                && u16::from_be_bytes([inner[0], inner[1]]) as usize == inner.len() + 2
                && inner[inner.len() - 1] == sum(&inner[..inner.len() - 1]);
            if !ok {
                self.buf.drain(..end); // maybe started on an end delimiter
                continue;
            }
            self.buf.drain(..=end);
            let z = self.buf.iter().take_while(|&&c| c == 0).count();
            self.buf.drain(..z);
            out.push(parse_response(&inner[2..inner.len() - 1]));
        }
        out
    }
}

/// Split a JPEG into real-time display blocks (1025-byte reports).
pub fn jpeg_blocks(jpeg: &[u8], unix_secs: u64) -> Vec<[u8; REPORT_SIZE + 1]> {
    let total = jpeg.len().div_ceil(RT_DATA);
    assert!(total <= 0xffff);
    let stamp = (unix_secs & 0xff) as u8;
    jpeg.chunks(RT_DATA)
        .enumerate()
        .map(|(i, c)| {
            let mut r = [0u8; REPORT_SIZE + 1];
            let p = &mut r[1..];
            p[0] = RT;
            p[1..3].copy_from_slice(&((c.len() + RT_HEADER - 3) as u16).to_be_bytes());
            p[3] = stamp;
            p[4..6].copy_from_slice(&(total as u16).to_be_bytes());
            p[6..8].copy_from_slice(&(i as u16).to_be_bytes());
            p[8] = 1;
            p[RT_HEADER..RT_HEADER + c.len()].copy_from_slice(c);
            r
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(b: &[u8]) -> String {
        b.iter().map(|x| format!("{x:02x}")).collect()
    }

    #[test]
    fn requests_match_captured_app_traffic() {
        let g = [
            ("conn", 0, None, 1792579978278u64, "5a0035504f535420636f6e6e20310d0a5365714e756d6265723d300d0a446174653d313739323537393937383237380d0a0d0a715a"),
            ("power", 1, Some(r#"{"event":"resume"}"#), 1792579978673, "5a006c504f535420706f77657220310d0a5365714e756d6265723d310d0a446174653d313739323537393937383637330d0a436f6e74656e74547970653d6a736f6e0d0a436f6e74656e744c656e6774683d31380d0a0d0a7b226576656e74223a22726573756d65227d195a"),
            ("realtimeDisplay", 2, Some(r#"{"enable":true}"#), 1792579979083, "5a0073504f5354207265616c74696d65446973706c617920310d0a5365714e756d6265723d320d0a446174653d313739323537393937393038330d0a436f6e74656e74547970653d6a736f6e0d0a436f6e74656e744c656e6774683d31350d0a0d0a7b22656e61626c65223a747275657d465a"),
            ("rotate", 71, Some(r#"{"degree":90}"#), 1792580567984, "5a0069504f535420726f7461746520310d0a5365714e756d6265723d37310d0a446174653d313739323538303536373938340d0a436f6e74656e74547970653d6a736f6e0d0a436f6e74656e744c656e6774683d31330d0a0d0a7b22646567726565223a39307d7f5a"),
            ("brightness", 54, Some(r#"{"value":100}"#), 1792582231876, "5a006d504f5354206272696768746e65737320310d0a5365714e756d6265723d35340d0a446174653d313739323538323233313837360d0a436f6e74656e74547970653d6a736f6e0d0a436f6e74656e744c656e6774683d31330d0a0d0a7b2276616c7565223a3130307dfd5a"),
        ];
        for (cmd, seq, body, date, h) in g {
            assert_eq!(hex(&pack_control(&build_request(cmd, seq, body, date))), h, "{cmd}");
        }
    }

    #[test]
    fn parses_real_escaped_reply() {
        let raw = include_bytes!("../tests/fixtures/conn-response.bin");
        let r = FrameReader::default().push(raw);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].code, 200);
        assert_eq!(r[0].ack, Some(1));
        let j = r[0].json().unwrap();
        assert_eq!(j["sn"], "BYZL2538CM20AM001711");
        let mut rr = FrameReader::default();
        assert!(rr.push(&raw[..200]).is_empty());
        assert_eq!(rr.push(&raw[200..]).len(), 1);
    }

    #[test]
    fn escape_roundtrip() {
        for n in 80..100 {
            let mut d = vec![b'x'; n];
            d.extend_from_slice(b"Z[Z");
            let f = pack_control(&d);
            assert_eq!(f[1..].iter().position(|&c| c == CTRL).unwrap() + 1, f.len() - 1);
            let mut padded = f.clone();
            padded.extend_from_slice(&[0; 10]);
            assert_eq!(FrameReader::default().push(&padded).len(), 1, "n={n}");
        }
    }

    #[test]
    fn blocks_identical_to_capture() {
        let cap = include_bytes!("../tests/fixtures/rt-frame.bin");
        let mut pk = vec![];
        let mut o = 0;
        while o + 4 <= cap.len() {
            let n = u32::from_le_bytes(cap[o..o + 4].try_into().unwrap()) as usize;
            pk.push(&cap[o + 4..o + 4 + n]);
            o += 4 + n;
        }
        let jpeg: Vec<u8> = pk
            .iter()
            .flat_map(|p| p[25..4 + u16::from_be_bytes([p[2], p[3]]) as usize].to_vec())
            .collect();
        let stamp = pk[0][4] as u64;
        let mine = jpeg_blocks(&jpeg, 256 * 1000 + stamp);
        assert_eq!(mine.len(), pk.len());
        for (a, b) in mine.iter().zip(pk) {
            assert_eq!(&a[..], b);
        }
    }
}
