# QuickRelay

QuickRelay is a local-first Windows 10/11 desktop utility for sending custom in-game chat messages with a controller or keyboard. It runs in the system tray while you play, displays an optional preview of your directional choices, and types messages through standard OS keyboard input when your target game is focused.

## How It Works

1. Create presets with two 4x4 directional grids (16 Primary slots + 16 Secondary slots = 32 messages per preset).
2. Configure controller buttons (XInput / WinMM) or keyboard triggers and map your game's Public, Team, and Party chat keys.
3. During a match, press a first direction to open the category preview, then press a second direction to send the message.

QuickRelay only sends input when the configured target executable (for example, `RocketLeague.exe`) is the active foreground window. It never reads or writes game memory, modifies game files, or injects DLLs.

## Features

- **Two-Stage Directional Grids:** Primary and Secondary 4x4 message grids with PlayStation-style D-Pad icons, per-slot enable toggles, and channel overrides (`Inherit`, `Public`, `Team`, `Party`).
- **Preset Management:** Unlimited local presets, drag-and-drop reordering, duplication, shared recall shortcuts, JSON import/export, and printable reference sheets. **Copy as Share Code** puts a preset on the clipboard in the same validated format as an export, and **Import from Clipboard** reads one back.
- **Controller & Keyboard Engine:** XInput polling, WinMM joystick fallback, keyboard bindings (including F13–F24 for rebound pads), a Listen/Clear/Cancel input recorder, and `Single`, `Double`, `Triple`, and `Hold` press modes.
- **Single-Button Menu Mode:** A direction with only one trigger repeats, so one button press opens the category and the next picks a message. The Controls page marks those bindings `REPEATS OK` and switches the behavior off as soon as you add a second trigger for the same direction.
- **Keyboard Trigger Scope:** Keyboard triggers fire only while the target game is focused by default. You can also allow them while the QuickRelay window is focused, or in every app.
- **Four Click-Through Overlays:** Application Status (with configurable kickoff/countdown warning ring pulse), Quick Chat Preview (hidden until a quick-chat direction is pressed), Session Score Counter, and Match Clock. Supports Lock/Unlock dragging with a live 12x8 alignment grid, 16 px screen-edge/overlay snap guides, per-overlay opacity, and an **Only show overlays while in-game** mode.
- **Session History:** Every committed `+`/`-` adjustment is recorded with matches played, wins, losses, net score, and best and current streaks, plus CSV export through a save dialog.
- **Slot Templates:** Insert live tokens anywhere in a slot and they expand when the message is sent without leaving empty placeholders:

  | Token | Meaning | Fallback |
  | :--- | :--- | :--- |
  | `{time}` | Match clock if live, else wall clock (`HH:MM`) | Wall clock |
  | `{score}` | Your goals (or manual session counter) | Session counter |
  | `{clock}` | Match clock (`M:SS`) | `--:--` |
  | `{channel}` | Active chat channel (`All` / `Team` / `Party`) | Active channel |
  | `{preset}` | Active preset name | Active preset |
  | `{match}` | Combined score (`2-1`) | `--` |
  | `{opponent_score}` | Opponent goals | `-` |
  | `{score_diff}` | Signed goal difference (`+2`, `0`, `-1`) | `-` |
  | `{result}` | `leading`/`trailing`/`tied` while clock > 0, else `won`/`lost`/`drawn` | `-` |
- **Automatic score and match clock:** Point QuickRelay at your scoreboard strip in Options and it reads the digits off the screen, so `{score}` becomes your goals this match and `{time}` becomes the match clock (`{clock}` and `{match}` cover the same ground). Selecting the region works like a screenshot tool: press "Select region", drag a box around the blue score, clock and orange score, and you are done — no coordinates to type. Reading is pure screen pixels — the game's process and memory are never touched. "Test this region" and "Save what it sees as PNG" check that the digits are being read.
- **Hold Hint:** While a Hold binding is being held, the preview overlay shows a progress bar instead of leaving you to guess how long is needed.
- **Panic Key:** One key (for example `F12`) instantly hides the window, pauses QuickRelay, and hides the overlays. The key is kept away from the game while pressed. Pausing this way is temporary; it is not written to disk, so restarting the app does not leave it silently off.
- **Loopback Warning:** Optional open-microphone detection that pulses **ON AIR** on the status overlay while audio is leaving your default output device, for push-to-talk players whose mic picks up game sound.
- **Startup & Single Instance:** An optional Start with Windows toggle backed by the real `HKCU\...\Run` entry, the window minimized-to-tray option, and single-instance behavior so a second launch focuses the running copy instead of starting another input poller. Drop a file named `portable.flag` next to the executable to keep all data in a `data` folder beside it.
- **Theme Studio:** 8 built-in presets, custom HSV color pickers for Accent/Canvas/Panel/Text, corner and surface styles, and custom image or `.mp4`/`.webm` video wallpapers.
- **Sound Effects & Backups:** Built-in multi-harmonic audio cues with custom `.mp3`/`.wav`/`.ogg` uploads per event, plus automatic timestamped backups on every save with pre-restore snapshots. Windows plays the built-in cues directly, so they still work while the main window is minimized to the tray. Custom sound files play from the window and need it to be open.

## Prerequisites (From-Scratch Build)

- Windows 10 or Windows 11 (x64)
- [Rust & Cargo](https://rustup.rs/) (stable MSVC toolchain)
- [Node.js](https://nodejs.org/) (v20+ recommended) and `npm`
- Microsoft Edge WebView2 Runtime (pre-installed on Windows 11 and most Windows 10 systems)

## Setup & Commands

Clone the repository and install frontend dependencies:

```powershell
git clone https://github.com/DeanoKl/QuickRelay
cd QuickRelay
npm install
```
Run in development mode:

```powershell
npm run tauri dev
```

The dev window loads the UI from Vite, so start it this way rather than double-clicking the `debug` executable. Running `quickrelay.exe` from `target\debug` alone shows a "can't reach this page" error unless a Vite dev server is already running.

Run unit tests (frontend + Rust):

```powershell
npm test
cd src-tauri
cargo test
cargo clippy --all-targets -- -D warnings
```

CI runs the same checks on every push and pull request: `.github/workflows/ci.yml` builds the frontend, runs the frontend tests, runs clippy, the Rust tests (including property tests with `proptest`), and a release build.

Build the release executable and installers (one command):

```powershell
npm run tauri build
```

This takes a few minutes on a first build. Outputs:

| File | Use |
| --- | --- |
| `src-tauri\target\release\quickrelay.exe` | Standalone portable executable. Run it directly, no install. |
| `src-tauri\target\release\bundle\nsis\QuickRelay_0.1.0_x64-setup.exe` | Installer (recommended for yourself or sharing). |
| `src-tauri\target\release\bundle\msi\QuickRelay_0.1.0_x64_en-US.msi` | MSI installer for managed deployments. |

The installers need no admin rights and install for the current user. If you only want to use the app yourself, the standalone `quickrelay.exe` is enough.

Just want to build the UI (no desktop app)? `npm run build` writes it to `dist\`.

**Portable mode:** put an empty file named `portable.flag` next to `quickrelay.exe` to keep all presets and settings in a `data\` folder beside it instead of `%APPDATA%`, so you can run it from a USB stick.

## Contributors

- [Checkontator](https://github.com/Checkontator)

## Disclaimers
- **Non-Affiliation:** QuickRelay is an independent open-source project. It is not affiliated with, endorsed by, or associated with Psyonix, Epic Games, Rocket League, Sony Interactive Entertainment, PlayStation, Microsoft, or Xbox.
- **Game Policies & Input Boundaries:** QuickRelay uses standard Windows `SendInput` OS keyboard events and foreground window checks only. Users are responsible for ensuring their use complies with the rules and terms of service of any game they play.
- **Warranty Disclaimer:** This software is provided "AS IS" without warranty of any kind, under the terms of the [Apache License 2.0](LICENSE).
