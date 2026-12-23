use crate::{Capabilities, Media, detection::GameSource};
use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;
use std::process::Command;

pub const CAPABILITIES: Capabilities = Capabilities {
    foreground: true,
    media: "Spotify or Music via Apple Events",
    shortcuts: "macOS global hotkeys",
};

pub struct Applications;

impl GameSource for Applications {
    fn visit(&mut self, mut visitor: impl FnMut(&str, Option<bool>)) -> Result<(), String> {
        // The main run loop updates NSWorkspace. This worker needs its own autorelease pool.
        autoreleasepool(|_| {
            let workspace = NSWorkspace::sharedWorkspace();
            let front = workspace
                .frontmostApplication()
                .map(|app| app.processIdentifier());
            let apps = workspace.runningApplications();
            for index in 0..apps.count() {
                let app = apps.objectAtIndex(index);
                if let Some(name) = app.executableURL().and_then(|url| url.lastPathComponent()) {
                    visitor(
                        &name.to_string(),
                        front.map(|pid| app.processIdentifier() == pid),
                    );
                }
            }
        });
        Ok(())
    }
}

/// Apple Events may require Automation permission. Never launch a player implicitly.
pub fn media(action: Media) -> Result<(), String> {
    let verb = match action {
        Media::PlayPause => "playpause",
        Media::Previous => "previous track",
        Media::Next => "next track",
    };
    // Use only an installed, running player's dictionary when compiling the script.
    let player = autoreleasepool(|_| {
        let apps = NSWorkspace::sharedWorkspace().runningApplications();
        let mut music = false;
        for index in 0..apps.count() {
            let id = apps
                .objectAtIndex(index)
                .bundleIdentifier()
                .map(|id| id.to_string());
            match id.as_deref() {
                Some("com.spotify.client") => return Some("com.spotify.client"),
                Some("com.apple.Music") => music = true,
                _ => {}
            }
        }
        music.then_some("com.apple.Music")
    })
    .ok_or("Open Spotify or Music first.")?;
    // The script contains only constants selected above, never user text.
    let script = format!(
        r#"tell application id "{player}"
        if it is not running then error "No active player"
        {verb}
    end tell"#
    );
    let result = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        return Err("Check your player and macOS Automation permission.".into());
    }
    Ok(())
}
