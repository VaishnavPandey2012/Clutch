use crate::{Capabilities, Media, detection::GameSource};
use windows::{
    Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager,
    Win32::{
        Foundation::ERROR_NO_MORE_FILES,
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            WinRT::{RO_INIT_MULTITHREADED, RoInitialize, RoUninitialize},
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
    core::Owned,
};

pub const CAPABILITIES: Capabilities = Capabilities {
    foreground: true,
    media: "Windows media session",
    shortcuts: "RegisterHotKey",
};

pub struct Applications;

impl GameSource for Applications {
    fn visit(&mut self, mut visitor: impl FnMut(&str, Option<bool>)) -> Result<(), String> {
        process_names(&mut visitor).map_err(|e| format!("Windows process list unavailable: {e}"))
    }
}

fn process_names(visitor: &mut impl FnMut(&str, Option<bool>)) -> windows::core::Result<()> {
    let mut foreground = 0;
    // SAFETY: The HWND is borrowed for one call. A missing or stale HWND leaves focus unknown.
    unsafe {
        let window = GetForegroundWindow();
        if !window.is_invalid() {
            GetWindowThreadProcessId(window, Some(&mut foreground));
        }
    }
    // SAFETY: Toolhelp returns an owned snapshot released by Owned<HANDLE>. No game
    // process is opened. The initialized entry lives through each synchronous call.
    let snapshot = unsafe { Owned::new(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?) };
    let mut entry = PROCESSENTRY32W {
        dwSize: size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    unsafe { Process32FirstW(*snapshot, &mut entry)? };
    loop {
        let name = entry
            .szExeFile
            .split(|&c| c == 0)
            .next()
            .unwrap_or_default();
        if let Ok(name) = String::from_utf16(name) {
            visitor(
                &name,
                (foreground != 0).then_some(entry.th32ProcessID == foreground),
            );
        }
        // SAFETY: Same owned snapshot and valid entry as for Process32FirstW.
        if let Err(e) = unsafe { Process32NextW(*snapshot, &mut entry) } {
            return if e.code() == ERROR_NO_MORE_FILES.to_hresult() {
                Ok(())
            } else {
                Err(e)
            };
        }
    }
}

/// Dispatch a command to the session selected by Windows, if the player supports it.
pub fn media(action: Media) -> Result<(), String> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            // SAFETY: Constructed only after RoInitialize succeeds, dropped on this thread.
            unsafe { RoUninitialize() };
        }
    }
    // SAFETY: Initialize the worker's MTA before requesting WinRT objects. The guard
    // outlives the manager/session and balances initialization on every return path.
    unsafe { RoInitialize(RO_INIT_MULTITHREADED) }.map_err(|e| e.to_string())?;
    let _apartment = Apartment;
    let manager = Manager::RequestAsync()
        .and_then(|request| request.join())
        .map_err(|e| format!("Windows media sessions unavailable: {e}"))?;
    let session = manager
        .GetCurrentSession()
        .map_err(|_| "Play audio in a compatible media app first.")?;
    let accepted = match action {
        Media::PlayPause => session.TryTogglePlayPauseAsync(),
        Media::Previous => session.TrySkipPreviousAsync(),
        Media::Next => session.TrySkipNextAsync(),
    }
    .and_then(|request| request.join())
    .map_err(|e| e.to_string())?;
    if !accepted {
        return Err("The active player declined this command.".into());
    }
    Ok(())
}
