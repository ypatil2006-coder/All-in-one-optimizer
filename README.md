# Hone-RS (All-in-One Windows Optimizer)

Native Rust Windows PC optimization suite (`eframe` / `egui`) implementing **98 Windows optimizations** plus **69 Chris Titus Tech WinUtil (CTT) tweaks** with automatic pre-change rollback snapshots.

## Quick Install (Recommended)
1. Download **`Hone-RS-Setup.exe`** from the [Releases](https://github.com/ypatil2006-coder/All-in-one-optimizer/releases) page.
2. Run **`Hone-RS-Setup.exe`** — it installs Hone-RS to `%LOCALAPPDATA%\Programs\Hone-RS`, adds a **Hone-RS** shortcut to your **Desktop** and **Start Menu**, registers Add/Remove Programs uninstall support, and launches Hone-RS as Administrator.

Or download **`hone-rs.exe`** directly from Releases as a standalone portable executable.

## Features
- **98 Native Windows Optimizations** across `Recommended`, `Free`, `Intermediate`, `Expert`, and `Advanced` sections — including **Disable Windows Power Throttling**, **Disable Thermal Throttling & Enable Active Cooling**, **CPU Core Parking**, **Aggressive Boost**, **Disable MPO**, **Memory Compression**, **Timer Resolution**, and **Network Adapter EEE Power Saving**.
- **Built-in One-Click Presets**: `Basic`, `Intermediate`, and `Max Performance` (automatically skips unsupported hardware/OS items and records per-tweak rollback snapshots).
- **CTT WinUtil Integration**: Native execution of `ChrisTitusTech/winutil` tweaks with rollback snapshots, plus a one-click launcher for the bundled `winutil.ps1` GUI.
- **Always-Admin & Agent CLI**: Embedded `requireAdministrator` manifest (Windows 7/8/8.1/10/11) so UAC prompts once on launch, plus CLI flags (`--status`, `--list`, `--apply`, `--revert`, `--apply-preset`, `--revert-preset`, `--reset-windows-defaults`, `--launch-ctt`, `--export-backup`, `--json`).
- **Reset Windows to Stock Defaults**: Restores non-stock Windows power, scheduler, GPU/IFEO, service, task, and network overrides to Microsoft defaults after taking a full rollback snapshot.

## Building & Testing
```powershell
cargo test
cargo build --release
cd installer
cargo test
cargo build --release
```
