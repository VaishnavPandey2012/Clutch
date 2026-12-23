# Clutch

**Lock In. Play Better.** A local gaming companion built in Rust for Windows and macOS.

[Windows x64 installer](https://github.com/VaishnavPandey2012/Clutch/releases/download/v0.1.0/Clutch-0.1.0-x64-Setup.exe) · [Release and SHA-256](https://github.com/VaishnavPandey2012/Clutch/releases/tag/v0.1.0) · [Architecture and verification](docs/engineering.md)

This is an unsigned **0.1.0 preview**. The [native CI run](https://github.com/VaishnavPandey2012/Clutch/actions/runs/51370962727) passed on Windows, macOS and Linux. Windows verified install, upgrade and removal. Live game testing on Windows and macOS remains open. Windows may display an unknown publisher warning. Check the SHA-256 against the release before installing.

![Clutch overview on a Linux test desktop](docs/overview.png)

The app requires an OpenGL-capable graphics driver. If Windows reports a missing VCRUNTIME140.dll, use the [official Microsoft Visual C++ x64 redistributable](https://aka.ms/vs/17/release/vc_redist.x64.exe).

## Play without interruptions

1. Install for your own Windows account and open Clutch. There is no sign-in. Keep it running while you play.
2. In **Games**, check your game's executable name or add a custom rule. You can turn detection off and use **Start session** instead. Automatic Lock In is opt-in per title.
3. In **Settings → Hide Mode**, choose CPU load, memory load, used RAM or CPU clock speed. Pick a corner, adjust text size and background opacity, and choose one row or a vertical stack. Review the live preview.
4. Press **Alt+P** to minimize the dashboard and show only the chosen readings. The strip passes clicks through. Press it again to remove the strip and keep playing. Restore Clutch from the taskbar or Dock to change preferences. If a key is unavailable, use the dashboard button.
5. **Lock In** tracks focus time, hides Clutch's media controls and silences its tips. Set a time limit or stop manually. Ending a session restores the preferred widgets. Lock In leaves system audio, power and notifications alone.
6. **Sessions** shows completed sessions and focus time. **Settings → Privacy and storage** exports completed sessions to JSON or clears history. Uninstalling preserves local data.

| Action | Windows | macOS |
|---|---|---|
| Interactive overlay | Alt+Shift+Space | Control+Option+Shift+Space |
| Hide Mode | Alt+P | Control+Option+P |
| Lock In | Alt+L | Control+Option+L |
| Play or pause | Alt+M | Control+Option+M |
| Close an interactive overlay | Escape | Escape |

Remap shortcuts in Settings or leave a binding empty to disable it. The interactive overlay has playback controls, a drag handle and a pin button for Hide Mode. Use windowed or borderless games. Exclusive fullscreen, some anti-cheat configurations, multiple monitors and changes in display scale need device testing.

## Build and run

Use current stable Rust, Git and an OpenGL-capable desktop. Run from the repository root.

- **Windows 10/11 x64** — install Visual Studio 2022 Build Tools with Desktop development with C++ and the Windows SDK. Run `cargo run --locked -p clutch`. For the installer, also install Python 3 and NSIS 3.13 and put makensis on PATH.

```powershell
cargo build --release --locked -p clutch
python packaging/notices.py x86_64-pc-windows-msvc
makensis /V2 /WX packaging/windows/clutch.nsi
Get-FileHash target/Clutch-0.1.0-x64-Setup.exe -Algorithm SHA256
```

- **macOS** — install Xcode Command Line Tools. Run `cargo run --locked -p clutch` or `./packaging/macos/bundle.sh` followed by `open target/Clutch.app`. The bundle is ad hoc signed for local testing. Playback may request Automation access for an already running Spotify or Music app.
- **Linux development** — use X11 and Mesa or a vendor OpenGL driver. Run `cargo run --locked -p clutch`. Media control uses gdbus and an MPRIS player.

## Quality checks

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

The Windows install, upgrade and uninstall smoke test in `packaging/windows/test-install.ps1` is for a clean, disposable Windows account. See [engineering notes](docs/engineering.md) for scope, data storage and remaining verification.
