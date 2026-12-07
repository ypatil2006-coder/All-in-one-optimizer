use super::executor::{apply_dyn_actions, revert_snapshot, DynAction, TweakResult};
use crate::model::SystemCapabilities;
use crate::snapshot::{RegHive, SnapshotStore};
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[derive(Debug, Clone, Deserialize)]
pub struct CttRegEntry {
    pub path: String,
    pub name: String,
    #[serde(rename = "type")]
    pub reg_type: String,
    pub value: String,
    pub original_value: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CttServiceEntry {
    pub name: String,
    pub startup_type: String,
    #[allow(dead_code)]
    pub original_type: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CttTaskEntry {
    pub name: String,
    pub state: String,
    #[allow(dead_code)]
    pub original_state: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CttTweakDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub registry: Vec<CttRegEntry>,
    pub service: Vec<CttServiceEntry>,
    pub scheduled_task: Vec<CttTaskEntry>,
    pub invoke_script: Vec<String>,
    pub undo_script: Vec<String>,
}

pub fn load_ctt_tweaks() -> Vec<CttTweakDef> {
    let raw = include_str!("../../assets/ctt/tweaks_clean.json");
    serde_json::from_str(raw).expect("embedded tweaks_clean.json must be valid")
}

pub fn load_ctt_presets() -> HashMap<String, Vec<String>> {
    let raw = include_str!("../../assets/ctt/preset.json");
    let raw_map: HashMap<String, Vec<String>> =
        serde_json::from_str(raw).expect("embedded preset.json must be valid");
    raw_map
        .into_iter()
        .filter(|(k, _)| matches!(k.as_str(), "Minimal" | "Standard" | "Advanced"))
        .collect()
}

pub fn snapshot_id_for_ctt(ctt_id: &str) -> String {
    format!("ctt_{ctt_id}")
}

fn parse_hive_and_subkey(full: &str) -> Option<(RegHive, String)> {
    let trimmed = full.trim();
    if let Some(rest) = trimmed.strip_prefix(r"HKLM:\").or_else(|| trimmed.strip_prefix(r"HKLM\")) {
        Some((RegHive::Hklm, rest.to_string()))
    } else if let Some(rest) = trimmed.strip_prefix(r"HKCU:\").or_else(|| trimmed.strip_prefix(r"HKCU\")) {
        Some((RegHive::Hkcu, rest.to_string()))
    } else if let Some(rest) = trimmed.strip_prefix(r"HKCR:\").or_else(|| trimmed.strip_prefix(r"HKCR\")) {
        Some((RegHive::Hkcr, rest.to_string()))
    } else if let Some(rest) = trimmed.strip_prefix(r"HKU:\").or_else(|| trimmed.strip_prefix(r"HKU\")) {
        Some((RegHive::Hku, rest.to_string()))
    } else {
        None
    }
}

fn startup_type_to_dword(s: &str) -> u32 {
    match s.trim().to_ascii_lowercase().as_str() {
        "automatic" => 2,
        "manual" => 3,
        "disabled" => 4,
        _ => 3,
    }
}

pub fn ctt_tweak_actions(tweak: &CttTweakDef) -> Result<Vec<DynAction>, String> {
    if tweak.id == "WPFAddUltPerf" {
        return Ok(vec![DynAction::PowerPlanMaxPerformance]);
    }
    if tweak.id == "WPFRemoveUltPerf" {
        return Ok(vec![DynAction::CommandPair {
            program: "powercfg".into(),
            apply_args: vec!["/setactive".into(), "381b4222-f694-41f0-9685-ff5bb260df2e".into()],
            revert_args: vec!["/list".into()],
        }]);
    }
    if tweak.id == "WPFOOSUbutton" || tweak.id == "WPFchangedns" {
        return Err(format!(
            "'{}' is interactive—use the 'Launch Official CTT WinUtil GUI' button to run it.",
            tweak.name
        ));
    }

    let mut actions = Vec::new();

    for r in &tweak.registry {
        let Some((hive, path)) = parse_hive_and_subkey(&r.path) else {
            continue;
        };
        if r.value == "<RemoveEntry>" {
            actions.push(DynAction::RegDeleteVal {
                hive,
                path,
                name: r.name.clone(),
            });
            continue;
        }
        if r.value == "None" && r.original_value == "None" {
            continue;
        }
        match r.reg_type.as_str() {
            "DWord" => {
                if let Ok(v) = r.value.trim().parse::<u32>() {
                    actions.push(DynAction::RegDword {
                        hive,
                        path,
                        name: r.name.clone(),
                        value: v,
                    });
                }
            }
            "QWord" => {
                if let Ok(v) = r.value.trim().parse::<u64>() {
                    actions.push(DynAction::RegQword {
                        hive,
                        path,
                        name: r.name.clone(),
                        value: v,
                    });
                }
            }
            _ => {
                actions.push(DynAction::RegString {
                    hive,
                    path,
                    name: r.name.clone(),
                    value: r.value.clone(),
                });
            }
        }
    }

    for s in &tweak.service {
        let start = startup_type_to_dword(&s.startup_type);
        actions.push(DynAction::ServiceStart {
            name: s.name.clone(),
            start,
            stop_now: start == 4,
        });
    }

    for t in &tweak.scheduled_task {
        let enabled = !t.state.eq_ignore_ascii_case("Disabled");
        actions.push(DynAction::ScheduledTaskState {
            path: t.name.clone(),
            enabled,
        });
    }

    for (idx, script) in tweak.invoke_script.iter().enumerate() {
        let undo = tweak
            .undo_script
            .get(idx)
            .cloned()
            .unwrap_or_else(|| "Write-Output 'CTT revert script not provided'".into());
        actions.push(DynAction::PowerShellPair {
            apply_script: script.clone(),
            revert_script: undo,
            note: format!("CTT script: {}", tweak.name),
        });
    }

    if actions.is_empty() {
        return Err(format!("No executable actions defined for '{}'", tweak.name));
    }

    Ok(actions)
}

pub fn apply_ctt_tweak_with_policy(
    tweak: &CttTweakDef,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
    preserve_existing_snapshot: bool,
) -> Result<(TweakResult, bool), String> {
    let actions = ctt_tweak_actions(tweak)?;
    let snap_id = snapshot_id_for_ctt(&tweak.id);
    let has_existing = preserve_existing_snapshot && store.load_snapshot(&snap_id).is_some();
    let (snap, res) = apply_dyn_actions(&snap_id, &format!("[CTT] {}", tweak.name), &actions, caps, dry_run)?;
    if !has_existing {
        store.save_snapshot(&snap)?;
    }
    Ok((res, has_existing))
}

pub fn apply_ctt_tweak(
    tweak: &CttTweakDef,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> Result<TweakResult, String> {
    apply_ctt_tweak_with_policy(tweak, caps, store, dry_run, false).map(|(res, _)| res)
}

pub fn revert_ctt_tweak(
    tweak: &CttTweakDef,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> Result<TweakResult, String> {
    let snap_id = snapshot_id_for_ctt(&tweak.id);
    let snap = store
        .load_snapshot(&snap_id)
        .ok_or_else(|| format!("No saved rollback snapshot found for CTT tweak '{}'.", tweak.name))?;
    let res = revert_snapshot(&snap, caps, dry_run)?;
    store.remove_snapshot(&snap_id);
    Ok(res)
}

pub fn extract_ctt_winutil_script(store: &SnapshotStore) -> Result<PathBuf, String> {
    let dir = store.data_dir().join("ctt");
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let script_path = dir.join("winutil.ps1");
    let bytes = include_bytes!("../../assets/ctt/winutil.ps1");
    fs::write(&script_path, bytes).map_err(|e| format!("Failed writing winutil.ps1: {e}"))?;
    Ok(script_path)
}

pub fn launch_official_ctt_winutil(store: &SnapshotStore) -> Result<PathBuf, String> {
    let script_path = extract_ctt_winutil_script(store)?;
    Command::new("powershell")
        .args([
            "-NoProfile",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
            script_path.to_string_lossy().as_ref(),
        ])
        .spawn()
        .map_err(|e| format!("Failed launching CTT WinUtil PowerShell window: {e}"))?;
    Ok(script_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ctt_catalog_and_presets_load_and_dry_run() {
        let tweaks = load_ctt_tweaks();
        assert_eq!(tweaks.len(), 69);

        let presets = load_ctt_presets();
        assert!(presets.contains_key("Minimal"));
        assert!(presets.contains_key("Standard"));
        assert!(presets.contains_key("Advanced"));

        let tmp = std::env::temp_dir().join(format!("hone_rs_ctt_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());

        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 19045,
            is_win10_or_less: true,
            ..Default::default()
        };

        let mut executable_count = 0;
        for t in &tweaks {
            if ctt_tweak_actions(t).is_ok() {
                executable_count += 1;
                let res = apply_ctt_tweak(t, &caps, &store, true).unwrap();
                assert!(res.dry_run);
                let rev = revert_ctt_tweak(t, &caps, &store, true).unwrap();
                assert!(rev.dry_run);
            }
        }
        assert!(executable_count >= 64);

        let extracted = extract_ctt_winutil_script(&store).unwrap();
        assert!(extracted.exists());
        assert!(fs::metadata(&extracted).unwrap().len() > 1_000_000);

        let _ = fs::remove_dir_all(&tmp);
    }
}
