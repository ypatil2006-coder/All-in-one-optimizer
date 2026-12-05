use crate::engine::{apply_optimization, revert_optimization};
use crate::model::{OptimizationDef, SystemCapabilities};
use crate::snapshot::SnapshotStore;
use std::collections::HashSet;

#[derive(Debug, Clone)]
pub struct BuiltinPreset {
    pub key: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub description: &'static str,
    pub ids: &'static [&'static str],
}

pub const BUILTIN_PRESETS: [BuiltinPreset; 3] = [
    BuiltinPreset {
        key: "basic",
        title: "Basic",
        subtitle: "Safe Everyday & Light Gaming",
        description: "Low-risk visual, privacy, background-browser, and power-throttling tweaks with zero feature-breaking or security changes.",
        ids: &[
            "wjk2yias",     // Set Visual Effects For performance
            "4CK4ySOv",     // Disable Sticky Keys
            "co7irvci",     // Disable Storage Sense
            "7cOugH6F",     // Optimize Windows Explorer
            "e2BzuKOD",     // Enable Explorer Compact Mode
            "bAK0k9Cd",     // Optimize JPEG Wallpaper Quality
            "vuhb28o8",     // Optimize Browser Background
            "3WwEZo0M",     // Optimize Storage & Memory
            "pwr_throt01",  // Disable Windows Power Throttling
            "ENLA3R1v",     // Reduce Ads & Tracking
            "fst_strt01",   // Disable Fast Startup
            "X3M8P5kQ",     // Lock Theme & Icons
        ],
    },
    BuiltinPreset {
        key: "intermediate",
        title: "Intermediate",
        subtitle: "Competitive Gaming & Low Latency",
        description: "Includes Basic plus FPS/input lag tuning, network & NIC power-saving tweaks, GPU performance, CPU core parking & boost, MPO fix, Game Bar removal, and non-essential service cleanup.",
        ids: &[
            // Basic
            "wjk2yias",
            "4CK4ySOv",
            "co7irvci",
            "7cOugH6F",
            "e2BzuKOD",
            "bAK0k9Cd",
            "vuhb28o8",
            "3WwEZo0M",
            "pwr_throt01",
            "ENLA3R1v",
            "fst_strt01",
            "X3M8P5kQ",
            // Intermediate additions
            "5Q8oOtIH",     // Optimize FPS & Input Lag
            "NuWCOu4K",     // Optimize NVIDIA Performance (auto-skipped if not NVIDIA)
            "ehOxENN4",     // Optimize AMD GPU Settings (auto-skipped if not AMD)
            "9fg3h5sr",     // Optimize Radeon Control Panel Settings (auto-skipped if not AMD)
            "QDMUbWag",     // Optimize Integrated Intel GPU (auto-skipped if not Intel)
            "XLSEdxVW",     // Optimize Network Performance
            "net_pwr001",   // Disable Network Adapter Power Saving (EEE)
            "tKM21cdI",     // Disable Windows GameBar
            "k6ad89bg",     // Enable Maximum Performance Power Mode
            "bET8y0aD",     // Optimize Graphics Presentation Latency
            "istk0001",     // Disable Dynamic Interrupt Steering
            "cpu_park01",   // Disable CPU Core Parking
            "cpu_boost01",  // Set Processor Performance Boost to Aggressive
            "gpu_mpo001",   // Disable Multiplane Overlay (MPO)
            "YAnVLycP",     // Optimize Mouse
            "z90xk5at",     // Clean Taskbar, Start Menu and Search
            "PE9bgwi0",     // Disable Windows Services
        ],
    },
    BuiltinPreset {
        key: "max_performance",
        title: "Max Performance",
        subtitle: "Maximum FPS, Zero Throttling & Aggressive Debloat",
        description: "Includes Intermediate plus MSI mode, device affinities, thermal throttling active cooling, timer resolution / no dynamic tick, memory compression disable, VBS/Hyper-V & mitigations disable, fullscreen optimization disable, and background debloat.",
        ids: &[
            // Basic
            "wjk2yias",
            "4CK4ySOv",
            "co7irvci",
            "7cOugH6F",
            "e2BzuKOD",
            "bAK0k9Cd",
            "vuhb28o8",
            "3WwEZo0M",
            "pwr_throt01",
            "ENLA3R1v",
            "fst_strt01",
            "X3M8P5kQ",
            // Intermediate
            "5Q8oOtIH",
            "NuWCOu4K",
            "ehOxENN4",
            "9fg3h5sr",
            "QDMUbWag",
            "XLSEdxVW",
            "net_pwr001",
            "tKM21cdI",
            "k6ad89bg",
            "bET8y0aD",
            "istk0001",
            "cpu_park01",
            "cpu_boost01",
            "gpu_mpo001",
            "YAnVLycP",
            "z90xk5at",
            "PE9bgwi0",
            // Max Performance additions
            "RqbxUufM",     // Optimize Device Affinities
            "oPu4x2Ef",     // Optimize Message Signal Interrupts
            "9C0X9LiC",     // Reduce Windows Background Activity
            "Ug4IxWMf",     // Disable Hibernation
            "uax9Y8Ty",     // Enhance NVIDIA Privacy
            "thm_throt01",  // Disable Thermal Throttling & Enable Active Cooling
            "tmr_res001",   // Optimize Timer Resolution & Disable Dynamic Tick
            "mem_comp01",   // Disable Windows Memory Compression
            "A9kR7mQe",     // Maximize Receive and Transmit Buffer
            "boywrotd",     // Disable VBS & Hyper-V
            "GVENRCnG",     // Disable Mitigations
            "segh0003",     // Enable Modern Windows Memory Management
            "xvbucgf2",     // Disable Fullscreen Optimization
            "lZkyBm0w",     // Disable Superfetch (Sysmain) (auto-skipped if no HDD)
            "u4P9s6Lm",     // Disable NVIDIA Telemetry Components
            "DM9dsxiF",     // Disable Xbox
            "ctfmon26",     // Reduce Text Input Overhead
            "9iomolwm",     // Disable Browser Hardware Acceleration
        ],
    },
];

pub fn find_builtin_preset(query: &str) -> Option<&'static BuiltinPreset> {
    let q = query.trim().to_ascii_lowercase().replace([' ', '-'], "_");
    BUILTIN_PRESETS.iter().find(|p| p.key == q || p.title.to_ascii_lowercase() == query.trim().to_ascii_lowercase())
}

#[derive(Debug, Clone)]
pub struct BatchResult {
    pub applied_count: usize,
    pub skipped_count: usize,
    pub errors: Vec<String>,
    #[allow(dead_code)]
    pub newly_applied_ids: Vec<String>,
    pub needs_restart: bool,
}

pub fn apply_preset_batch(
    ids: &[&str],
    catalog: &[OptimizationDef],
    applied_ids: &mut HashSet<String>,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> BatchResult {
    let mut applied_count = 0;
    let mut skipped_count = 0;
    let mut errors = Vec::new();
    let mut newly_applied_ids = Vec::new();
    let mut needs_restart = false;

    for id in ids {
        if applied_ids.contains(*id) {
            skipped_count += 1;
            continue;
        }
        let Some(opt) = catalog.iter().find(|o| o.id == *id) else {
            skipped_count += 1;
            continue;
        };
        if !caps.supports_optimization(opt) {
            skipped_count += 1;
            continue;
        }
        match apply_optimization(opt, catalog, applied_ids, caps, store, dry_run) {
            Ok(res) => {
                applied_ids.insert(opt.id.clone());
                newly_applied_ids.push(opt.id.clone());
                if opt.is_restart && !res.dry_run {
                    needs_restart = true;
                }
                applied_count += 1;
            }
            Err(err) => {
                errors.push(format!("{}: {}", opt.name, err));
            }
        }
    }

    BatchResult {
        applied_count,
        skipped_count,
        errors,
        newly_applied_ids,
        needs_restart,
    }
}

pub fn revert_preset_batch(
    ids: &[&str],
    catalog: &[OptimizationDef],
    applied_ids: &mut HashSet<String>,
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> BatchResult {
    let mut applied_count = 0;
    let mut skipped_count = 0;
    let mut errors = Vec::new();
    let mut reverted_ids = Vec::new();

    for id in ids.iter().rev() {
        if !applied_ids.contains(*id) {
            skipped_count += 1;
            continue;
        }
        let Some(opt) = catalog.iter().find(|o| o.id == *id) else {
            skipped_count += 1;
            continue;
        };
        match revert_optimization(opt, catalog, applied_ids, caps, store, dry_run) {
            Ok(_) => {
                applied_ids.remove(&opt.id);
                reverted_ids.push(opt.id.clone());
                applied_count += 1;
            }
            Err(err) => {
                errors.push(format!("{}: {}", opt.name, err));
            }
        }
    }

    BatchResult {
        applied_count,
        skipped_count,
        errors,
        newly_applied_ids: reverted_ids,
        needs_restart: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::load_catalog;

    #[test]
    fn builtin_presets_reference_valid_ids_and_dry_run_cleanly() {
        let cat = load_catalog();
        let cat_ids: HashSet<&str> = cat.iter().map(|c| c.id.as_str()).collect();
        for p in &BUILTIN_PRESETS {
            for id in p.ids {
                assert!(cat_ids.contains(id), "Preset '{}' has unknown ID '{}'", p.title, id);
            }
        }
        assert!(find_builtin_preset("basic").is_some());
        assert!(find_builtin_preset("intermediate").is_some());
        assert!(find_builtin_preset("max performance").is_some());

        let tmp = std::env::temp_dir().join(format!("hone_rs_preset_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());

        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 19045,
            is_win10_or_less: true,
            has_nvidia: true,
            ..Default::default()
        };

        let mut applied = HashSet::new();
        let max_p = find_builtin_preset("max_performance").unwrap();
        let apply_res = apply_preset_batch(max_p.ids, &cat, &mut applied, &caps, &store, true);
        assert!(apply_res.errors.is_empty(), "Errors: {:?}", apply_res.errors);
        assert!(apply_res.applied_count > 35);
        assert!(apply_res.skipped_count > 0); // AMD/Intel/HDD skipped

        let rev_res = revert_preset_batch(max_p.ids, &cat, &mut applied, &caps, &store, true);
        assert!(rev_res.errors.is_empty());
        assert!(applied.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }
}
