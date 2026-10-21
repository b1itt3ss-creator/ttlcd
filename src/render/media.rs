//! Media sources: static images, animated GIFs (cached or streamed) and videos (ffmpeg).

use crate::theme::Fit;
use image::{imageops::FilterType, AnimationDecoder, RgbaImage};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

/// Scale an image to w x h according to fit (letterbox is transparent).
pub fn fit_image(img: &RgbaImage, w: u32, h: u32, fit: Fit) -> RgbaImage {
    let (iw, ih) = img.dimensions();
    if iw == 0 || ih == 0 {
        return RgbaImage::new(w, h);
    }
    match fit {
        Fit::Stretch => image::imageops::resize(img, w, h, FilterType::Triangle),
        Fit::Cover | Fit::Contain => {
            let s = if fit == Fit::Cover { (w as f32 / iw as f32).max(h as f32 / ih as f32) } else { (w as f32 / iw as f32).min(h as f32 / ih as f32) };
            let (nw, nh) = (((iw as f32 * s).round() as u32).max(1), ((ih as f32 * s).round() as u32).max(1));
            let r = if nw == iw && nh == ih { img.clone() } else { image::imageops::resize(img, nw, nh, FilterType::Triangle) };
            let mut out = RgbaImage::new(w, h);
            let (ox, oy) = ((w as i64 - nw as i64) / 2, (h as i64 - nh as i64) / 2);
            image::imageops::overlay(&mut out, &r, ox, oy);
            out
        }
    }
}

/// Straight RGBA -> premultiplied Pixmap.
pub fn to_pixmap(img: RgbaImage) -> Option<Pixmap> {
    let (w, h) = img.dimensions();
    let mut data = img.into_raw();
    for px in data.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a < 255 {
            for c in &mut px[..3] {
                *c = (*c as u32 * a / 255) as u8;
            }
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?)
}

pub fn ffmpeg_path(custom: Option<&str>) -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = vec![];
    if let Some(c) = custom.filter(|c| !c.is_empty()) {
        cands.push(c.into());
    }
    if let Ok(e) = std::env::var("TTLCD_FFMPEG") {
        cands.push(e.into());
    }
    let exe = if cfg!(windows) { "ffmpeg.exe" } else { "ffmpeg" };
    if let Ok(me) = std::env::current_exe() {
        if let Some(d) = me.parent() {
            // bundled with the release: next to ttlcd, or ~/.local/lib/ttlcd/ffmpeg (Linux install)
            cands.push(d.join(exe));
            cands.push(d.join("..").join("lib").join("ttlcd").join(exe));
        }
    }
    if let Some(path) = std::env::var_os("PATH") {
        for d in std::env::split_paths(&path) {
            cands.push(d.join(exe));
        }
    }
    #[cfg(windows)]
    if let Some(l) = dirs::data_local_dir() {
        cands.push(l.join("Programs").join("TT LCD Screen").join("ffmpeg.exe"));
    }
    cands.into_iter().find(|p| p.is_file())
}

pub struct Video {
    child: Child,
    rx: Receiver<Vec<u8>>,
    w: u32,
    h: u32,
    pub last: Option<Arc<Pixmap>>,
    pub error: Option<String>,
}

impl Video {
    pub fn open(ffmpeg: &Path, file: &Path, w: u32, h: u32, fit: Fit, fps: u32) -> Result<Self, String> {
        let vf = match fit {
            Fit::Cover => format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}"),
            Fit::Contain => format!("scale={w}:{h}:force_original_aspect_ratio=decrease,pad={w}:{h}:(ow-iw)/2:(oh-ih)/2:color=black@0"),
            Fit::Stretch => format!("scale={w}:{h}"),
        };
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin", "-stream_loop", "-1", "-i"])
            .arg(file)
            .args(["-an", "-sn", "-vf", &format!("{vf},fps={fps}"), "-pix_fmt", "rgba", "-f", "rawvideo", "pipe:1"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        }
        let mut child = cmd.spawn().map_err(|e| format!("ffmpeg: {e}"))?;
        let mut out = child.stdout.take().unwrap();
        let (tx, rx) = sync_channel::<Vec<u8>>(3); // back-pressure: ffmpeg waits when full
        let n = (w * h * 4) as usize;
        std::thread::Builder::new()
            .name("ttlcd-video".into())
            .spawn(move || loop {
                let mut buf = vec![0u8; n];
                if out.read_exact(&mut buf).is_err() || tx.send(buf).is_err() {
                    break;
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { child, rx, w, h, last: None, error: None })
    }

    /// Advance one frame (called once per rendered frame).
    pub fn next(&mut self) -> Option<Arc<Pixmap>> {
        match self.rx.try_recv() {
            Ok(buf) => {
                // ffmpeg rgba is straight alpha; premultiply only when needed
                if let Some(img) = RgbaImage::from_raw(self.w, self.h, buf) {
                    self.last = to_pixmap(img).map(Arc::new);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) if self.last.is_none() => {
                self.error = Some("ffmpeg não conseguiu abrir o vídeo".into());
            }
            Err(_) => {}
        }
        self.last.clone()
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

const GIF_CACHE_BUDGET: usize = 48 * 1024 * 1024;

pub enum Gif {
    Cached { frames: Vec<(Arc<Pixmap>, u32)>, total: u32 },
    Stream { path: PathBuf, w: u32, h: u32, fit: Fit, frames: Option<Box<dyn Iterator<Item = image::ImageResult<image::Frame>>>>, cur: Option<Arc<Pixmap>>, due: Instant },
}

fn gif_frames(path: &Path) -> Result<image::Frames<'static>, String> {
    let f = std::io::BufReader::new(std::fs::File::open(path).map_err(|e| e.to_string())?);
    let d = image::codecs::gif::GifDecoder::new(f).map_err(|e| e.to_string())?;
    Ok(d.into_frames())
}

fn delay_ms(f: &image::Frame) -> u32 {
    let (n, d) = f.delay().numer_denom_ms();
    let ms = if d == 0 { 100 } else { n / d };
    if ms < 20 { 100 } else { ms } // browsers treat 0/10 ms as 100 ms
}

impl Gif {
    pub fn open(path: &Path, w: u32, h: u32, fit: Fit) -> Result<Self, String> {
        let per = (w * h * 4) as usize;
        let mut frames = vec![];
        let mut total = 0;
        for f in gif_frames(path)? {
            let f = f.map_err(|e| e.to_string())?;
            if (frames.len() + 1) * per > GIF_CACHE_BUDGET {
                return Ok(Gif::Stream { path: path.to_path_buf(), w, h, fit, frames: None, cur: None, due: Instant::now() });
            }
            let d = delay_ms(&f);
            if let Some(p) = to_pixmap(fit_image(f.buffer(), w, h, fit)) {
                frames.push((Arc::new(p), d));
                total += d;
            }
        }
        if frames.is_empty() {
            return Err("GIF vazio".into());
        }
        Ok(Gif::Cached { frames, total })
    }

    pub fn frame(&mut self, t: Duration) -> Option<Arc<Pixmap>> {
        match self {
            Gif::Cached { frames, total } => {
                let mut ms = (t.as_millis() % (*total).max(1) as u128) as u32;
                for (p, d) in frames.iter() {
                    if ms < *d {
                        return Some(p.clone());
                    }
                    ms -= d;
                }
                frames.last().map(|f| f.0.clone())
            }
            Gif::Stream { path, w, h, fit, frames, cur, due } => {
                let now = Instant::now();
                if cur.is_some() && now < *due {
                    return cur.clone();
                }
                for _ in 0..2 {
                    if frames.is_none() {
                        *frames = gif_frames(path).ok().map(|f| Box::new(f) as Box<dyn Iterator<Item = _>>);
                    }
                    match frames.as_mut().and_then(|f| f.next()) {
                        Some(Ok(f)) => {
                            *due = now + Duration::from_millis(delay_ms(&f) as u64);
                            *cur = to_pixmap(fit_image(f.buffer(), *w, *h, *fit)).map(Arc::new);
                            return cur.clone();
                        }
                        _ => *frames = None, // loop
                    }
                }
                cur.clone()
            }
        }
    }
}

pub enum Source {
    Static(Option<Arc<Pixmap>>),
    Gif(Gif),
    Video(Video),
    Failed(String),
}

#[derive(Hash, PartialEq, Eq, Clone)]
struct Key(PathBuf, u32, u32, Fit);

/// Owns every media source used by the current theme; sources not used during a frame are dropped
/// (which also stops their ffmpeg process).
pub struct MediaCache {
    items: HashMap<Key, (Source, bool)>,
    pub ffmpeg: Option<PathBuf>,
    pub fps: u32,
    start: Instant,
}

impl MediaCache {
    pub fn new(ffmpeg: Option<PathBuf>) -> Self {
        Self { items: HashMap::new(), ffmpeg, fps: 30, start: Instant::now() }
    }

    pub fn begin_frame(&mut self) {
        for v in self.items.values_mut() {
            v.1 = false;
        }
    }
    pub fn end_frame(&mut self) {
        self.items.retain(|_, v| v.1);
    }

    /// Returns the current frame of a media file at the requested size.
    pub fn get(&mut self, path: &Path, w: u32, h: u32, fit: Fit) -> Result<Option<Arc<Pixmap>>, String> {
        let key = Key(path.to_path_buf(), w.max(1), h.max(1), fit);
        if !self.items.contains_key(&key) {
            let ps = path.to_string_lossy().to_string();
            let src = if !path.is_file() {
                Source::Failed(format!("arquivo não encontrado: {ps}"))
            } else if crate::theme::is_video(&ps) {
                match &self.ffmpeg {
                    None => Source::Failed("ffmpeg não encontrado (necessário para vídeo)".into()),
                    Some(ff) => match Video::open(ff, path, key.1, key.2, fit, self.fps.max(1)) {
                        Ok(v) => Source::Video(v),
                        Err(e) => Source::Failed(e),
                    },
                }
            } else if crate::theme::is_gif(&ps) {
                match Gif::open(path, key.1, key.2, fit) {
                    Ok(g) => Source::Gif(g),
                    Err(e) => Source::Failed(e),
                }
            } else {
                match image::open(path) {
                    Ok(img) => Source::Static(to_pixmap(fit_image(&img.to_rgba8(), key.1, key.2, fit)).map(Arc::new)),
                    Err(e) => Source::Failed(e.to_string()),
                }
            };
            self.items.insert(key.clone(), (src, true));
        }
        let t = self.start.elapsed();
        let e = self.items.get_mut(&key).unwrap();
        e.1 = true;
        match &mut e.0 {
            Source::Static(p) => Ok(p.clone()),
            Source::Gif(g) => Ok(g.frame(t)),
            Source::Video(v) => {
                let f = v.next();
                match &v.error {
                    Some(err) => Err(err.clone()),
                    None => Ok(f),
                }
            }
            Source::Failed(e) => Err(e.clone()),
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }
}
