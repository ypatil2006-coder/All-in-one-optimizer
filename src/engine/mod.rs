pub mod advanced;
pub mod ctt;
pub mod executor;
pub mod expert;
pub mod free;
pub mod intermediate;
pub mod power_thermal;
pub mod recommended;
pub mod reset;

use crate::model::{OptimizationDef, SystemCapabilities};
use crate::snapshot::{OptimizationSnapshot, SnapshotStore};
use executor::{apply_actions, revert_snapshot, OpAction, TweakResult};
use std::collections::HashSet;

pub fn actions_for_id(id: &str) -> Option<Vec<OpAction>> {
    if id == reset::WINDOWS_RESET_ID {
        return Some(reset::build_windows_stock_reset_actions());
    }
    recommended::actions(id)
        .or_else(|| free::actions(id))
        .or_else(|| intermediate::actions(id))
        .or_else(|| expert::actions(id))
        .or_else(|| advanced::actions(id))
        .or_else(|| power_thermal::actions(id))
}

pub fn check_apply_preconditions(
    opt: &OptimizationDef,
    catalog: &[OptimizationDef],
    applied_ids: &HashSet<String>,
    caps: &SystemCapabilities,
) -> Result<(), String> {
    if !caps.supports_optimization(opt) {
        let failed: Vec<&str> = caps
            .check_summary(&opt.checks)
            .into_iter()
            .filter(|(_, ok)| !ok)
            .map(|(label, _)| label)
            .collect();
        return Err(format!(
            "Hardware/OS requirement not met ({}).",
            failed.join(", ")
        ));
    }

    for dep_id in &opt.depends_on {
        if !applied_ids.contains(dep_id) {
            let dep_name = catalog
                .iter()
                .find(|c| &c.id == dep_id)
                .map(|c| c.name.as_str())
                .unwrap_or(dep_id.as_str());
            return Err(format!(
                "Requires '{}' to be enabled first.",
                dep_name
            ));
        }
    }

    for inc_id in &opt.incompatible_with {
        if applied_ids.contains(inc_id) {
            let inc_name = catalog
                .iter()
                .find(|c| &c.id == inc_id)
                .map(|c| c.name.as_str())
                .unwrap_or(inc_id.as_str());
            return Err(format!(
                "Incompatible with currently active '{}'. Revert it first.",
                inc_name
            ));
        }
    }

    Ok(())
}

pub fn apply_optimization(
    opt: &OptimizationDef,
    catalog: &[OptimizationDef],
    applied_ids: &HashSet<String>,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> Result<TweakResult, String> {
    check_apply_preconditions(opt, catalog, applied_ids, caps)?;
    let actions = actions_for_id(&opt.id)
        .ok_or_else(|| format!("No handler registered for optimization '{}'", opt.id))?;
    let (snap, res) = apply_actions(opt, &actions, caps, dry_run)?;
    store.save_snapshot(&snap)?;
    Ok(res)
}

#[derive(Debug, Clone, Default)]
pub struct ReapplyResult {
    pub reapplied_count: usize,
    pub skipped_count: usize,
    pub preserved_snapshots: usize,
    pub errors: Vec<String>,
    pub needs_restart: bool,
}

/// Re-applies every tweak in `applied_ids` (both standard Hone-RS optimizations and CTT tweaks).
/// Preserves existing baseline rollback snapshots so Windows Update / driver drift fixes never
/// overwrite the user's original pre-optimization system state.
pub fn reapply_applied_tweaks(
    applied_ids: &HashSet<String>,
    catalog: &[OptimizationDef],
    ctt_tweaks: &[ctt::CttTweakDef],
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> ReapplyResult {
    let mut result = ReapplyResult::default();

    // Separate catalog IDs vs CTT IDs, skipping the synthetic stock reset sentinel.
    let mut pending_catalog: Vec<&OptimizationDef> = catalog
        .iter()
        .filter(|opt| opt.id != reset::WINDOWS_RESET_ID && applied_ids.contains(&opt.id))
        .collect();

    // Order dependencies first (no depends_on or all dependencies already processed).
    pending_catalog.sort_by(|a, b| a.depends_on.len().cmp(&b.depends_on.len()).then(a.order.cmp(&b.order)));

    let mut processed: HashSet<String> = HashSet::new();
    loop {
        let mut made_progress = false;
        let mut deferred = Vec::new();
        for opt in pending_catalog {
            let deps_satisfied = opt
                .depends_on
                .iter()
                .all(|d| processed.contains(d) || !applied_ids.contains(d));
            if !deps_satisfied {
                deferred.push(opt);
                continue;
            }
            made_progress = true;
            if let Err(err) = check_apply_preconditions(opt, catalog, applied_ids, caps) {
                result.skipped_count += 1;
                result.errors.push(format!("{}: {}", opt.name, err));
                processed.insert(opt.id.clone());
                continue;
            }
            let Some(actions) = actions_for_id(&opt.id) else {
                result.skipped_count += 1;
                processed.insert(opt.id.clone());
                continue;
            };
            let has_existing = store.load_snapshot(&opt.id).is_some();
            match apply_actions(opt, &actions, caps, dry_run) {
                Ok((snap, res)) => {
                    if has_existing {
                        result.preserved_snapshots += 1;
                    } else if let Err(e) = store.save_snapshot(&snap) {
                        result.errors.push(format!("{}: {}", opt.name, e));
                    }
                    result.reapplied_count += 1;
                    if opt.is_restart && !res.dry_run {
                        result.needs_restart = true;
                    }
                }
                Err(err) => result.errors.push(format!("{}: {}", opt.name, err)),
            }
            processed.insert(opt.id.clone());
        }
        if deferred.is_empty() {
            break;
        }
        if !made_progress {
            for opt in deferred {
                result.skipped_count += 1;
                result
                    .errors
                    .push(format!("{}: cyclic or unresolved dependency", opt.name));
            }
            break;
        }
        pending_catalog = deferred;
    }

    // Re-apply active CTT tweaks (`ctt_<id>`).
    for id in applied_ids {
        let Some(cid) = id.strip_prefix("ctt_") else {
            continue;
        };
        let Some(tweak) = ctt_tweaks.iter().find(|t| t.id == cid) else {
            result.skipped_count += 1;
            continue;
        };
        match ctt::apply_ctt_tweak_with_policy(tweak, caps, store, dry_run, true) {
            Ok((_, preserved)) => {
                result.reapplied_count += 1;
                if preserved {
                    result.preserved_snapshots += 1;
                }
            }
            Err(err) => result.errors.push(format!("[CTT] {}: {}", tweak.name, err)),
        }
    }

    result
}

pub fn revert_optimization(
    opt: &OptimizationDef,
    catalog: &[OptimizationDef],
    applied_ids: &HashSet<String>,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> Result<TweakResult, String> {
    // Prevent reverting a dependency while a dependent optimization is still active
    for other in catalog {
        if applied_ids.contains(&other.id) && other.depends_on.contains(&opt.id) {
            return Err(format!(
                "Cannot revert '{}' while '{}' depends on it. Revert '{}' first.",
                opt.name, other.name, other.name
            ));
        }
    }

    let snap: OptimizationSnapshot = store
        .load_snapshot(&opt.id)
        .ok_or_else(|| format!("No saved backup snapshot found for '{}'.", opt.name))?;

    let res = revert_snapshot(&snap, caps, dry_run)?;
    store.remove_snapshot(&opt.id);
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::load_catalog;

    #[test]
    fn all_98_catalog_items_have_handlers() {
        let catalog = load_catalog();
        assert_eq!(catalog.len(), 98, "Expected 98 catalog entries");
        for item in &catalog {
            let acts = actions_for_id(&item.id);
            assert!(
                acts.is_some() && !acts.as_ref().unwrap().is_empty(),
                "Missing or empty actions for {} ({})",
                item.name,
                item.id
            );
        }
    }

    #[test]
    fn dependency_and_conflict_rules_work() {
        let catalog = load_catalog();
        let boot_iface = catalog.iter().find(|c| c.id == "2NCoz42m").unwrap();
        let disable_timeout = catalog.iter().find(|c| c.id == "DQ1beeJb").unwrap();
        let caps = SystemCapabilities {
            is_admin: true,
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
        };

        let empty = HashSet::new();
        assert!(check_apply_preconditions(boot_iface, &catalog, &empty, &caps).is_err());

        let mut with_boot_logo = HashSet::new();
        with_boot_logo.insert("vbz0p0ii".to_string());
        assert!(check_apply_preconditions(boot_iface, &catalog, &with_boot_logo, &caps).is_ok());

        let mut with_reduce_timeout = HashSet::new();
        with_reduce_timeout.insert("8pIEhLlF".to_string());
        assert!(check_apply_preconditions(disable_timeout, &catalog, &with_reduce_timeout, &caps).is_err());
    }

    #[test]
    fn dry_run_apply_and_revert_succeeds_for_all_89_optimizations() {
        let catalog = load_catalog();
        let tmp = std::env::temp_dir().join(format!("hone_rs_engine_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());

        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 22631,
            is_win11: true,
            is_win10_or_less: true,
            has_nvidia: true,
            has_amd: true,
            has_intel_gpu: true,
            has_hdd: true,
            gpu_names: vec![],
            os_display: "Windows".into(),
            ..Default::default()
        };

        // Pre-seed dependency so dependent optimization can be applied in any order
        let mut applied = HashSet::new();
        let boot_logo = catalog.iter().find(|c| c.id == "vbz0p0ii").unwrap();
        apply_optimization(boot_logo, &catalog, &applied, &caps, &store, true).unwrap();
        applied.insert(boot_logo.id.clone());

        for item in &catalog {
            if item.id == "vbz0p0ii" {
                continue;
            }
            // Skip mutual conflict check when testing 8pIEhLlF vs DQ1beeJb sequentially
            let res = apply_optimization(item, &catalog, &applied, &caps, &store, true)
                .unwrap_or_else(|e| panic!("apply failed for {}: {}", item.name, e));
            assert!(res.dry_run);
            applied.insert(item.id.clone());

            // Revert immediately so conflicts/dependencies remain clean
            let rev = revert_optimization(item, &catalog, &applied, &caps, &store, true)
                .unwrap_or_else(|e| panic!("revert failed for {}: {}", item.name, e));
            assert!(rev.dry_run);
            applied.remove(&item.id);
        }

        let rev_logo = revert_optimization(boot_logo, &catalog, &applied, &caps, &store, true).unwrap();
        assert!(rev_logo.dry_run);

        // Verify reverse-dependency guard on revert
        let boot_iface = catalog.iter().find(|c| c.id == "2NCoz42m").unwrap();
        applied.insert(boot_logo.id.clone());
        applied.insert(boot_iface.id.clone());
        let blocked_rev = revert_optimization(boot_logo, &catalog, &applied, &caps, &store, true);
        assert!(blocked_rev.is_err());

        // Verify missing snapshot guard on revert
        let missing = revert_optimization(boot_iface, &catalog, &applied, &caps, &store, false);
        assert!(missing.is_err());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn reapply_applied_tweaks_preserves_existing_snapshots_and_handles_ctt() {
        let catalog = load_catalog();
        let ctt = ctt::load_ctt_tweaks();
        let tmp = std::env::temp_dir().join(format!("hone_rs_reapply_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());

        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 22631,
            is_win11: true,
            is_win10_or_less: true,
            has_nvidia: true,
            has_amd: false,
            has_intel_gpu: false,
            has_hdd: false,
            gpu_names: vec![],
            os_display: "Windows 11".into(),
            ..Default::default()
        };

        // Seed an original snapshot for vbz0p0ii with a distinct marker timestamp
        let boot_logo = catalog.iter().find(|c| c.id == "vbz0p0ii").unwrap();
        let sentinel_ts = "2020-01-01T00:00:00Z".to_string();
        store
            .save_snapshot(&OptimizationSnapshot {
                optimization_id: boot_logo.id.clone(),
                optimization_name: boot_logo.name.clone(),
                applied_at: sentinel_ts.clone(),
                actions: vec![],
            })
            .unwrap();

        let mut applied = HashSet::new();
        applied.insert("vbz0p0ii".to_string());
        applied.insert("2NCoz42m".to_string()); // depends on vbz0p0ii
        applied.insert("ctt_WPFTweaksTelemetry".to_string());
        applied.insert(reset::WINDOWS_RESET_ID.to_string()); // ignored sentinel

        let res = reapply_applied_tweaks(&applied, &catalog, &ctt, &caps, &store, true);
        assert!(res.errors.is_empty(), "Unexpected errors: {:?}", res.errors);
        assert_eq!(res.reapplied_count, 3);
        assert_eq!(res.preserved_snapshots, 1);

        // Baseline snapshot for vbz0p0ii must NOT be overwritten
        let loaded = store.load_snapshot("vbz0p0ii").unwrap();
        assert_eq!(loaded.applied_at, sentinel_ts);
        // Newly reapplied dependent without prior snapshot gets a fallback snapshot
        assert!(store.load_snapshot("2NCoz42m").is_some());
        assert!(store.load_snapshot("ctt_WPFTweaksTelemetry").is_some());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
