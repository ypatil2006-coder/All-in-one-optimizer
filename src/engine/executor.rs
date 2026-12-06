use crate::checks::CREATE_NO_WINDOW;
use crate::model::{OptimizationDef, SystemCapabilities};
use crate::snapshot::{ActionSnapshot, OptimizationSnapshot, RegHive, RegValueData};
use chrono::Utc;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::Path;
use std::process::Command;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

#[derive(Debug, Clone)]
pub enum OpAction {
    RegDword {
        hive: RegHive,
        path: &'static str,
        name: &'static str,
        value: u32,
    },
    RegString {
        hive: RegHive,
        path: &'static str,
        name: &'static str,
        value: &'static str,
    },
    #[allow(dead_code)]
    RegExpandString {
        hive: RegHive,
        path: &'static str,
        name: &'static str,
        value: &'static str,
    },
    RegBinary {
        hive: RegHive,
        path: &'static str,
        name: &'static str,
        value: &'static [u8],
    },
    RegDeleteVal {
        hive: RegHive,
        path: &'static str,
        name: &'static str,
    },
    ServiceStart {
        name: &'static str,
        start: u32,
        stop_now: bool,
    },
    ScheduledTaskState {
        path: &'static str,
        enabled: bool,
    },
    Hibernation {
        enabled: bool,
    },
    PowerPlanMaxPerformance,
    BcdEditSet {
        key: &'static str,
        value: &'static str,
    },
    #[allow(dead_code)]
    BcdEditDelete {
        key: &'static str,
    },
    CommandPair {
        program: &'static str,
        apply_args: Vec<&'static str>,
        revert_args: Vec<&'static str>,
    },
    PowerShellPair {
        apply_script: &'static str,
        revert_script: &'static str,
        note: &'static str,
    },
    HostsBlock {
        marker: &'static str,
        domains: &'static [&'static str],
    },
}

#[derive(Debug, Clone)]
pub enum DynAction {
    RegDword {
        hive: RegHive,
        path: String,
        name: String,
        value: u32,
    },
    RegQword {
        hive: RegHive,
        path: String,
        name: String,
        value: u64,
    },
    RegString {
        hive: RegHive,
        path: String,
        name: String,
        value: String,
    },
    RegExpandString {
        hive: RegHive,
        path: String,
        name: String,
        value: String,
    },
    RegBinary {
        hive: RegHive,
        path: String,
        name: String,
        value: Vec<u8>,
    },
    RegDeleteVal {
        hive: RegHive,
        path: String,
        name: String,
    },
    ServiceStart {
        name: String,
        start: u32,
        stop_now: bool,
    },
    ScheduledTaskState {
        path: String,
        enabled: bool,
    },
    Hibernation {
        enabled: bool,
    },
    PowerPlanMaxPerformance,
    BcdEditSet {
        key: String,
        value: String,
    },
    BcdEditDelete {
        key: String,
    },
    CommandPair {
        program: String,
        apply_args: Vec<String>,
        revert_args: Vec<String>,
    },
    PowerShellPair {
        apply_script: String,
        revert_script: String,
        note: String,
    },
    HostsBlock {
        marker: String,
        domains: Vec<String>,
    },
}

impl From<&OpAction> for DynAction {
    fn from(a: &OpAction) -> Self {
        match a {
            OpAction::RegDword { hive, path, name, value } => DynAction::RegDword {
                hive: *hive,
                path: (*path).to_string(),
                name: (*name).to_string(),
                value: *value,
            },
            OpAction::RegString { hive, path, name, value } => DynAction::RegString {
                hive: *hive,
                path: (*path).to_string(),
                name: (*name).to_string(),
                value: (*value).to_string(),
            },
            OpAction::RegExpandString { hive, path, name, value } => DynAction::RegExpandString {
                hive: *hive,
                path: (*path).to_string(),
                name: (*name).to_string(),
                value: (*value).to_string(),
            },
            OpAction::RegBinary { hive, path, name, value } => DynAction::RegBinary {
                hive: *hive,
                path: (*path).to_string(),
                name: (*name).to_string(),
                value: value.to_vec(),
            },
            OpAction::RegDeleteVal { hive, path, name } => DynAction::RegDeleteVal {
                hive: *hive,
                path: (*path).to_string(),
                name: (*name).to_string(),
            },
            OpAction::ServiceStart { name, start, stop_now } => DynAction::ServiceStart {
                name: (*name).to_string(),
                start: *start,
                stop_now: *stop_now,
            },
            OpAction::ScheduledTaskState { path, enabled } => DynAction::ScheduledTaskState {
                path: (*path).to_string(),
                enabled: *enabled,
            },
            OpAction::Hibernation { enabled } => DynAction::Hibernation { enabled: *enabled },
            OpAction::PowerPlanMaxPerformance => DynAction::PowerPlanMaxPerformance,
            OpAction::BcdEditSet { key, value } => DynAction::BcdEditSet {
                key: (*key).to_string(),
                value: (*value).to_string(),
            },
            OpAction::BcdEditDelete { key } => DynAction::BcdEditDelete {
                key: (*key).to_string(),
            },
            OpAction::CommandPair { program, apply_args, revert_args } => DynAction::CommandPair {
                program: (*program).to_string(),
                apply_args: apply_args.iter().map(|s| (*s).to_string()).collect(),
                revert_args: revert_args.iter().map(|s| (*s).to_string()).collect(),
            },
            OpAction::PowerShellPair { apply_script, revert_script, note } => DynAction::PowerShellPair {
                apply_script: (*apply_script).to_string(),
                revert_script: (*revert_script).to_string(),
                note: (*note).to_string(),
            },
            OpAction::HostsBlock { marker, domains } => DynAction::HostsBlock {
                marker: (*marker).to_string(),
                domains: domains.iter().map(|s| (*s).to_string()).collect(),
            },
        }
    }
}

#[derive(Debug, Clone)]
pub struct TweakResult {
    pub summary: String,
    pub warnings: Vec<String>,
    pub dry_run: bool,
}

fn read_reg_value(hive: RegHive, path: &str, name: &str) -> (bool, RegValueData) {
    let root = RegKey::predef(hive.predef());
    let Ok(key) = root.open_subkey_with_flags(path, KEY_READ) else {
        return (false, RegValueData::Absent);
    };
    match key.get_raw_value(name) {
        Ok(raw) => {
            let data = match raw.vtype {
                REG_DWORD if raw.bytes.len() >= 4 => {
                    RegValueData::Dword(u32::from_le_bytes([raw.bytes[0], raw.bytes[1], raw.bytes[2], raw.bytes[3]]))
                }
                REG_QWORD if raw.bytes.len() >= 8 => RegValueData::Qword(u64::from_le_bytes([
                    raw.bytes[0], raw.bytes[1], raw.bytes[2], raw.bytes[3],
                    raw.bytes[4], raw.bytes[5], raw.bytes[6], raw.bytes[7],
                ])),
                REG_SZ => {
                    let s: String = key.get_value(name).unwrap_or_default();
                    RegValueData::String(s)
                }
                REG_EXPAND_SZ => {
                    let s: String = key.get_value(name).unwrap_or_default();
                    RegValueData::ExpandString(s)
                }
                REG_MULTI_SZ => {
                    let v: Vec<String> = key.get_value(name).unwrap_or_default();
                    RegValueData::MultiString(v)
                }
                _ => RegValueData::Binary(raw.bytes),
            };
            (true, data)
        }
        Err(_) => (true, RegValueData::Absent),
    }
}

fn write_reg_raw(hive: RegHive, path: &str, name: &str, vtype: RegType, bytes: Vec<u8>) -> Result<(), String> {
    let root = RegKey::predef(hive.predef());
    let (key, _) = root.create_subkey(path).map_err(|e| format!("create_subkey {path}: {e}"))?;
    key.set_raw_value(name, &RegValue { bytes, vtype })
        .map_err(|e| format!("set_raw_value {path}\\{name}: {e}"))
}

fn encode_utf16_z(s: &str) -> Vec<u8> {
    s.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|w| w.to_le_bytes())
        .collect()
}

fn restore_reg_value(hive: RegHive, path: &str, name: &str, prev: &RegValueData, key_existed: bool) -> Result<(), String> {
    let root = RegKey::predef(hive.predef());
    match prev {
        RegValueData::Absent => {
            if let Ok(key) = root.open_subkey_with_flags(path, KEY_WRITE) {
                let _ = key.delete_value(name);
            }
            if !key_existed {
                let _ = root.delete_subkey(path);
            }
            Ok(())
        }
        RegValueData::Dword(v) => write_reg_raw(hive, path, name, REG_DWORD, v.to_le_bytes().to_vec()),
        RegValueData::Qword(v) => write_reg_raw(hive, path, name, REG_QWORD, v.to_le_bytes().to_vec()),
        RegValueData::String(s) => write_reg_raw(hive, path, name, REG_SZ, encode_utf16_z(s)),
        RegValueData::ExpandString(s) => write_reg_raw(hive, path, name, REG_EXPAND_SZ, encode_utf16_z(s)),
        RegValueData::Binary(b) => write_reg_raw(hive, path, name, REG_BINARY, b.clone()),
        RegValueData::MultiString(list) => {
            let (key, _) = root.create_subkey(path).map_err(|e| e.to_string())?;
            key.set_value(name, list).map_err(|e| e.to_string())
        }
    }
}

fn run_hidden(program: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("failed to launch {program}: {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if out.status.success() {
        Ok(stdout)
    } else {
        Err(if stderr.is_empty() { stdout } else { stderr })
    }
}

fn run_powershell(script: &str) -> Result<String, String> {
    run_hidden("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", script])
}

fn get_active_power_guid() -> Option<String> {
    let out = run_hidden("powercfg", &["/getactivescheme"]).ok()?;
    for tok in out.split_whitespace() {
        if tok.len() == 36 && tok.chars().filter(|&c| c == '-').count() == 4 {
            return Some(tok.to_string());
        }
    }
    None
}

fn get_bcd_value(key: &str) -> Option<String> {
    let out = run_hidden("bcdedit", &["/enum", "{current}"]).ok()?;
    for line in out.lines() {
        let trimmed = line.trim();
        let mut parts = trimmed.splitn(2, char::is_whitespace);
        if let (Some(k), Some(v)) = (parts.next(), parts.next()) {
            if k.eq_ignore_ascii_case(key) {
                return Some(v.trim().to_string());
            }
        }
    }
    None
}

fn get_hibernation_enabled() -> Option<bool> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Power").ok()?;
    let val: u32 = key.get_value("HibernateEnabled").ok()?;
    Some(val != 0)
}

fn apply_hosts_block_to_path(
    hosts_path: &Path,
    marker: &str,
    domains: &[&str],
) -> Result<Option<String>, String> {
    let prev_content = fs::read_to_string(hosts_path).ok();
    let mut content = prev_content.clone().unwrap_or_default();
    let begin = format!("# BEGIN HONE-RS {marker}");
    let end = format!("# END HONE-RS {marker}");
    if !content.contains(&begin) {
        if !content.ends_with('\n') && !content.is_empty() {
            content.push('\n');
        }
        content.push_str(&begin);
        content.push('\n');
        for d in domains {
            content.push_str(&format!("0.0.0.0 {d}\n"));
        }
        content.push_str(&end);
        content.push('\n');
        fs::write(hosts_path, content).map_err(|e| format!("Failed writing hosts file: {e}"))?;
    }
    Ok(prev_content)
}

pub fn apply_actions(
    opt: &OptimizationDef,
    actions: &[OpAction],
    caps: &SystemCapabilities,
    dry_run: bool,
) -> Result<(OptimizationSnapshot, TweakResult), String> {
    let dyn_actions: Vec<DynAction> = actions.iter().map(DynAction::from).collect();
    apply_dyn_actions(&opt.id, &opt.name, &dyn_actions, caps, dry_run)
}

pub fn apply_dyn_actions(
    opt_id: &str,
    opt_name: &str,
    actions: &[DynAction],
    caps: &SystemCapabilities,
    dry_run: bool,
) -> Result<(OptimizationSnapshot, TweakResult), String> {
    let mut snapshots = Vec::new();
    let mut warnings = Vec::new();

    if dry_run {
        return Ok((
            OptimizationSnapshot {
                optimization_id: opt_id.to_string(),
                optimization_name: opt_name.to_string(),
                applied_at: Utc::now().to_rfc3339(),
                actions: vec![ActionSnapshot::Note {
                    detail: format!("Dry-run simulation of {} actions", actions.len()),
                }],
            },
            TweakResult {
                summary: format!("[DRY RUN] Simulated {} actions for '{}'", actions.len(), opt_name),
                warnings,
                dry_run: true,
            },
        ));
    }

    if !caps.is_admin {
        let needs_admin = actions.iter().any(|a| !matches!(
            a,
            DynAction::RegDword { hive: RegHive::Hkcu, .. }
                | DynAction::RegQword { hive: RegHive::Hkcu, .. }
                | DynAction::RegString { hive: RegHive::Hkcu, .. }
                | DynAction::RegExpandString { hive: RegHive::Hkcu, .. }
                | DynAction::RegBinary { hive: RegHive::Hkcu, .. }
                | DynAction::RegDeleteVal { hive: RegHive::Hkcu, .. }
        ));
        if needs_admin {
            return Err("Administrator privileges required for system-wide changes. Relaunch as Administrator or enable Dry-Run mode.".into());
        }
    }

    for action in actions {
        match action {
            DynAction::RegDword { hive, path, name, value } => {
                let (key_existed, prev) = read_reg_value(*hive, path, name);
                write_reg_raw(*hive, path, name, REG_DWORD, value.to_le_bytes().to_vec())?;
                snapshots.push(ActionSnapshot::Registry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    previous: prev,
                    key_existed,
                });
            }
            DynAction::RegQword { hive, path, name, value } => {
                let (key_existed, prev) = read_reg_value(*hive, path, name);
                write_reg_raw(*hive, path, name, REG_QWORD, value.to_le_bytes().to_vec())?;
                snapshots.push(ActionSnapshot::Registry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    previous: prev,
                    key_existed,
                });
            }
            DynAction::RegString { hive, path, name, value } => {
                let (key_existed, prev) = read_reg_value(*hive, path, name);
                write_reg_raw(*hive, path, name, REG_SZ, encode_utf16_z(value))?;
                snapshots.push(ActionSnapshot::Registry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    previous: prev,
                    key_existed,
                });
            }
            DynAction::RegExpandString { hive, path, name, value } => {
                let (key_existed, prev) = read_reg_value(*hive, path, name);
                write_reg_raw(*hive, path, name, REG_EXPAND_SZ, encode_utf16_z(value))?;
                snapshots.push(ActionSnapshot::Registry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    previous: prev,
                    key_existed,
                });
            }
            DynAction::RegBinary { hive, path, name, value } => {
                let (key_existed, prev) = read_reg_value(*hive, path, name);
                write_reg_raw(*hive, path, name, REG_BINARY, value.clone())?;
                snapshots.push(ActionSnapshot::Registry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    previous: prev,
                    key_existed,
                });
            }
            DynAction::RegDeleteVal { hive, path, name } => {
                let (key_existed, prev) = read_reg_value(*hive, path, name);
                let root = RegKey::predef(hive.predef());
                if let Ok(key) = root.open_subkey_with_flags(path, KEY_WRITE) {
                    let _ = key.delete_value(name);
                }
                snapshots.push(ActionSnapshot::Registry {
                    hive: *hive,
                    path: path.clone(),
                    name: name.clone(),
                    previous: prev,
                    key_existed,
                });
            }
            DynAction::ServiceStart { name, start, stop_now } => {
                let svc_path = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
                let (_, prev) = read_reg_value(RegHive::Hklm, &svc_path, "Start");
                let prev_start = match prev {
                    RegValueData::Dword(v) => Some(v),
                    _ => None,
                };
                if prev_start.is_some() {
                    if let Err(e) = write_reg_raw(RegHive::Hklm, &svc_path, "Start", REG_DWORD, start.to_le_bytes().to_vec()) {
                        warnings.push(format!("Service {name} protected or inaccessible: {e}"));
                    } else {
                        if *stop_now {
                            let _ = run_hidden("sc", &["stop", name]);
                        }
                        snapshots.push(ActionSnapshot::Service {
                            name: name.clone(),
                            previous_start: prev_start,
                        });
                    }
                } else {
                    warnings.push(format!("Service '{name}' not present on this system"));
                }
            }
            DynAction::ScheduledTaskState { path, enabled } => {
                let flag = if *enabled { "/ENABLE" } else { "/DISABLE" };
                let prev_enabled = run_hidden("schtasks", &["/Query", "/TN", path, "/FO", "LIST"])
                    .ok()
                    .and_then(|out| {
                        out.lines()
                            .find(|l| l.to_ascii_lowercase().starts_with("status:"))
                            .map(|l| !l.to_ascii_lowercase().contains("disabled"))
                    });
                match run_hidden("schtasks", &["/Change", "/TN", path, flag]) {
                    Ok(_) => snapshots.push(ActionSnapshot::ScheduledTask {
                        path: path.clone(),
                        previously_enabled: prev_enabled,
                    }),
                    Err(e) => warnings.push(format!("Task '{path}' skipped: {e}")),
                }
            }
            DynAction::Hibernation { enabled } => {
                let prev = get_hibernation_enabled();
                let arg = if *enabled { "on" } else { "off" };
                run_hidden("powercfg", &["/hibernate", arg])?;
                snapshots.push(ActionSnapshot::Hibernation {
                    previously_enabled: prev,
                });
            }
            DynAction::PowerPlanMaxPerformance => {
                let prev_guid = get_active_power_guid();
                let ultimate = "e9a42b02-d5df-448d-aa00-03f14749eb61";
                let high_perf = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
                let mut created_guid = None;
                let list_out = run_hidden("powercfg", &["/list"]).unwrap_or_default();
                let target_guid = if list_out.to_lowercase().contains(ultimate) {
                    ultimate.to_string()
                } else if let Ok(dup) = run_hidden("powercfg", &["/duplicatescheme", ultimate]) {
                    let parsed = dup
                        .split_whitespace()
                        .find(|t| t.len() == 36 && t.chars().filter(|&c| c == '-').count() == 4)
                        .map(|s| s.to_string());
                    if let Some(g) = parsed {
                        created_guid = Some(g.clone());
                        g
                    } else {
                        high_perf.to_string()
                    }
                } else {
                    high_perf.to_string()
                };
                run_hidden("powercfg", &["/setactive", &target_guid])?;
                snapshots.push(ActionSnapshot::PowerPlan {
                    previous_guid: prev_guid,
                    created_guid,
                });
            }
            DynAction::BcdEditSet { key, value } => {
                let prev = get_bcd_value(key);
                match run_hidden("bcdedit", &["/set", "{current}", key, value]) {
                    Ok(_) => snapshots.push(ActionSnapshot::BcdEdit {
                        key: key.clone(),
                        previous_value: prev,
                    }),
                    Err(e) => warnings.push(format!("bcdedit /set {key} {value}: {e}")),
                }
            }
            DynAction::BcdEditDelete { key } => {
                let prev = get_bcd_value(key);
                let _ = run_hidden("bcdedit", &["/deletevalue", "{current}", key]);
                snapshots.push(ActionSnapshot::BcdEdit {
                    key: key.clone(),
                    previous_value: prev,
                });
            }
            DynAction::CommandPair {
                program,
                apply_args,
                revert_args,
            } => {
                let arg_refs: Vec<&str> = apply_args.iter().map(|s| s.as_str()).collect();
                match run_hidden(program, &arg_refs) {
                    Ok(_) => snapshots.push(ActionSnapshot::RevertCommand {
                        program: program.clone(),
                        args: revert_args.clone(),
                    }),
                    Err(e) => warnings.push(format!("{program} warning: {e}")),
                }
            }
            DynAction::PowerShellPair {
                apply_script,
                revert_script,
                note,
            } => {
                match run_powershell(apply_script) {
                    Ok(_) => snapshots.push(ActionSnapshot::RevertCommand {
                        program: "powershell".to_string(),
                        args: vec![
                            "-NoProfile".into(),
                            "-NonInteractive".into(),
                            "-ExecutionPolicy".into(),
                            "Bypass".into(),
                            "-Command".into(),
                            revert_script.clone(),
                        ],
                    }),
                    Err(e) => warnings.push(format!("{note}: {e}")),
                }
            }
            DynAction::HostsBlock { marker, domains } => {
                let hosts_path = Path::new(r"C:\Windows\System32\drivers\etc\hosts");
                let dom_refs: Vec<&str> = domains.iter().map(|s| s.as_str()).collect();
                let prev_content = apply_hosts_block_to_path(hosts_path, marker, &dom_refs)?;
                snapshots.push(ActionSnapshot::HostsFile {
                    marker: marker.clone(),
                    previous_content: prev_content,
                });
            }
        }
    }

    let snap = OptimizationSnapshot {
        optimization_id: opt_id.to_string(),
        optimization_name: opt_name.to_string(),
        applied_at: Utc::now().to_rfc3339(),
        actions: snapshots,
    };

    let summary = if warnings.is_empty() {
        format!("Applied '{}' ({} actions recorded)", opt_name, snap.actions.len())
    } else {
        format!(
            "Applied '{}' with {} non-fatal notice(s)",
            opt_name,
            warnings.len()
        )
    };

    Ok((
        snap,
        TweakResult {
            summary,
            warnings,
            dry_run: false,
        },
    ))
}

pub fn revert_snapshot(snap: &OptimizationSnapshot, caps: &SystemCapabilities, dry_run: bool) -> Result<TweakResult, String> {
    let mut warnings = Vec::new();
    if dry_run {
        return Ok(TweakResult {
            summary: format!("[DRY RUN] Simulated revert of '{}'", snap.optimization_name),
            warnings,
            dry_run: true,
        });
    }

    let needs_admin = snap.actions.iter().any(|a| !matches!(
        a,
        ActionSnapshot::Registry { hive: RegHive::Hkcu, .. } | ActionSnapshot::Note { .. }
    ));
    if needs_admin && !caps.is_admin {
        return Err("Administrator privileges required to revert system-wide changes.".into());
    }

    for action in snap.actions.iter().rev() {
        match action {
            ActionSnapshot::Registry {
                hive,
                path,
                name,
                previous,
                key_existed,
            } => {
                if let Err(e) = restore_reg_value(*hive, path, name, previous, *key_existed) {
                    warnings.push(e);
                }
            }
            ActionSnapshot::Service {
                name,
                previous_start,
            } => {
                if let Some(start) = previous_start {
                    let svc_path = format!(r"SYSTEM\CurrentControlSet\Services\{name}");
                    if let Err(e) = write_reg_raw(RegHive::Hklm, &svc_path, "Start", REG_DWORD, start.to_le_bytes().to_vec()) {
                        warnings.push(format!("Restore service {name}: {e}"));
                    }
                }
            }
            ActionSnapshot::ScheduledTask {
                path,
                previously_enabled,
            } => {
                if let Some(was_enabled) = previously_enabled {
                    let flag = if *was_enabled { "/ENABLE" } else { "/DISABLE" };
                    if let Err(e) = run_hidden("schtasks", &["/Change", "/TN", path, flag]) {
                        warnings.push(format!("Restore task {path}: {e}"));
                    }
                }
            }
            ActionSnapshot::PowerPlan {
                previous_guid,
                created_guid,
            } => {
                if let Some(prev) = previous_guid {
                    if let Err(e) = run_hidden("powercfg", &["/setactive", prev]) {
                        warnings.push(format!("Restore power plan: {e}"));
                    }
                }
                if let Some(created) = created_guid {
                    let _ = run_hidden("powercfg", &["/delete", created]);
                }
            }
            ActionSnapshot::BcdEdit {
                key,
                previous_value,
            } => {
                if let Some(val) = previous_value {
                    if let Err(e) = run_hidden("bcdedit", &["/set", "{current}", key, val]) {
                        warnings.push(format!("Restore bcdedit {key}: {e}"));
                    }
                } else {
                    let _ = run_hidden("bcdedit", &["/deletevalue", "{current}", key]);
                }
            }
            ActionSnapshot::Hibernation { previously_enabled } => {
                if let Some(was) = previously_enabled {
                    let arg = if *was { "on" } else { "off" };
                    if let Err(e) = run_hidden("powercfg", &["/hibernate", arg]) {
                        warnings.push(format!("Restore hibernation: {e}"));
                    }
                }
            }
            ActionSnapshot::HostsFile {
                marker,
                previous_content,
            } => {
                let hosts_path = Path::new(r"C:\Windows\System32\drivers\etc\hosts");
                if let Some(prev) = previous_content {
                    if let Err(e) = fs::write(hosts_path, prev) {
                        warnings.push(format!("Restore hosts ({marker}): {e}"));
                    }
                }
            }
            ActionSnapshot::RevertCommand { program, args } => {
                let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
                if let Err(e) = run_hidden(program, &arg_refs) {
                    warnings.push(format!("Revert command ({program}): {e}"));
                }
            }
            ActionSnapshot::Note { .. } => {}
        }
    }

    Ok(TweakResult {
        summary: format!("Reverted '{}' using saved snapshot", snap.optimization_name),
        warnings,
        dry_run: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Section;

    fn test_opt() -> OptimizationDef {
        OptimizationDef {
            id: "test0001".into(),
            name: "Sandbox Registry Test".into(),
            description: "Test".into(),
            section: Section::Free,
            order: 1,
            is_restart: false,
            has_no_revert: false,
            force_revert_skip: false,
            show_acknowledgement: false,
            acknowledgement_description: String::new(),
            premium: false,
            categories: vec![],
            tags: vec![],
            checks: vec![],
            depends_on: vec![],
            incompatible_with: vec![],
        }
    }

    fn fake_caps(is_admin: bool) -> SystemCapabilities {
        SystemCapabilities {
            is_admin,
            windows_build: 22631,
            is_win11: true,
            is_win10_or_less: false,
            has_nvidia: true,
            has_amd: true,
            has_intel_gpu: true,
            has_hdd: true,
            gpu_names: vec![],
            os_display: "Windows 11".into(),
            ..Default::default()
        }
    }

    #[test]
    fn live_hkcu_registry_apply_and_revert_restores_exact_state() {
        const TEST_KEY: &str = r"Software\HoneRSTestSandbox";
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(TEST_KEY);

        // Seed pre-existing values to verify overwrite + exact restore
        {
            let (k, _) = hkcu.create_subkey(TEST_KEY).unwrap();
            k.set_value("ExistingDword", &42u32).unwrap();
            k.set_value("ExistingStr", &"before").unwrap();
            k.set_value("ToDelete", &99u32).unwrap();
        }

        let actions = vec![
            OpAction::RegDword { hive: RegHive::Hkcu, path: TEST_KEY, name: "ExistingDword", value: 999 },
            OpAction::RegDword { hive: RegHive::Hkcu, path: TEST_KEY, name: "NewDword", value: 1 },
            OpAction::RegString { hive: RegHive::Hkcu, path: TEST_KEY, name: "ExistingStr", value: "after" },
            OpAction::RegExpandString { hive: RegHive::Hkcu, path: TEST_KEY, name: "NewExpand", value: "%TEMP%\\hone" },
            OpAction::RegBinary { hive: RegHive::Hkcu, path: TEST_KEY, name: "NewBin", value: &[1, 2, 3, 4] },
            OpAction::RegDeleteVal { hive: RegHive::Hkcu, path: TEST_KEY, name: "ToDelete" },
        ];

        let opt = test_opt();
        let caps = fake_caps(false); // HKCU-only must work even without admin!
        let (snap, res) = apply_actions(&opt, &actions, &caps, false).unwrap();
        assert!(!res.dry_run);
        assert!(res.warnings.is_empty());

        {
            let k = hkcu.open_subkey(TEST_KEY).unwrap();
            assert_eq!(k.get_value::<u32, _>("ExistingDword").unwrap(), 999);
            assert_eq!(k.get_value::<u32, _>("NewDword").unwrap(), 1);
            assert_eq!(k.get_value::<String, _>("ExistingStr").unwrap(), "after");
            assert_eq!(k.get_value::<String, _>("NewExpand").unwrap(), r"%TEMP%\hone");
            assert_eq!(k.get_raw_value("NewBin").unwrap().bytes, vec![1, 2, 3, 4]);
            assert!(k.get_raw_value("ToDelete").is_err());
        }

        let rev = revert_snapshot(&snap, &caps, false).unwrap();
        assert!(rev.warnings.is_empty());

        {
            let k = hkcu.open_subkey(TEST_KEY).unwrap();
            assert_eq!(k.get_value::<u32, _>("ExistingDword").unwrap(), 42);
            assert_eq!(k.get_value::<String, _>("ExistingStr").unwrap(), "before");
            assert_eq!(k.get_value::<u32, _>("ToDelete").unwrap(), 99);
            assert!(k.get_raw_value("NewDword").is_err());
            assert!(k.get_raw_value("NewExpand").is_err());
            assert!(k.get_raw_value("NewBin").is_err());
        }

        let _ = hkcu.delete_subkey_all(TEST_KEY);
    }

    #[test]
    fn non_admin_blocks_hklm_write_safely() {
        let actions = vec![OpAction::RegDword {
            hive: RegHive::Hklm,
            path: r"SOFTWARE\HoneRSNonAdminTest",
            name: "Val",
            value: 1,
        }];
        let err = apply_actions(&test_opt(), &actions, &fake_caps(false), false).unwrap_err();
        assert!(err.contains("Administrator privileges required"));
    }

    #[test]
    fn hosts_block_and_power_queries_work() {
        let tmp = std::env::temp_dir().join(format!("hone_rs_hosts_test_{}.txt", std::process::id()));
        fs::write(&tmp, "127.0.0.1 localhost\n").unwrap();
        let prev = apply_hosts_block_to_path(&tmp, "TEST", &["example.invalid"]).unwrap();
        assert_eq!(prev.as_deref(), Some("127.0.0.1 localhost\n"));
        let updated = fs::read_to_string(&tmp).unwrap();
        assert!(updated.contains("0.0.0.0 example.invalid"));
        let _ = fs::remove_file(&tmp);

        assert!(get_active_power_guid().is_some());
        let _ = get_hibernation_enabled();
    }
}
