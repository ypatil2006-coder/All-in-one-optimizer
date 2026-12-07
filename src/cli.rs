use crate::engine::ctt::{launch_official_ctt_winutil, load_ctt_tweaks, snapshot_id_for_ctt};
use crate::engine::reset::{reset_def, reset_windows_to_stock_defaults};
use crate::engine::{apply_optimization, reapply_applied_tweaks, revert_optimization};
use crate::guide::{checklist_for_phase, phase_completion, should_warn_before_update_lock, GUIDE_PHASES};
use crate::model::{load_catalog, AppState, OptimizationDef, SystemCapabilities};
use crate::presets::{apply_preset_batch, find_builtin_preset, revert_preset_batch};
use crate::snapshot::SnapshotStore;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliCommand {
    Help,
    Status { json: bool },
    Guide { json: bool },
    List { json: bool, section: Option<String> },
    Apply { target: String, dry_run: bool, yes: bool, json: bool },
    Revert { target: String, dry_run: bool, json: bool },
    ApplyPreset { name: String, dry_run: bool, yes: bool, json: bool },
    RevertPreset { name: String, dry_run: bool, json: bool },
    Reapply { dry_run: bool, json: bool },
    LaunchCtt,
    ResetWindowsDefaults { dry_run: bool, yes: bool, json: bool },
    ExportBackup { json: bool },
}

pub fn has_cli_command(args: &[String]) -> bool {
    args.iter().any(|a| {
        matches!(
            a.as_str(),
            "--help"
                | "-h"
                | "--status"
                | "--guide"
                | "--list"
                | "--apply"
                | "--revert"
                | "--apply-preset"
                | "--revert-preset"
                | "--reapply"
                | "--launch-ctt"
                | "--reset-windows-defaults"
                | "--export-backup"
        )
    })
}

pub fn parse_cli(args: &[String]) -> Result<CliCommand, String> {
    let json = args.iter().any(|a| a == "--json");
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let yes = args.iter().any(|a| a == "--yes" || a == "-y");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--help" | "-h" => return Ok(CliCommand::Help),
            "--status" => return Ok(CliCommand::Status { json }),
            "--guide" => return Ok(CliCommand::Guide { json }),
            "--launch-ctt" => return Ok(CliCommand::LaunchCtt),
            "--apply-preset" => {
                let name = args
                    .get(i + 1)
                    .filter(|v| !v.starts_with('-'))
                    .cloned()
                    .ok_or_else(|| "Missing preset name after --apply-preset (basic, intermediate, max_performance)".to_string())?;
                return Ok(CliCommand::ApplyPreset {
                    name,
                    dry_run,
                    yes,
                    json,
                });
            }
            "--revert-preset" => {
                let name = args
                    .get(i + 1)
                    .filter(|v| !v.starts_with('-'))
                    .cloned()
                    .ok_or_else(|| "Missing preset name after --revert-preset".to_string())?;
                return Ok(CliCommand::RevertPreset { name, dry_run, json });
            }
            "--reapply" => return Ok(CliCommand::Reapply { dry_run, json }),
            "--reset-windows-defaults" => {
                return Ok(CliCommand::ResetWindowsDefaults { dry_run, yes, json })
            }
            "--export-backup" => return Ok(CliCommand::ExportBackup { json }),
            "--list" => {
                let section = args
                    .windows(2)
                    .find(|w| w[0] == "--section")
                    .map(|w| w[1].to_lowercase());
                return Ok(CliCommand::List { json, section });
            }
            "--apply" => {
                let target = args
                    .get(i + 1)
                    .filter(|v| !v.starts_with('-'))
                    .cloned()
                    .ok_or_else(|| "Missing optimization ID or name after --apply".to_string())?;
                return Ok(CliCommand::Apply {
                    target,
                    dry_run,
                    yes,
                    json,
                });
            }
            "--revert" => {
                let target = args
                    .get(i + 1)
                    .filter(|v| !v.starts_with('-'))
                    .cloned()
                    .ok_or_else(|| "Missing optimization ID or name after --revert".to_string())?;
                return Ok(CliCommand::Revert {
                    target,
                    dry_run,
                    json,
                });
            }
            _ => {}
        }
        i += 1;
    }

    Err("Unknown CLI arguments. Run with --help for usage.".into())
}

pub fn find_optimization<'a>(catalog: &'a [OptimizationDef], query: &str) -> Option<&'a OptimizationDef> {
    let q = query.trim();
    catalog
        .iter()
        .find(|o| o.id.eq_ignore_ascii_case(q))
        .or_else(|| catalog.iter().find(|o| o.name.eq_ignore_ascii_case(q)))
}

#[derive(Serialize)]
struct ListEntry<'a> {
    id: &'a str,
    name: &'a str,
    section: &'a str,
    active: bool,
    supported: bool,
    is_restart: bool,
    description: &'a str,
}

#[derive(Serialize)]
pub struct GuideChecklistReport {
    pub id: String,
    pub title: String,
    pub completed: bool,
}

#[derive(Serialize)]
pub struct GuideTweakReport {
    pub id: &'static str,
    pub name: String,
    pub tier: &'static str,
    pub active: bool,
    pub supported: bool,
}

#[derive(Serialize)]
pub struct GuidePhaseReport {
    pub step: usize,
    pub title: &'static str,
    pub risk: &'static str,
    pub subtitle: &'static str,
    pub completed: usize,
    pub total: usize,
    pub checklist: Vec<GuideChecklistReport>,
    pub tweaks: Vec<GuideTweakReport>,
}

pub fn build_guide_report(
    catalog: &[OptimizationDef],
    caps: &SystemCapabilities,
    state: &AppState,
) -> Vec<GuidePhaseReport> {
    GUIDE_PHASES
        .iter()
        .map(|phase| {
            let (completed, total) = phase_completion(
                phase,
                catalog,
                caps,
                &state.applied_ids,
                &state.completed_guide_steps,
            );
            let checklist = checklist_for_phase(phase.key, caps)
                .into_iter()
                .map(|item| {
                    let done = item
                        .ctt_tweak_id
                        .map(|cid| state.applied_ids.contains(&snapshot_id_for_ctt(cid)))
                        .unwrap_or(false)
                        || state.completed_guide_steps.contains(&item.id);
                    GuideChecklistReport {
                        id: item.id,
                        title: item.title,
                        completed: done,
                    }
                })
                .collect();
            let tweaks = phase
                .tweak_entries
                .iter()
                .filter_map(|entry| {
                    catalog.iter().find(|o| o.id == entry.id).map(|opt| GuideTweakReport {
                        id: entry.id,
                        name: opt.name.clone(),
                        tier: entry.tier_label,
                        active: state.applied_ids.contains(entry.id),
                        supported: caps.supports_optimization(opt),
                    })
                })
                .collect();
            GuidePhaseReport {
                step: phase.step_number,
                title: phase.title,
                risk: phase.risk.label(),
                subtitle: phase.subtitle,
                completed,
                total,
                checklist,
                tweaks,
            }
        })
        .collect()
}

pub fn cli_apply_precheck(
    opt: &OptimizationDef,
    caps: &SystemCapabilities,
    state: &AppState,
    dry_run: bool,
    yes: bool,
) -> Result<Option<&'static str>, String> {
    if opt.show_acknowledgement && !yes && !dry_run {
        return Err(format!(
            "Acknowledgement required for '{}': {}\nPass --yes to confirm.",
            opt.name, opt.acknowledgement_description
        ));
    }
    let pre_warn = should_warn_before_update_lock(&opt.id, caps, &state.completed_guide_steps);
    if let Some(warn) = pre_warn {
        if !yes && !dry_run {
            return Err(format!("{warn}\nPass --yes to override and apply anyway."));
        }
    }
    Ok(pre_warn)
}

pub fn run_cli(cmd: CliCommand, caps: &SystemCapabilities) -> i32 {
    let catalog = load_catalog();
    let store = SnapshotStore::new();
    let mut state = store.load_state();

    match cmd {
        CliCommand::Help => {
            println!(
                "Hone-RS (Admin: {})\n\
                Usage:\n  \
                  hone-rs.exe                          Launch desktop GUI (always opens as Administrator)\n  \
                  hone-rs.exe --status [--json]        Show system capabilities & active tweaks\n  \
                  hone-rs.exe --guide [--json]         Show 6-step fresh-Windows optimization guide & progress\n  \
                  hone-rs.exe --list [--section S] [--json]\n  \
                  hone-rs.exe --apply <ID|NAME> [--yes] [--dry-run] [--json]\n  \
                  hone-rs.exe --revert <ID|NAME> [--dry-run] [--json]\n  \
                  hone-rs.exe --apply-preset <basic|intermediate|max_performance> [--yes] [--dry-run] [--json]\n  \
                  hone-rs.exe --revert-preset <basic|intermediate|max_performance> [--dry-run] [--json]\n  \
                  hone-rs.exe --reapply [--dry-run] [--json]\n  \
                  hone-rs.exe --launch-ctt\n  \
                  hone-rs.exe --reset-windows-defaults [--yes] [--dry-run] [--json]\n  \
                  hone-rs.exe --export-backup [--json]",
                caps.is_admin
            );
            0
        }
        CliCommand::Status { json } => {
            if json {
                #[derive(Serialize)]
                struct StatusOut<'a> {
                    capabilities: &'a SystemCapabilities,
                    applied_ids: Vec<&'a String>,
                    pending_restart_ids: Vec<&'a String>,
                }
                let out = StatusOut {
                    capabilities: caps,
                    applied_ids: state.applied_ids.iter().collect(),
                    pending_restart_ids: state.pending_restart_ids.iter().collect(),
                };
                println!("{}", serde_json::to_string_pretty(&out).unwrap());
            } else {
                println!("OS: {}", caps.os_display);
                println!("Administrator: {}", caps.is_admin);
                println!("Active optimizations: {} / {}", state.applied_ids.len(), catalog.len());
                println!("Pending restart: {}", state.pending_restart_ids.len());
            }
            0
        }
        CliCommand::Guide { json } => {
            let report = build_guide_report(&catalog, caps, &state);
            if json {
                println!("{}", serde_json::to_string_pretty(&report).unwrap());
            } else {
                println!("Fresh Windows Gaming Setup Guide ({})", caps.os_display);
                for phase in report {
                    println!(
                        "\nStep {}: {} [{}] ({}/{})",
                        phase.step, phase.title, phase.risk, phase.completed, phase.total
                    );
                    println!("  {}", phase.subtitle);
                    for item in phase.checklist {
                        let mark = if item.completed { "[x]" } else { "[ ]" };
                        println!("  {mark} {}", item.title);
                    }
                    for t in phase.tweaks.into_iter().filter(|t| t.supported) {
                        let mark = if t.active { "[ON ]" } else { "[OFF]" };
                        println!("  {mark} {:10} | {} | {}", t.id, t.tier, t.name);
                    }
                }
            }
            0
        }
        CliCommand::List { json, section } => {
            let entries: Vec<ListEntry> = catalog
                .iter()
                .filter(|o| {
                    section
                        .as_deref()
                        .map(|s| o.section.title().eq_ignore_ascii_case(s))
                        .unwrap_or(true)
                })
                .map(|o| ListEntry {
                    id: &o.id,
                    name: &o.name,
                    section: o.section.title(),
                    active: state.applied_ids.contains(&o.id),
                    supported: caps.supports_optimization(o),
                    is_restart: o.is_restart,
                    description: &o.description,
                })
                .collect();
            if json {
                println!("{}", serde_json::to_string_pretty(&entries).unwrap());
            } else {
                for e in entries {
                    let mark = if e.active { "[ACTIVE]" } else { "[     ]" };
                    println!("{} {:10} | {:12} | {}", mark, e.id, e.section, e.name);
                }
            }
            0
        }
        CliCommand::Apply {
            target,
            dry_run,
            yes,
            json,
        } => {
            let Some(opt) = find_optimization(&catalog, &target) else {
                eprintln!("Optimization not found: {target}");
                return 1;
            };
            match cli_apply_precheck(opt, caps, &state, dry_run, yes) {
                Ok(Some(warn)) => eprintln!("Warning: {warn}"),
                Ok(None) => {}
                Err(msg) => {
                    eprintln!("{msg}");
                    return 1;
                }
            }
            match apply_optimization(opt, &catalog, &state.applied_ids, caps, &store, dry_run) {
                Ok(res) => {
                    state.applied_ids.insert(opt.id.clone());
                    if opt.is_restart && !res.dry_run {
                        state.pending_restart_ids.insert(opt.id.clone());
                    }
                    let _ = store.save_state(&state);
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "ok": true,
                                "id": opt.id,
                                "name": opt.name,
                                "summary": res.summary,
                                "warnings": res.warnings,
                                "dry_run": res.dry_run,
                            })
                        );
                    } else {
                        println!("{}", res.summary);
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Error: {err}");
                    1
                }
            }
        }
        CliCommand::Revert {
            target,
            dry_run,
            json,
        } => {
            let Some(opt) = find_optimization(&catalog, &target) else {
                eprintln!("Optimization not found: {target}");
                return 1;
            };
            match revert_optimization(opt, &catalog, &state.applied_ids, caps, &store, dry_run) {
                Ok(res) => {
                    state.applied_ids.remove(&opt.id);
                    state.pending_restart_ids.remove(&opt.id);
                    let _ = store.save_state(&state);
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "ok": true,
                                "id": opt.id,
                                "name": opt.name,
                                "summary": res.summary,
                                "warnings": res.warnings,
                                "dry_run": res.dry_run,
                            })
                        );
                    } else {
                        println!("{}", res.summary);
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Error: {err}");
                    1
                }
            }
        }
        CliCommand::ApplyPreset {
            name,
            dry_run,
            yes,
            json,
        } => {
            let Some(preset) = find_builtin_preset(&name) else {
                eprintln!("Unknown preset '{name}'. Available: basic, intermediate, max_performance");
                return 1;
            };
            if preset.key == "max_performance" && !yes && !dry_run {
                eprintln!("Max Performance preset includes Expert/Advanced tweaks. Pass --yes to confirm.");
                return 1;
            }
            let res = apply_preset_batch(preset.ids, &catalog, &mut state.applied_ids, caps, &store, dry_run);
            if res.needs_restart && !dry_run {
                state.pending_restart_ids.insert(format!("preset_{}", preset.key));
            }
            let _ = store.save_state(&state);
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": res.errors.is_empty(),
                        "preset": preset.key,
                        "applied_count": res.applied_count,
                        "skipped_count": res.skipped_count,
                        "errors": res.errors,
                    })
                );
            } else {
                println!(
                    "Preset '{}' applied: {} applied, {} skipped, {} errors",
                    preset.title, res.applied_count, res.skipped_count, res.errors.len()
                );
                for e in &res.errors {
                    eprintln!("  Error: {e}");
                }
            }
            if res.errors.is_empty() { 0 } else { 1 }
        }
        CliCommand::RevertPreset {
            name,
            dry_run,
            json,
        } => {
            let Some(preset) = find_builtin_preset(&name) else {
                eprintln!("Unknown preset '{name}'. Available: basic, intermediate, max_performance");
                return 1;
            };
            let res = revert_preset_batch(preset.ids, &catalog, &mut state.applied_ids, caps, &store, dry_run);
            let _ = store.save_state(&state);
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": res.errors.is_empty(),
                        "preset": preset.key,
                        "reverted_count": res.applied_count,
                        "skipped_count": res.skipped_count,
                        "errors": res.errors,
                    })
                );
            } else {
                println!(
                    "Preset '{}' reverted: {} reverted, {} skipped, {} errors",
                    preset.title, res.applied_count, res.skipped_count, res.errors.len()
                );
            }
            if res.errors.is_empty() { 0 } else { 1 }
        }
        CliCommand::Reapply { dry_run, json } => {
            let ctt = load_ctt_tweaks();
            let res = reapply_applied_tweaks(&state.applied_ids, &catalog, &ctt, caps, &store, dry_run);
            if res.needs_restart && !dry_run {
                state.pending_restart_ids.insert("reapply_all".into());
                let _ = store.save_state(&state);
            }
            if json {
                println!(
                    "{}",
                    serde_json::json!({
                        "ok": res.errors.is_empty(),
                        "reapplied_count": res.reapplied_count,
                        "skipped_count": res.skipped_count,
                        "preserved_snapshots": res.preserved_snapshots,
                        "errors": res.errors,
                    })
                );
            } else {
                println!(
                    "Reapplied {} active tweak(s) ({} skipped, {} snapshots preserved, {} errors)",
                    res.reapplied_count, res.skipped_count, res.preserved_snapshots, res.errors.len()
                );
            }
            if res.errors.is_empty() { 0 } else { 1 }
        }
        CliCommand::LaunchCtt => match launch_official_ctt_winutil(&store) {
            Ok(p) => {
                println!("Launched CTT WinUtil from {}", p.display());
                0
            }
            Err(e) => {
                eprintln!("Error: {e}");
                1
            }
        },
        CliCommand::ResetWindowsDefaults {
            dry_run,
            yes,
            json,
        } => {
            let def = reset_def();
            if !yes && !dry_run {
                eprintln!(
                    "Confirmation required: {}\nPass --yes to confirm.",
                    def.acknowledgement_description
                );
                return 1;
            }
            match reset_windows_to_stock_defaults(caps, &store, dry_run) {
                Ok(res) => {
                    if !res.dry_run {
                        state.applied_ids.clear();
                        state.pending_restart_ids.insert(def.id.clone());
                        let _ = store.save_state(&state);
                    }
                    if json {
                        println!(
                            "{}",
                            serde_json::json!({
                                "ok": true,
                                "id": def.id,
                                "summary": res.summary,
                                "warnings": res.warnings,
                                "dry_run": res.dry_run,
                            })
                        );
                    } else {
                        println!("{}", res.summary);
                    }
                    0
                }
                Err(err) => {
                    eprintln!("Error: {err}");
                    1
                }
            }
        }
        CliCommand::ExportBackup { json } => match store.export_full_backup(&state) {
            Ok(p) => {
                if json {
                    println!("{}", serde_json::json!({ "ok": true, "path": p }));
                } else {
                    println!("Backup exported to {}", p.display());
                }
                0
            }
            Err(e) => {
                eprintln!("Error: {e}");
                1
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_and_resolves_by_id_or_name() {
        let args: Vec<String> = vec!["--apply", "Ug4IxWMf", "--yes", "--dry-run", "--json"]
            .into_iter()
            .map(String::from)
            .collect();
        assert!(has_cli_command(&args));
        assert_eq!(
            parse_cli(&args).unwrap(),
            CliCommand::Apply {
                target: "Ug4IxWMf".into(),
                dry_run: true,
                yes: true,
                json: true,
            }
        );

        let cat = load_catalog();
        assert_eq!(find_optimization(&cat, "Ug4IxWMf").unwrap().name, "Disable Hibernation");
        assert_eq!(find_optimization(&cat, "disable hibernation").unwrap().id, "Ug4IxWMf");
        assert!(find_optimization(&cat, "nonexistent-id").is_none());

        let reset_args: Vec<String> = vec!["--reset-windows-defaults", "--yes", "--dry-run"]
            .into_iter()
            .map(String::from)
            .collect();
        assert!(has_cli_command(&reset_args));
        assert_eq!(
            parse_cli(&reset_args).unwrap(),
            CliCommand::ResetWindowsDefaults {
                dry_run: true,
                yes: true,
                json: false,
            }
        );

        let preset_args: Vec<String> = vec!["--apply-preset", "max_performance", "--yes", "--dry-run"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(
            parse_cli(&preset_args).unwrap(),
            CliCommand::ApplyPreset {
                name: "max_performance".into(),
                dry_run: true,
                yes: true,
                json: false,
            }
        );
        assert_eq!(parse_cli(&["--launch-ctt".into()]).unwrap(), CliCommand::LaunchCtt);
    }

    #[test]
    fn cli_parses_guide_and_builds_ordered_report() {
        let args: Vec<String> = vec!["--guide".into(), "--json".into()];
        assert!(has_cli_command(&args));
        assert_eq!(parse_cli(&args).unwrap(), CliCommand::Guide { json: true });

        let cat = load_catalog();
        let caps = SystemCapabilities {
            has_amd: true,
            is_win11: true,
            ..Default::default()
        };
        let state = crate::model::AppState::default();
        let report = build_guide_report(&cat, &caps, &state);
        assert_eq!(report.len(), 6);
        assert_eq!(report[0].step, 1);
        assert_eq!(report[1].step, 2);
        assert!(report[1].checklist.iter().any(|c| c.id == "driver_gpu_amd"));
        assert_eq!(report[5].step, 6);
    }

    #[test]
    fn cli_apply_blocks_update_lock_without_yes_when_drivers_incomplete() {
        let cat = load_catalog();
        let opt = find_optimization(&cat, "iMXahycT").unwrap();
        let caps = SystemCapabilities {
            has_nvidia: true,
            ..Default::default()
        };
        let state = AppState::default();

        let err = cli_apply_precheck(opt, &caps, &state, false, false).unwrap_err();
        assert!(err.contains("Phase 2"));
        assert!(cli_apply_precheck(opt, &caps, &state, false, true).unwrap().is_some());
        assert!(cli_apply_precheck(opt, &caps, &state, true, false).unwrap().is_some());
    }
}
