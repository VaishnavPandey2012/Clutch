# Architecture decision 001 · local desktop preview

## Decisions and evidence

- Use a stable Rust workspace. The desktop owns views and dispatches typed events. The core has no windowing or OS integration dependencies. The platform crate owns detection, shortcuts, media and metrics. The executable includes its fonts and original artwork.
- Use eframe/egui with Glow and winit. This choice lets the prototype use [native viewport options](https://docs.rs/egui/0.38.1/egui/struct.ViewportBuilder.html) for transparency, topmost placement, mouse pass-through and inactive creation together. Linux testing confirmed two independent overlay modes. Xfwm initially focused the performance window. Using the X11 notification window type fixed that test. Evaluate Iced again if accessibility, font coverage or resource measurements fall short. No embedded browser.
- The interactive overlay accepts input on request. Hide Mode creates a small non-activating viewport with mouse hit testing disabled. Its only content is selected metrics, with fixed dimensions to avoid movement. The dashboard minimizes and its layout is skipped while minimized. Hide Mode closes without bringing the dashboard forward. No game injection, rendering hooks, recording or game memory access.
- A bounded work queue keeps OS sampling off the UI thread. Samples normally arrive every three seconds. The last 60 are kept in memory. CPU clock measurement is opt-in and reports the mean of nonzero OS readings. Hardware support and refresh rates vary. CPU and memory are system-wide. No FPS, GPU or temperature estimates are synthesized. Another worker handles media requests.
- Exact executable matching supports custom names and a built-in catalog. Multiple entries for one game cover alternate executables. Foreground information helps choose between games. Background process time counts toward a session. Manual tracking takes priority. A stopped detected game stays suppressed until it changes or goes away.
- The engine uses monotonic elapsed time, skips gaps over 30 seconds and stores Unix start timestamps. Activity bars attribute a session to its local start date. SQLite transactions and a single-instance file lock protect current and completed records. Versioned settings use defaults for absent fields. An interrupted session ends at its last saved checkpoint, normally within 15 seconds of active use. Restoring Lock In discards temporary UI overrides, so edited preferences survive.
- NSIS provides per-user setup, optional shortcuts and uninstall registration with no admin requirement. WiX/MSI and store distribution can be evaluated for managed deployment. The project has no updater or service.

## Platform and privacy notes

| Function | Windows | macOS | Development host |
|---|---|---|---|
| Detection | [Tool Help process list](https://learn.microsoft.com/windows/win32/toolhelp/taking-a-snapshot-and-viewing-processes), foreground PID | [NSWorkspace running applications](https://developer.apple.com/documentation/appkit/nsworkspace/runningapplications) | Linux process names |
| Playback | [System media sessions](https://learn.microsoft.com/uwp/api/windows.media.control.globalsystemmediatransportcontrolssessionmanager) | Apple Events to Spotify or Music | MPRIS via gdbus |
| Global keys | [RegisterHotKey](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-registerhotkey) | global-hotkey macOS backend | X11 |
| Sensors | [sysinfo](https://docs.rs/sysinfo/0.40.5/sysinfo/struct.System.html) | sysinfo | sysinfo |

Registration errors appear in Settings. Playback depends on an active controllable player and OS permissions. The app scans local process names when detection is enabled. No raw key log, process inventory, microphone data, screen capture, accounts, network sync or telemetry is stored or sent. Do not treat executable names as proof of a game's identity.

The data folder shown in Settings contains the unencrypted SQLite database and its lock file. Keep it under your OS account's protection. Saved data includes preferences, custom game names and executables, session timing, focus totals and recovery markers. History remains until cleared. JSON exports are independent copies. To remove all data, close Clutch and remove its data folder after backing up anything needed. Avoid posting exports with bug reports.

## Verification and release gates

The [release CI run](https://github.com/VaishnavPandey2012/Clutch/actions/runs/51370962727) built the distributed installer on Windows x64 with MSVC and NSIS. Installation, upgrade and uninstall passed. Tests passed on Windows (18), macOS (17) and Linux (18). The live process test is specific to Windows and Linux. The macOS app was bundled and ad hoc signed.

A separate cross-build using Rust 1.100.1 on Linux used the x86_64-pc-windows-gnullvm target, LLVM-MinGW and NSIS 3.13. The setup bootstrapper is 32-bit NSIS and installs the x64 GUI executable on compatible x64 Windows machines. The binary, license and notices were extracted and compared byte for byte with the inputs. No signing key was supplied.

Linux checks covered formatting, Clippy, workspace tests, launching the native app, a manual session with Lock In, process-driven start and stop, a recap and both overlays. A separate X11 test window kept keyboard focus before, during and after Hide Mode and received clicks through the strip. Tests exercised default and customized readings and positions. Linux checks cannot certify Windows or macOS window behavior.

Before distribution outside the test group:

1. Keep the native build matrix and Windows install test green. Launch on Windows 10/11 and Apple Silicon, then Intel macOS. Confirm shortcut conflicts, denied Automation access and missing players are recoverable.
2. Try an actual windowed and borderless game. Check keyboard focus, click-through, minimize/restore, Escape, Alt-Tab, multiple monitors, display scale and suspend. Check OS screen readers, controller navigation and keyboard-only operation. Test integrated and discrete GPUs. Expect exclusive fullscreen to need a fallback.
3. Measure idle and active CPU, GPU use, working set, startup and overlay latency on representative hardware. The build machine is unsuitable for product performance claims. Audit dependencies and third-party notices before shipping. Obtain a Windows signing identity, macOS Developer ID and notarization, and review naming and privacy terms.

## Roadmap

Prioritize native compatibility, per-monitor placement, tray/menu-bar fallback, onboarding and accessibility. Then add per-game layouts, archival controls and supported sensors. Audio mixing, OS-level focus changes and automation need consent, ownership checks and crash-safe restoration first. Online accounts, social features, capture, billing, a public website and public launch remain outside this local preview.
