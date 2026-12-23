//! Linux development adapter. Exposes MPRIS commands when gdbus is installed.
use crate::{Capabilities, Media, detection::GameSource};
use std::{fs, process::Command};

pub const CAPABILITIES: Capabilities = Capabilities {
    foreground: false,
    media: "MPRIS via gdbus",
    shortcuts: "X11",
};

pub struct Applications;

impl GameSource for Applications {
    fn visit(&mut self, mut visitor: impl FnMut(&str, Option<bool>)) -> Result<(), String> {
        let entries = fs::read_dir("/proc").map_err(|e| e.to_string())?;
        for process in entries.flatten() {
            if !process
                .file_name()
                .as_encoded_bytes()
                .iter()
                .all(u8::is_ascii_digit)
            {
                continue;
            }
            if let Ok(path) = fs::read_link(process.path().join("exe"))
                && let Some(file) = path.file_name().and_then(|file| file.to_str())
            {
                visitor(file, None);
            }
        }
        Ok(())
    }
}

fn call(destination: &str, object: &str, method: &str) -> Result<String, String> {
    let output = Command::new("gdbus")
        .args([
            "call",
            "--session",
            "--timeout",
            "2",
            "--dest",
            destination,
            "--object-path",
            object,
            "--method",
            method,
        ])
        .output()
        .map_err(|e| format!("Cannot start gdbus: {e}"))?;
    if !output.status.success() {
        return Err("The session bus or player is unavailable.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// Control the first advertised MPRIS player on the desktop session bus.
pub fn media(action: Media) -> Result<(), String> {
    let names = call(
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus.ListNames",
    )?;
    let player = names
        .split('\'')
        .find(|s| s.starts_with("org.mpris.MediaPlayer2."))
        .ok_or("Open an MPRIS player first.")?;
    let method = match action {
        Media::Previous => "org.mpris.MediaPlayer2.Player.Previous",
        Media::PlayPause => "org.mpris.MediaPlayer2.Player.PlayPause",
        Media::Next => "org.mpris.MediaPlayer2.Player.Next",
    };
    call(player, "/org/mpris/MediaPlayer2", method).map(|_| ())
}
