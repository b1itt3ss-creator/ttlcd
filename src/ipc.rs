//! Single-instance control channel on 127.0.0.1 (line based):
//!   ping | show | quit | suspend | resume | reload
//! The instance that owns the panel listens; a newly started instance talks to it first.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

pub const PORT: u16 = 47819;

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Show,
    Quit,
    Suspend,
    Resume,
    Reload,
}

/// Start listening; returns None if another instance already owns the port.
/// `gui` tells clients whether "show" can be honoured.
pub fn listen(gui_flag: std::sync::Arc<std::sync::atomic::AtomicBool>) -> Option<Receiver<(Msg, Sender<String>)>> {
    let l = TcpListener::bind(("127.0.0.1", PORT)).ok()?;
    let (tx, rx) = channel();
    std::thread::Builder::new()
        .name("ttlcd-ipc".into())
        .spawn(move || {
            for s in l.incoming().flatten() {
                let _ = s.set_read_timeout(Some(Duration::from_secs(2)));
                let mut line = String::new();
                let mut r = BufReader::new(s.try_clone().unwrap());
                if r.read_line(&mut line).is_err() {
                    continue;
                }
                let msg = match line.trim() {
                    "ping" => None,
                    "show" => Some(Msg::Show),
                    "quit" => Some(Msg::Quit),
                    "suspend" => Some(Msg::Suspend),
                    "resume" => Some(Msg::Resume),
                    "reload" => Some(Msg::Reload),
                    _ => {
                        let _ = (&s).write_all(b"err\n");
                        continue;
                    }
                };
                let gui = gui_flag.load(std::sync::atomic::Ordering::Relaxed);
                let reply = match msg {
                    None => if gui { "gui" } else { "headless" }.to_string(),
                    Some(Msg::Show) if !gui => "headless".to_string(),
                    Some(m) => {
                        let (rtx, rrx) = channel();
                        if tx.send((m, rtx)).is_err() {
                            break;
                        }
                        rrx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| "ok".into())
                    }
                };
                let _ = (&s).write_all(format!("{reply}\n").as_bytes());
            }
        })
        .ok()?;
    Some(rx)
}

/// Send a command to the running instance; returns its reply (None = no instance).
pub fn send(cmd: &str) -> Option<String> {
    let mut s = TcpStream::connect_timeout(&([127, 0, 0, 1], PORT).into(), Duration::from_millis(300)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(6))).ok()?;
    s.write_all(format!("{cmd}\n").as_bytes()).ok()?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line).ok()?;
    Some(line.trim().to_string())
}

/// Ask a running instance to release the panel and wait until it is gone.
pub fn take_over() {
    if send("quit").is_some() {
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if send("ping").is_none() {
                break;
            }
        }
    }
}
