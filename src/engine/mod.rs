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
}
