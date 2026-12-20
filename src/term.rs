//! Minimal terminal handling: raw mode via `stty`, key decoding, sizing.

use std::fs::File;
use std::io::{self, Read};
use std::process::{Command, Stdio};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Char(char),
    Backspace,
    Enter,
    Tab,
    Escape,
    CtrlC,
    Unknown,
}

/// Puts the controlling terminal into raw, no-echo mode and restores it on
/// drop.
pub struct RawMode {
    saved: Option<String>,
}

fn stty(args: &[&str]) -> Option<String> {
    let tty = File::open("/dev/tty").ok()?;
    let output = Command::new("stty")
        .args(args)
        .stdin(Stdio::from(tty))
        .stderr(Stdio::null())
        .output()
        .ok()?;
    if output.status.success() {
        Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
    } else {
        None
    }
}

impl RawMode {
    pub fn enter() -> io::Result<RawMode> {
        let saved = stty(&["-g"])
            .ok_or_else(|| io::Error::new(io::ErrorKind::Other, "no controlling terminal"))?;
        stty(&["raw", "-echo"])
            .ok_or_else(|| io::Error::new(io::ErrorKind::Other, "cannot enable raw mode"))?;
        Ok(RawMode { saved: Some(saved) })
    }

    /// Restore the saved terminal settings. Safe to call more than once.
    pub fn restore(&mut self) {
        if let Some(saved) = self.saved.take() {
            stty(&[saved.as_str()]);
        }
    }
}

impl Drop for RawMode {
    fn drop(&mut self) {
        self.restore();
    }
}

/// Read a single keypress from `input`. EOF is reported as `Escape` so
/// callers cancel cleanly.
pub fn read_key(input: &mut impl Read) -> io::Result<Key> {
    let mut buf = [0u8; 1];
    let n = input.read(&mut buf)?;
    if n == 0 {
        return Ok(Key::Escape);
    }
    Ok(match buf[0] {
        3 => Key::CtrlC,
        13 | 10 => Key::Enter,
        127 | 8 => Key::Backspace,
        9 => Key::Tab,
        27 => Key::Escape,
        b if (32..127).contains(&b) => Key::Char(b as char),
        _ => Key::Unknown,
    })
}

/// Best-effort terminal width from `$COLUMNS`, clamped to a readable range.
pub fn terminal_width() -> usize {
    std::env::var("COLUMNS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .unwrap_or(100)
        .clamp(40, 140)
}
