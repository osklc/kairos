<div align="right">

[English](README.md) | [Türkçe](README.tr.md)

</div>

<div align="center">

<img src="docs/screenshots/hero.jpeg" alt="Kairos: Screen Time Tracker" width="800"/>

# Kairos: Screen Time Tracker

**Know where your time goes. Take it back.**

[![GitHub Release](https://img.shields.io/github/v/release/osklc/kairos?include_prereleases&style=flat-square&color=blue)](https://github.com/osklc/kairos/releases)
[![Platform](https://img.shields.io/badge/platform-Windows%20%7C%20macOS%20%7C%20Linux-0078D4?style=flat-square)](https://github.com/osklc/kairos/releases)
[![Built with Tauri](https://img.shields.io/badge/built%20with-Tauri%202-FFC131?style=flat-square&logo=tauri)](https://tauri.app)
[![Rust](https://img.shields.io/badge/backend-Rust-CE422B?style=flat-square&logo=rust)](https://www.rust-lang.org)
[![License: GPL v3](https://img.shields.io/badge/license-GPL%20v3-green?style=flat-square)](LICENSE)

[⬇ Download: Windows | macOS | Linux](https://github.com/osklc/kairos/releases/latest)&nbsp;&nbsp;·&nbsp;&nbsp;[Releases](https://github.com/osklc/kairos/releases)&nbsp;&nbsp;·&nbsp;&nbsp;[Report Bug](https://github.com/osklc/kairos/issues)

</div>

---

## Contents

- [What is Kairos?](#what-is-kairos)
- [✨ Features](#-features)
- [⚙️ Installation](#-installation)
- [🛠️ Configuration](#-configuration)
- [💻 Development](#-development)
- [🏗️ Architecture](#-architecture)
- [🤝 Contributing](#-contributing)
- [📄 License](#-license)

---

## What is Kairos?

Kairos is a **lightweight, privacy-first screen time tracker** for Windows, macOS, and Linux that runs silently in your system tray and shows you exactly where your attention went throughout the day — broken down by app, website, and category.

Unlike cloud-based alternatives, **all screen time, task, and usage data stays on your machine** in a local SQLite database with no subscriptions or accounts. Kairos also goes beyond simple time tracking by integrating a **Pomodoro timer**, **ambient focus sounds**, a **to-do list**, **weekly/monthly reports**, **CSV/JSON data export**, and a **live electricity usage monitor** so you can see both the productivity and energy impact of your screen time.

> [!NOTE]
> **Privacy & Network Usage:** Your activity history, window titles, tasks, and settings never leave your device. Kairos only makes network requests for two optional/maintenance purposes: checking GitHub Releases for app updates (`tauri-plugin-updater`) and sending anonymous crash diagnostics (Sentry) to help fix bugs.

---

## ✨ Features

| Feature | Description |
|---|---|
| 🪟 **Automatic App Tracking** | Silently detects your active window every second — no manual input required |
| 🧠 **Smart Classification** | Automatically categorises apps as Productive, Neutral, or Distracting |
| 🌐 **Browser-Level Granularity** | Distinguishes `Chrome (GitHub)` from `Chrome (YouTube)` |
| ⚡ **Live Electricity Monitor** | Real-time system watt draw from GPU/CPU sensors or battery telemetry |
| 📊 **Daily, Weekly & Monthly Reports** | Screen time bar charts, energy consumption charts, category breakdowns, and historical summaries |
| 📤 **Data Export (CSV / JSON)** | Export and back up your local usage data anytime |
| 🍅 **Pomodoro Timer** | Built-in focus timer with animated ring, configurable intervals, audio cues, and break tracking |
| 🎵 **Focus Sounds** | Ambient soundscapes (rain, forest, white noise) with a live audio visualiser |
| ✅ **To-Do List** | Persistent task list that lives alongside your stats |
| 🎨 **7 Themes** | Hegemon Classic, Black, Midnight, Nord, Cyberpunk, Rose Pine, Forest |
| 🌍 **Bilingual** | Full English and Turkish interface |
| 🔄 **Auto-Update** | Built-in update notifications and one-click upgrades via GitHub Releases |
| 🚀 **Runs on Startup** | Optional autostart — always tracking, always in the background |
| 🔒 **Local-First Storage** | All usage data stored locally in SQLite — no accounts, no cloud sync |

---

## ⚙️ Installation

Download the latest installer for your operating system from the [Releases](https://github.com/osklc/kairos/releases/latest) page.

### 🪟 Windows

1. Download `Kairos_x.x.x_x64_en-US.msi` (or the `.exe` setup).
2. Run the installer.
3. Kairos starts tracking immediately and appears in your system tray.

> [!NOTE]
> **Windows Security:** Since Kairos is an independent open-source project and is not signed with a paid certificate, Windows SmartScreen may show a warning. Click **More info** → **Run anyway** to proceed.

### 🍎 macOS

1. Download `Kairos_x.x.x_aarch64.dmg` (Apple Silicon) or `Kairos_x.x.x_x64.dmg` (Intel).
2. Open the `.dmg` file and drag **Kairos** to your **Applications** folder.
3. On first launch, right-click (or Control-click) **Kairos** and select **Open** to bypass the "unidentified developer" warning.

> [!NOTE]
> **macOS Permissions:** Active window detection may require **Accessibility** and/or **Screen Recording** permissions in *System Settings → Privacy & Security*.

### 🐧 Linux

- **DEB Package (Debian / Ubuntu):**
  1. Download `kairos_x.x.x_amd64.deb`.
  2. Install using `apt`:
     ```bash
     sudo apt install ./kairos_*.deb
     ```
- **AppImage:**
  1. Download `Kairos_x.x.x_amd64.AppImage`.
  2. Make it executable and run:
     ```bash
     chmod +x Kairos_*.AppImage
     ./Kairos_*.AppImage
     ```

> [!NOTE]
> **Linux Display Server:** Active window title detection works best under **X11**. On **Wayland**, window title access may be restricted depending on your desktop compositor.

---

## 🛠️ Configuration

All local data and settings are stored in your platform's application data directory (`tracker.db` — SQLite database containing sessions, categories, tasks, and preferences):

| Platform | Data Directory |
|---|---|
| **Windows** | `%APPDATA%\com.osklc.kairos\` |
| **macOS** | `~/Library/Application Support/com.osklc.kairos/` |
| **Linux** | `~/.local/share/com.osklc.kairos/` |

You can manage everything from the **Settings** page inside the app:

| Setting | Description |
|---|---|
| **Theme** | Choose from 7 built-in themes |
| **Language** | English / Turkish |
| **Launch on Startup** | Register Kairos to start automatically on login via `tauri-plugin-autostart` |
| **Updates** | Check for new versions and install updates directly from the app |
| **Data Export** | Export your recorded screen time data to CSV or JSON |
| **Disable Category Prompts** | Suppress the "New App Detected" modal |
| **Categorise Apps** | Manually override the category of any tracked application |

### Hardware Note: AMD GPU Power Reading (Windows)

Kairos reads AMD GPU power draw via the **ADL2** interface (`atiadlxx.dll`), which ships with AMD Radeon Software. If Radeon Software is not installed, Kairos automatically falls back to WMI-based GPU utilisation estimation — no manual configuration is needed.

---

## 💻 Development

Everything below is intended for developers who want to build Kairos from source or contribute to the codebase.

### Prerequisites

| Tool | Version | Install |
|---|---|---|
| Rust | ≥ 1.78 | [rustup.rs](https://rustup.rs) |
| Node.js | ≥ 18 | [nodejs.org](https://nodejs.org) |

Platform-specific system dependencies required by Tauri 2:

- **Windows:** [WebView2](https://developer.microsoft.com/en-us/microsoft-edge/webview2/) (pre-installed on Windows 11) and Microsoft C++ Build Tools.
- **macOS:** Xcode Command Line Tools (`xcode-select --install`).
- **Linux (Debian/Ubuntu):**
  ```bash
  sudo apt update
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file \
    libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

### Build from Source

```bash
# 1. Clone the repository
git clone https://github.com/osklc/kairos.git
cd kairos

# 2. Install frontend & Tauri CLI dependencies
npm install

# 3. Run in development mode (hot-reload)
npm run tauri dev

# 4. Build a production installer for your OS
npm run tauri build
```

> [!NOTE]
> On the first build, Cargo compiles ~200 crates, which may take 5–10 minutes. Subsequent builds are incremental. Built installers are placed under `src-tauri/target/release/bundle/`.

---

## 🏗️ Architecture

Kairos is a **Tauri 2** application: a Rust backend exposed to a Vanilla JS frontend (bundled with `esbuild`) over a zero-overhead IPC bridge. It ships as a single native binary with an embedded WebView — no Electron and no bundled Node.js runtime.

### Key Design Decisions

- **Session flushing every ≥5 s** — the tracker thread writes `UPDATE sessions SET end_time = now` on every tick for the current session. Category changes made mid-session take effect immediately in charts, with no stale data.
- **YouTube intelligence** — browser sessions containing YouTube are further classified by title keywords. Educational content (`tutorial`, `lecture`, `coding`, …) → `Productive`; entertainment (`shorts`, `gameplay`, `trailer`, …) → `Distracting`; ambiguous content after 2 minutes → flagged for review.
- **Power source hierarchy** — battery discharge rate (laptop) → NVML (NVIDIA GPU) → ADL2 (AMD GPU, `atiadlxx.dll`) → LibreHardwareMonitor WMI → WMI GPU engine utilisation → CPU % × TDP estimate + 30 W base draw. A smoothing ring buffer prevents spikes from skewing averages.
- **Close-to-tray** — the `CloseRequested` window event is intercepted so the window hides instead of quitting, ensuring tracking is never interrupted accidentally.

### Tech Stack

| Layer | Technology |
|---|---|
| App framework | [Tauri 2](https://tauri.app) (`autostart`, `updater`, `notification`, `dialog`, `single-instance`) |
| Backend language | Rust (edition 2021) |
| Database | SQLite via `rusqlite` (bundled, no external install needed) |
| Window detection | `active-win-pos-rs` |
| System & power telemetry | `sysinfo`, `battery`, `nvml-wrapper`, `libloading` (ADL2), `wmi` |
| Async runtime | `tokio` |
| Frontend & bundler | Vanilla JS, [esbuild](https://esbuild.github.io), [Chart.js](https://www.chartjs.org) |
| Error diagnostics | Sentry (`sentry`, `@sentry/browser`) |
| Fonts | [Cinzel](https://fonts.google.com/specimen/Cinzel) + [Inter](https://fonts.google.com/specimen/Inter) |

---

## 🤝 Contributing

Pull requests are welcome. For major changes, please open an issue first to discuss what you would like to change.

1. Fork the repository
2. Create your feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'feat: add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

---

## 📄 License

Kairos is free software: you can redistribute it and/or modify it under the terms of the **GNU General Public License v3.0** as published by the Free Software Foundation.

See [LICENSE](LICENSE) for the full license text.

---

<div align="center">

Made with ☕ and Rust &nbsp;·&nbsp; © 2026 osklc

</div>
