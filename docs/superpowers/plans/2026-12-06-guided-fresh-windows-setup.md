# Guided Fresh-Windows Gaming Setup Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Add a step-by-step Guided Fresh-Windows Setup workflow (`Guided Setup` tab + `--guide` CLI) that walks users from a clean Windows install through safety backups, hardware-aware driver installation, essential tweaks, good-to-have gaming tweaks, power-user tuning, and increasingly niche/high-risk tweaks in safe dependency order.

**Architecture:** Introduce a pure-Rust `src/guide.rs` module holding the 6 ordered phases, hardware-aware driver/safety checklists, and 100% coverage of all 98 native catalog IDs plus key CTT safety tweaks. Persist checklist and phase progress on `AppState` in `src/model.rs` using `#[serde(default)]` for backwards compatibility, wire the guided stepper UI into `src/ui.rs` (reusing existing `start_toggle`, `start_builtin_preset`, `start_ctt_toggle`, and modal confirmation flows), and expose `--guide` status/roadmap output in `src/cli.rs`.

**Tech Stack:** Rust (2021 edition), `eframe`/`egui` 0.31, `serde`/`serde_json`, Windows target (`winreg`, `ShellExecuteW` / `explorer.exe` / `mmc.exe` / `powershell`). Note: on Linux dev hosts, compile/test with `cargo test --target x86_64-pc-windows-gnu` (via `x86_64-w64-mingw32-gcc` + `wine`) or directly on Windows.

**Spec:** User request in session — guide fresh-Windows gaming users step-by-step: (1) pre-flight safety & restore point, (2) drivers & runtimes first, (3) essential tweaks, (4) good-to-have tweaks, (5) power-user tuning, and (6) increasingly niche/risky tweaks.

## Global Constraints

- Preserve all 98 native optimizations in `assets/optimizations.json` and 69 CTT tweaks in `assets/ctt/tweaks_clean.json`; every native optimization must appear in exactly one guided phase (Phases 3–6) with zero duplicates or missing IDs.
- Maintain backwards compatibility with existing `%LOCALAPPDATA%\HoneRS\state.json` files via `#[serde(default)]` on new `AppState` fields.
- Never bypass existing `check_apply_preconditions`, `pending_modal` (`Expert`/`Advanced` and `show_acknowledgement`), `dry_run_mode`, or `SnapshotStore` rollback recording when applying tweaks from the Guide.
- Do not enable one-click "Apply All" batch execution on Phase 6 (Niche / High-Risk) tweaks; high-risk/niche tweaks must be reviewed and toggled individually.
- All quick-launch driver/Windows utilities must be non-destructive, user-triggered actions that respect `dry_run_mode` in logs/banners when simulated.

## Review Focus

- Legacy `state.json` missing `completed_guide_steps` and `active_guide_phase` must deserialize cleanly without resetting `applied_ids` or `saved_presets` (pinned in Task 1).
- Corrupted or out-of-range `active_guide_phase` (e.g. `99`) must clamp safely to `0..GUIDE_PHASES.len()` instead of panicking on index access (pinned in Task 2 and Task 4).
- Applying `iMXahycT` (Disable Windows Automatic Updates) or `1crDlNK8` (Disable Driver Updates) before Phase 2 driver checklist steps are complete must surface a pre-driver warning so fresh-Windows users do not block driver installation (pinned in Task 2).
- Dual-GPU systems (e.g., Intel iGPU + NVIDIA dGPU) must generate driver checklist items for every detected GPU vendor and skip unsupported GPU/HDD tweaks cleanly during phase batch apply (pinned in Task 2 and Task 4).
- Brand-new users (`applied_ids` and `completed_guide_steps` both empty) default to `NavTab::Guide`, while returning users with existing state are not forced away from `NavTab::Optimizations` unless they click `Guided Setup` (pinned in Task 4).

---

### Task 1: Guided Setup Persistence in `AppState`

**Files:**
- Modify: `src/model.rs:125-139`
- Test: `src/model.rs:146-201`

**Interfaces:**
- Consumes: `serde::{Deserialize, Serialize}`, `std::collections::HashSet`
- Produces:
  - `AppState { ..., #[serde(default)] pub completed_guide_steps: HashSet<String>, #[serde(default)] pub active_guide_phase: usize }`

- [ ] **Step 1: Write the failing test in `src/model.rs`**

Add a unit test in `src/model::tests` verifying legacy JSON compatibility and round-trip serialization of the new fields:

```rust
#[test]
fn app_state_deserializes_legacy_json_and_persists_guide_progress() {
    let legacy_json = r#"{
        "applied_ids": ["5Q8oOtIH"],
        "pending_restart_ids": [],
        "dry_run_mode": true,
        "advanced_warning_acknowledged": false,
        "saved_presets": []
    }"#;
    let legacy: AppState = serde_json::from_str(legacy_json).unwrap();
    assert!(legacy.applied_ids.contains("5Q8oOtIH"));
    assert!(legacy.dry_run_mode);
    assert!(legacy.completed_guide_steps.is_empty());
    assert_eq!(legacy.active_guide_phase, 0);

    let mut updated = legacy;
    updated.completed_guide_steps.insert("driver_gpu_nvidia".to_string());
    updated.active_guide_phase = 2;
    let serialized = serde_json::to_string(&updated).unwrap();
    let roundtrip: AppState = serde_json::from_str(&serialized).unwrap();
    assert!(roundtrip.completed_guide_steps.contains("driver_gpu_nvidia"));
    assert_eq!(roundtrip.active_guide_phase, 2);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test app_state_deserializes_legacy_json_and_persists_guide_progress` (on Windows or `--target x86_64-pc-windows-gnu`)
Expected: FAIL with `no field completed_guide_steps on type AppState`

- [ ] **Step 3: Add `completed_guide_steps` and `active_guide_phase` to `AppState` in `src/model.rs`**

Add `#[serde(default)] pub completed_guide_steps: HashSet<String>` and `#[serde(default)] pub active_guide_phase: usize` to `AppState` so existing `state.json` files upgrade seamlessly.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test app_state_deserializes_legacy_json_and_persists_guide_progress`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/model.rs
git commit -m "feat(model): persist guided setup progress in AppState"
```

---

### Task 2: Ordered 6-Phase Guide Catalog & Hardware-Aware Driver Checklist

**Files:**
- Create: `src/guide.rs`
- Modify: `src/main.rs:1-15` (declare `mod guide;`)
- Test: `src/guide.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `crate::model::{OptimizationDef, SystemCapabilities}`, `crate::engine::ctt::CttTweakDef`
- Produces:
  - `pub enum GuidePhaseKey { SafetyBackup, DriversSetup, EssentialTweaks, GoodToHave, PowerUser, NicheExtreme }`
  - `pub enum GuideRiskLevel { Safe, Low, Moderate, High }`
  - `pub enum GuideQuickAction { ExportBaselineBackup, CreateRestorePoint, OpenWindowsUpdate, OpenDeviceManager, OpenSystemProtection, OpenUrl(&'static str) }`
  - `pub struct GuideChecklistItem { pub id: String, pub title: String, pub detail: String, pub quick_action: Option<GuideQuickAction>, pub ctt_tweak_id: Option<&'static str> }`
  - `pub struct GuideTweakEntry { pub id: &'static str, pub tier_label: &'static str, pub note: &'static str }`
  - `pub struct GuidePhaseDef { pub step_number: usize, pub key: GuidePhaseKey, pub title: &'static str, pub subtitle: &'static str, pub why_this_order: &'static str, pub risk: GuideRiskLevel, pub allow_batch_apply: bool, pub tweak_entries: &'static [GuideTweakEntry] }`
  - `pub const GUIDE_PHASES: [GuidePhaseDef; 6]`
  - `pub fn clamp_guide_phase(index: usize) -> usize`
  - `pub fn checklist_for_phase(key: GuidePhaseKey, caps: &SystemCapabilities) -> Vec<GuideChecklistItem>`
  - `pub fn drivers_phase_completed(caps: &SystemCapabilities, completed_steps: &HashSet<String>) -> bool`
  - `pub fn should_warn_before_update_lock(opt_id: &str, caps: &SystemCapabilities, completed_steps: &HashSet<String>) -> Option<&'static str>`
  - `pub fn phase_completion(phase: &GuidePhaseDef, catalog: &[OptimizationDef], caps: &SystemCapabilities, applied_ids: &HashSet<String>, completed_steps: &HashSet<String>) -> (usize, usize)`

Exact phase-to-tweak ordering (all 98 native catalog IDs partitioned in increasing niche/risk order):
- **Phase 1 (`SafetyBackup`)**: Checklist only — Verify Admin privileges, Export Baseline Backup JSON (`ExportBaselineBackup`), Create System Restore Point (`ctt_tweak_id: Some("WPFTweaksRestorePoint")` / `CreateRestorePoint`), Confirm OS & GPU detection (`SystemCapabilities`).
- **Phase 2 (`DriversSetup`)**: Hardware-aware checklist via `checklist_for_phase(DriversSetup, caps)` — Finish initial Windows Updates (`OpenWindowsUpdate`), Install Motherboard Chipset Drivers (`OpenDeviceManager`), Install GPU driver(s) dynamically per `caps.has_nvidia` (NVIDIA GeForce / App + DDU note, `OpenUrl("https://www.nvidia.com/Download/index.aspx")`), `caps.has_amd` (AMD Adrenalin, `OpenUrl("https://www.amd.com/en/support")`), `caps.has_intel_gpu` (Intel Graphics / Arc, `OpenUrl("https://www.intel.com/content/www/us/en/download-center/home.html")`), Install Audio & LAN/Wi-Fi drivers (`OpenDeviceManager`), Install Visual C++ AIO & DirectX Runtimes (`OpenUrl("https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist")`).
- **Phase 3 (`EssentialTweaks`, `allow_batch_apply: true`, `Safe`)** — 12 core baseline tweaks:
  `pwr_throt01`, `k6ad89bg`, `5Q8oOtIH`, `3WwEZo0M`, `wjk2yias`, `4CK4ySOv`, `fst_strt01`, `tKM21cdI`, `vuhb28o8`, `7cOugH6F`, `ENLA3R1v`, `net_pwr001` (plus Phase 3 optional CTT checklist items for `WPFTweaksTelemetry`, `WPFTweaksConsumerFeatures`, `WPFTweaksWPBT`).
- **Phase 4 (`GoodToHave`, `allow_batch_apply: true`, `Low`)** — 22 competitive gaming & QoL tweaks:
  `NuWCOu4K`, `ehOxENN4`, `9fg3h5sr`, `QDMUbWag`, `r4mf7nte`, `bET8y0aD`, `cpu_park01`, `cpu_boost01`, `gpu_mpo001`, `YAnVLycP`, `XLSEdxVW`, `istk0001`, `PE9bgwi0`, `z90xk5at`, `tRKUtRGu`, `3t0h7gxy`, `e2BzuKOD`, `co7irvci`, `bAK0k9Cd`, `X3M8P5kQ`, `4lbijo1s`, `mi3edaf9`.
- **Phase 5 (`PowerUser`, `allow_batch_apply: false`, `Moderate`)** — 16 hardware/workload-sensitive tweaks:
  `oPu4x2Ef`, `RqbxUufM`, `thm_throt01`, `tmr_res001`, `mem_comp01`, `A9kR7mQe`, `xvbucgf2`, `lZkyBm0w`, `9C0X9LiC`, `Ug4IxWMf`, `DM9dsxiF`, `uycq83fy`, `uax9Y8Ty`, `u4P9s6Lm`, `OVmpBwHD`, `D6Q1F8uZ`.
- **Phase 6 (`NicheExtreme`, `allow_batch_apply: false`, `High`)** — 48 tweaks grouped by increasing `tier_label`:
  1. `"Tier 1: Specialized Tuning"` (`segh0003`, `HDnWSARJ`, `9iomolwm`, `ctfmon26`, `VbOudb5I`, `U2T5B8pX`, `prgc3ohm`, `irsws4c4`, `ha5sft34`)
  2. `"Tier 2: Update & Privacy Locks"` (`gdid2026`, `kX2f7A9M`, `eea0p7xz`, `vxlrldeq`, `eW9ePZyc`, `1crDlNK8`, `iMXahycT`)
  3. `"Tier 3: Security & OS Stripping"` (`boywrotd`, `GVENRCnG`, `uuBdJmZg`, `P5L3Q8wN`, `V5L3S8kH`, `0m4cgflh`, `6r5xk7sb`, `a6xuekjx`, `012p0r0x`)
  4. `"Tier 4: Niche Shell & Boot Removals"` (`r01odzd9`, `cgcg315u`, `1uqq6b4x`, `nrflzg6z`, `uxMCjeFx`, `gx5vkld5`, `bhixaibk`, `up9wiW80`, `smwe5jff`, `ijn0qyv9`, `ddfmnd4x`, `A1y48HXQ`, `HpV3uIvW`, `eeonbkv7`, `VAipoxBx`, `kHfXNuV9`, `hac9fl1v`, `9s7QXRMh`, `8pIEhLlF`, `DQ1beeJb`, `eSdLihZR`, `vbz0p0ii`, `2NCoz42m`).

- [ ] **Step 1: Write the failing tests for `guide.rs`**

Create `src/guide.rs` with stub declarations and tests covering 100% catalog coverage, dependency order, multi-GPU driver checklists, phase clamping, and pre-driver update-lock warnings:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ctt::load_ctt_tweaks;
    use crate::model::load_catalog;
    use std::collections::HashMap;

    #[test]
    fn guide_covers_all_98_optimizations_in_dependency_order() {
        let catalog = load_catalog();
        let ctt = load_ctt_tweaks();
        let cat_map: HashMap<&str, &OptimizationDef> =
            catalog.iter().map(|o| (o.id.as_str(), o)).collect();
        let ctt_ids: HashSet<&str> = ctt.iter().map(|t| t.id.as_str()).collect();

        let mut seen = HashMap::new();
        let mut flat_pos = 0usize;
        for phase in &GUIDE_PHASES {
            for entry in phase.tweak_entries {
                assert!(cat_map.contains_key(entry.id), "Unknown ID {}", entry.id);
                assert!(seen.insert(entry.id, flat_pos).is_none(), "Duplicate ID {}", entry.id);
                flat_pos += 1;
            }
            for item in checklist_for_phase(phase.key, &SystemCapabilities::default()) {
                if let Some(cid) = item.ctt_tweak_id {
                    assert!(ctt_ids.contains(cid), "Unknown CTT ID {}", cid);
                }
            }
        }
        assert_eq!(seen.len(), catalog.len(), "Every native optimization must belong to a guide phase");

        for (id, pos) in &seen {
            for dep in &cat_map[id].depends_on {
                let dep_pos = seen.get(dep.as_str()).expect("Dependency must exist in guide");
                assert!(dep_pos < pos, "Dependency {} must appear before {}", dep, id);
            }
        }
        assert!(!GUIDE_PHASES[5].allow_batch_apply);
    }

    #[test]
    fn driver_checklist_adapts_to_gpus_and_warns_before_update_locks() {
        let dual_gpu = SystemCapabilities {
            has_nvidia: true,
            has_intel_gpu: true,
            ..Default::default()
        };
        let items = checklist_for_phase(GuidePhaseKey::DriversSetup, &dual_gpu);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert!(ids.contains(&"driver_gpu_nvidia"));
        assert!(ids.contains(&"driver_gpu_intel"));
        assert!(!ids.contains(&"driver_gpu_amd"));

        let mut done = HashSet::new();
        assert!(!drivers_phase_completed(&dual_gpu, &done));
        assert!(should_warn_before_update_lock("iMXahycT", &dual_gpu, &done).is_some());
        assert!(should_warn_before_update_lock("1crDlNK8", &dual_gpu, &done).is_some());
        assert!(should_warn_before_update_lock("5Q8oOtIH", &dual_gpu, &done).is_none());

        for item in &items {
            done.insert(item.id.clone());
        }
        assert!(drivers_phase_completed(&dual_gpu, &done));
        assert!(should_warn_before_update_lock("iMXahycT", &dual_gpu, &done).is_none());
        assert_eq!(clamp_guide_phase(99), GUIDE_PHASES.len() - 1);
    }
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test guide`
Expected: FAIL (unimplemented module/functions)

- [ ] **Step 3: Implement `GUIDE_PHASES`, `checklist_for_phase`, `drivers_phase_completed`, `should_warn_before_update_lock`, `clamp_guide_phase`, and `phase_completion` in `src/guide.rs` and register `mod guide;` in `src/main.rs`**

Include fallback generic GPU driver step if none of `has_nvidia`/`has_amd`/`has_intel_gpu` were detected (`driver_gpu_generic`), and compute `phase_completion` from checklist items for Phases 1–2 and supported tweak items (`caps.supports_optimization`) for Phases 3–6.

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test guide`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/guide.rs src/main.rs
git commit -m "feat(guide): define 6-phase fresh-Windows setup catalog and driver checklists"
```

---

### Task 3: Non-Destructive Guided Quick Actions

**Files:**
- Modify: `src/guide.rs`
- Test: `src/guide.rs` (`#[cfg(test)] mod tests`)

**Interfaces:**
- Consumes: `crate::guide::GuideQuickAction`, `crate::snapshot::SnapshotStore`, `crate::model::AppState`, `crate::checks::CREATE_NO_WINDOW`
- Produces:
  - `pub struct QuickActionCommand { pub program: &'static str, pub args: Vec<&'static str>, pub description: &'static str }`
  - `pub fn quick_action_command(action: &GuideQuickAction) -> Option<QuickActionCommand>`
  - `pub fn execute_quick_action(action: &GuideQuickAction, store: &SnapshotStore, state: &AppState, dry_run: bool) -> Result<String, String>`

- [ ] **Step 1: Write the failing test in `src/guide.rs`**

```rust
#[test]
fn quick_actions_resolve_safe_commands_and_respect_dry_run() {
    assert_eq!(
        quick_action_command(&GuideQuickAction::OpenWindowsUpdate).unwrap().program,
        "explorer.exe"
    );
    assert_eq!(
        quick_action_command(&GuideQuickAction::OpenDeviceManager).unwrap().args,
        vec!["devmgmt.msc"]
    );
    assert_eq!(
        quick_action_command(&GuideQuickAction::OpenSystemProtection).unwrap().program,
        "SystemPropertiesProtection.exe"
    );
    assert!(quick_action_command(&GuideQuickAction::ExportBaselineBackup).is_none());

    let tmp = std::env::temp_dir().join(format!("hone_rs_guide_qa_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&tmp);
    let store = SnapshotStore::with_dir(tmp.clone());
    let state = AppState::default();

    let dry_msg = execute_quick_action(&GuideQuickAction::OpenDeviceManager, &store, &state, true).unwrap();
    assert!(dry_msg.contains("DRY-RUN"));

    let backup_msg = execute_quick_action(&GuideQuickAction::ExportBaselineBackup, &store, &state, false).unwrap();
    assert!(backup_msg.contains("Exported baseline backup"));

    let _ = std::fs::remove_dir_all(&tmp);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test quick_actions_resolve_safe_commands_and_respect_dry_run`
Expected: FAIL (`quick_action_command` / `execute_quick_action` not found)

- [ ] **Step 3: Implement `quick_action_command` and `execute_quick_action` in `src/guide.rs`**

Map `OpenWindowsUpdate` -> `explorer.exe ms-settings:windowsupdate`, `OpenDeviceManager` -> `mmc.exe devmgmt.msc`, `OpenSystemProtection` -> `SystemPropertiesProtection.exe`, `OpenUrl(url)` -> `explorer.exe <url>` (only `https://` URLs), `CreateRestorePoint` -> `powershell.exe -NoProfile -NonInteractive -Command "Checkpoint-Computer -Description 'Hone-RS Pre-Optimization' -RestorePointType 'MODIFY_SETTINGS'"`, and `ExportBaselineBackup` -> `store.export_full_backup(state)`. When `dry_run` is true for external launches, return `"DRY-RUN: Would run ..."` without spawning.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test quick_actions_resolve_safe_commands_and_respect_dry_run`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/guide.rs
git commit -m "feat(guide): add non-destructive quick-launch and backup actions"
```

---

### Task 4: Guided Setup UI Tab (`NavTab::Guide`)

**Files:**
- Modify: `src/ui.rs:20-28`, `src/ui.rs:97-141`, `src/ui.rs:502-530`, `src/ui.rs:583-589`, add `render_guide` method in `src/ui.rs`
- Test: `src/ui.rs:1379-1445`

**Interfaces:**
- Consumes: `crate::guide::{GUIDE_PHASES, GuidePhaseKey, GuideRiskLevel, checklist_for_phase, clamp_guide_phase, drivers_phase_completed, execute_quick_action, phase_completion, should_warn_before_update_lock}`
- Produces:
  - `NavTab::Guide` variant + `"Guided Setup"` sidebar button
  - `fn default_initial_tab(state: &AppState) -> NavTab`
  - `fn phase_batch_tweak_ids(phase: &GuidePhaseDef, catalog: &[OptimizationDef], caps: &SystemCapabilities, applied_ids: &HashSet<String>) -> Vec<&'static str>`

- [ ] **Step 1: Write the failing test in `src/ui.rs`**

```rust
#[test]
fn guide_ui_helpers_pick_landing_tab_and_filter_batch_ids() {
    let fresh = AppState::default();
    assert_eq!(default_initial_tab(&fresh), NavTab::Guide);

    let mut returning = AppState::default();
    returning.applied_ids.insert("5Q8oOtIH".into());
    assert_eq!(default_initial_tab(&returning), NavTab::Optimizations);

    let mut checked = AppState::default();
    checked.completed_guide_steps.insert("safety_backup_json".into());
    assert_eq!(default_initial_tab(&checked), NavTab::Optimizations);

    let cat = load_catalog();
    let caps = SystemCapabilities {
        is_admin: true,
        windows_build: 26100,
        is_win11: true,
        has_nvidia: true,
        ..Default::default()
    };
    let mut applied = HashSet::new();
    applied.insert("pwr_throt01".to_string());

    let p3_ids = phase_batch_tweak_ids(&GUIDE_PHASES[2], &cat, &caps, &applied);
    assert!(!p3_ids.contains(&"pwr_throt01"));
    assert!(p3_ids.contains(&"5Q8oOtIH"));

    let p4_ids = phase_batch_tweak_ids(&GUIDE_PHASES[3], &cat, &caps, &applied);
    assert!(p4_ids.contains(&"NuWCOu4K"));
    assert!(!p4_ids.contains(&"ehOxENN4")); // AMD skipped on NVIDIA-only PC

    assert!(phase_batch_tweak_ids(&GUIDE_PHASES[5], &cat, &caps, &applied).is_empty());
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test guide_ui_helpers_pick_landing_tab_and_filter_batch_ids`
Expected: FAIL (`NavTab::Guide`, `default_initial_tab`, `phase_batch_tweak_ids` undefined)

- [ ] **Step 3: Implement `NavTab::Guide` and `render_guide` in `src/ui.rs`**

1. Add `NavTab::Guide` and initialize `active_tab: default_initial_tab(&state)` in `HoneApp::new`.
2. Add `(NavTab::Guide, "Guided Setup")` first in the sidebar loop.
3. Implement `render_guide(&mut self, ctx: &egui::Context, ui: &mut egui::Ui)`:
   - Horizontal 6-step stepper bar showing `Step 1..6`, short label, and `done/total` badge; clicking any step updates `self.state.active_guide_phase` (clamped via `clamp_guide_phase`) and saves state.
   - Phase header showing title, risk badge (`Safe`/`Low`/`Moderate`/`High`), `why_this_order`, and `Previous Step` / `Next Step` buttons.
   - If `phase.key == GuidePhaseKey::NicheExtreme` and `!drivers_phase_completed(&self.caps, &self.state.completed_guide_steps)`, show an amber guardrail banner warning the user to finish Phase 2 drivers before locking Windows/Driver updates.
   - Render checklist cards (`checklist_for_phase`) with persisted checkboxes (`completed_guide_steps`), quick-action buttons (`execute_quick_action`), or CTT action toggles (`WPFTweaksRestorePoint`, `WPFTweaksTelemetry`, etc.) via `start_ctt_toggle`.
   - For Phases 3–4 (`allow_batch_apply == true`), provide `"Apply Remaining Step Tweaks"` button wired to `start_builtin_preset` using a leaked/static-free helper or `start_guide_batch` using `Vec<&'static str>`.
   - For Phases 3–6, render each `GuideTweakEntry` grouped by `tier_label` (showing `tier_label` headers in Phase 6 so increasing niche-ness is visually clear), reusing `start_toggle` (which preserves modals & preconditions) and `Inspect Logic`; also surface `should_warn_before_update_lock` inline when applicable.

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test guide_ui_helpers_pick_landing_tab_and_filter_batch_ids`
Expected: PASS

- [ ] **Step 5: Commit**

```bash
git add src/ui.rs
git commit -m "feat(ui): add 6-step Guided Setup walkthrough tab"
```

---

### Task 5: CLI `--guide` Roadmap & Progress Output

**Files:**
- Modify: `src/cli.rs:10-120`, `src/cli.rs:137-434`
- Test: `src/cli.rs:437-491`

**Interfaces:**
- Consumes: `crate::guide::{GUIDE_PHASES, checklist_for_phase, phase_completion}`
- Produces:
  - `CliCommand::Guide { json: bool }`
  - `pub fn build_guide_report(catalog: &[OptimizationDef], caps: &SystemCapabilities, state: &AppState) -> Vec<GuidePhaseReport>` (serializable for `--json` and formatted for text output)

- [ ] **Step 1: Write the failing test in `src/cli.rs`**

```rust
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
    let state = AppState::default();
    let report = build_guide_report(&cat, &caps, &state);
    assert_eq!(report.len(), 6);
    assert_eq!(report[0].step, 1);
    assert_eq!(report[1].step, 2);
    assert!(report[1].checklist.iter().any(|c| c.id == "driver_gpu_amd"));
    assert_eq!(report[5].step, 6);
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test cli_parses_guide_and_builds_ordered_report`
Expected: FAIL (`CliCommand::Guide` and `build_guide_report` undefined)

- [ ] **Step 3: Implement `--guide` in `src/cli.rs`**

Add `--guide` to `has_cli_command`, `parse_cli`, `print_help`, and `run_cli`, outputting the 6 ordered phases, driver checklist for detected hardware, and current `done / total` counts in plain text or `--json`.

- [ ] **Step 4: Run full test suite to verify everything passes**

Run: `cargo test` (or `cargo test --target x86_64-pc-windows-gnu` on Linux with Wine)
Expected: All unit tests across `model`, `guide`, `presets`, `cli`, `ui`, `engine` PASS.

- [ ] **Step 5: Commit**

```bash
git add src/cli.rs
git commit -m "feat(cli): add --guide roadmap and progress output"
```

---

## Self-Review

1. **Spec coverage:**
   - Fresh Windows step-by-step guidance -> Tasks 1, 2, 4, 5 (`NavTab::Guide` defaults on fresh install).
   - Safety / backup before tweaking -> Task 2 (Phase 1) + Task 3 (`ExportBaselineBackup`, `CreateRestorePoint`).
   - First drivers -> Task 2 (`DriversSetup` hardware-aware GPU/chipset/audio/network/runtime checklist) + Task 3 (`OpenWindowsUpdate`, `OpenDeviceManager`, vendor driver links) + update-lock pre-driver warning.
   - Essential tweaks -> good-to-have -> power user -> increasingly niche tweaks in proper order -> Task 2 (`GUIDE_PHASES[2..=5]`, 100% of 98 native tweaks ordered from safe essentials to Tier 1–4 niche/high-risk tweaks, dependency-checked).
2. **Step scan:** Every task has concrete file paths, exact signatures, runnable test assertions, and clear verification commands.
3. **Type consistency:** `AppState.completed_guide_steps`, `AppState.active_guide_phase`, `GUIDE_PHASES`, `GuidePhaseKey`, `GuideQuickAction`, `checklist_for_phase`, `phase_completion`, `clamp_guide_phase`, `should_warn_before_update_lock`, `execute_quick_action`, `NavTab::Guide`, and `CliCommand::Guide` match across Tasks 1–5.
4. **Review Focus coverage:** All 5 Review Focus conditions are explicitly pinned by unit tests in Tasks 1, 2, and 4.
5. **Proportion:** Concise signatures + exact assertions without duplicating full module implementations.
