# Infinix GTBOOK ControlCenter — Rebuilt

A from-scratch rewrite of the Infinix GTBOOK **ControlCenter** in Rust, styled after ASUS Armoury Crate.
It talks to the same hardware as the factory app (embedded controller, keyboard RGB over USB HID, rear light bar over serial)
and adds features the original never had: scenario profiles, a game library, display color modes and a battery monitor.

> Unofficial project, not affiliated with or endorsed by Infinix. Use at your own risk.

**[Download the latest installer](https://github.com/madsuf20/Infinix-GTBOOK-ControlCenter-Rebuilt/releases/latest)**

![System Mode](docs/screenshots/system-mode.png)

## Features

### System Mode
Live hardware monitor (GPU and CPU frequency, usage, memory, temperatures, power; CPU/GPU fan speed; storage and RAM)
and one-click **operating modes**: Office, Performance and Gaming.

### Light Mode — Keyboard Zone
- Effects: Always On, Breath, Clock, Rainbow, Wave, **Zone Wave**, Flow, Strobe
- Per-zone colors (4 zones) for Always On, Breath and Zone Wave
- Zone Wave: each zone's color flows across the keyboard, as a continuous cycle or a Wave-style cycle
- Speed, brightness, color picker with recent colors, saved lighting profiles

![Light Mode – Keyboard Zone](docs/screenshots/light-keyboard.png)

### Light Mode — Back Zone (rear light bar)
Always On, Breath, Music (with a live VU-meter preview that follows your audio), Game, Clock and Rainbow.

![Light Mode – Back Zone](docs/screenshots/light-backzone.png)

### Custom Profile (scenario profiles)
- Link a profile to any apps or games; it turns on while one of them runs and reverts when they all close
- Per profile: Win key lock, operating mode **on battery** and **plugged in**, lighting profile, keyboard brightness, display color mode
- **Save** or **Apply & Save**
- Power-source automation: switch mode and dim or turn off the lights when the charger is unplugged

![Custom Profile](docs/screenshots/custom-profile.png)

### Game Library
- Finds Steam and Epic games automatically; add any other `.exe` manually
- Category filter, sort by recently played or name, search, favorites
- Hover a card to **Play** or pick a scenario profile for that game

![Game Library](docs/screenshots/game-library.png)

### Display Settings
Screen color modes applied through the display gamma ramp: Default, Racing, Scenery, RTS/RPG, FPS, Cinema, Eyecare and Vivid.
A preset is re-applied automatically if Windows resets the colors (for example after sleep).

![Display Settings](docs/screenshots/display-settings.png)

### System Setting
Disable Windows key, Fan Max, USB charging in off mode, auto start, language (English / Indonesian),
a **battery monitor** (status, power draw, time remaining, capacity vs. design capacity, health, voltage, level history)
and a **wallpaper** picker for the Windows desktop.

![System Setting](docs/screenshots/system-setting.png)

## Install

1. Download `ControlCenter-<version>-setup.exe` from [Releases](https://github.com/madsuf20/Infinix-GTBOOK-ControlCenter-Rebuilt/releases).
2. Run it. It needs administrator rights because the app talks to the embedded controller.
3. If the factory ControlCenter is still installed, the installer offers to uninstall it so the two apps don't fight over the hardware.
   Your old colors and modes are imported on first launch.

The installer isn't code-signed, so Windows SmartScreen may warn you; choose **More info → Run anyway**.

Tested on the Infinix GTBOOK (GL613, i5-12450H, RTX 3050) with Windows 11. Other models may not work.

## Build from source

Requirements: [rustup](https://rustup.rs) (the repo pins the `stable-x86_64-pc-windows-gnu` toolchain) and
[MSYS2](https://www.msys2.org) with `mingw-w64-x86_64-gcc`. For the installer you also need `mingw-w64-x86_64-nsis`.
The linker path is set in `.cargo/config.toml` (`C:/msys64/mingw64/bin/gcc.exe`).

```powershell
.\build.ps1             # tests + release build -> target\release\ControlCenter.exe
.\build-installer.ps1   # release build + NSIS installer -> dist\ControlCenter-<version>-setup.exe
```

## Project layout

| Path | What it does |
|------|--------------|
| `src/app.rs` | The whole UI (egui / eframe) |
| `src/ec.rs`, `src/worker.rs`, `src/hub.rs` | Embedded controller access and the hardware worker threads |
| `src/protocol.rs`, `src/device.rs`, `src/engine.rs` | Keyboard RGB protocol, HID device and effect engine |
| `src/backlight.rs`, `src/audio.rs` | Rear light bar (serial) and audio capture for the music mode |
| `src/automation.rs` | Scenario profiles, power-source rules, Steam / Epic scanning |
| `src/display.rs`, `src/battery.rs`, `src/wallpaper.rs` | Display color modes, battery IOCTLs, wallpaper |
| `installer/installer.nsi` | NSIS installer script |
