#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod checks;
mod cli;
mod engine;
mod guide;
mod guidance;
mod model;
mod presets;
mod snapshot;
mod ui;

use checks::{attach_parent_console, detect_capabilities, is_elevated, relaunch_as_admin_with_args};
use cli::{has_cli_command, parse_cli, run_cli};
use eframe::egui::Vec2;
use ui::HoneApp;

const ELEVATED_RETRY_FLAG: &str = "--elevated-attempted";

fn main() -> eframe::Result<()> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    let already_attempted = raw_args.iter().any(|a| a == ELEVATED_RETRY_FLAG);
    let clean_args: Vec<String> = raw_args
        .into_iter()
        .filter(|a| a != ELEVATED_RETRY_FLAG)
        .collect();

    // Always ask for Administrator elevation once at startup if not already elevated.
    // Release builds also embed `requireAdministrator` in the Windows manifest, so Windows
    // prompts once before main() even runs; this fallback handles unmanifested launches too.
    if !is_elevated() && !already_attempted {
        let mut forward = clean_args.clone();
        forward.push(ELEVATED_RETRY_FLAG.to_string());
        if relaunch_as_admin_with_args(&forward).is_ok() {
            return Ok(());
        }
    }

    let caps = detect_capabilities();

    if has_cli_command(&clean_args) {
        attach_parent_console();
        let code = match parse_cli(&clean_args) {
            Ok(cmd) => run_cli(cmd, &caps),
            Err(err) => {
                eprintln!("{err}");
                1
            }
        };
        std::process::exit(code);
    }

    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_inner_size(Vec2::new(1260.0, 820.0))
            .with_min_inner_size(Vec2::new(960.0, 640.0))
            .with_title("Hone-RS — Guided All-in-One Windows Optimizer"),
        ..Default::default()
    };

    eframe::run_native(
        "Hone-RS",
        options,
        Box::new(|cc| Ok(Box::new(HoneApp::new(cc, caps)))),
    )
}
