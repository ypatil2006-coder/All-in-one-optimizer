use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    Recommended,
    Free,
    Intermediate,
    Expert,
    Advanced,
}

impl Section {
    pub const ALL: [Section; 5] = [
        Section::Recommended,
        Section::Free,
        Section::Intermediate,
        Section::Expert,
        Section::Advanced,
    ];

    pub fn title(self) -> &'static str {
        match self {
            Section::Recommended => "Recommended",
            Section::Free => "Free",
            Section::Intermediate => "Intermediate",
            Section::Expert => "Expert",
            Section::Advanced => "Advanced",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Section::Recommended => "Proven optimizations that make your PC faster without changing how Windows works. Safe and balanced for most users.",
            Section::Free => "Safe tweaks that anyone can use. They make small, reliable improvements without changing anything under the hood.",
            Section::Intermediate => "Performance-focused tweaks that trade a bit of comfort for extra speed. They remove small background features to free up more power. Good for users who want more control.",
            Section::Expert => "Heavy optimizations for advanced users. These push the system further and can disable certain Windows functions.",
            Section::Advanced => "Experimental and risky. They can unlock serious performance or cause serious problems. Use only if you fully understand the risk.",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationDef {
    pub id: String,
    pub name: String,
    pub description: String,
    pub section: Section,
    pub order: u32,
    pub is_restart: bool,
    pub has_no_revert: bool,
    pub force_revert_skip: bool,
    pub show_acknowledgement: bool,
    pub acknowledgement_description: String,
    pub premium: bool,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
    pub checks: Vec<String>,
    pub depends_on: Vec<String>,
    pub incompatible_with: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SystemCapabilities {
    pub is_admin: bool,
    pub windows_build: u32,
    pub is_win11: bool,
    pub is_win10_or_less: bool,
    pub has_nvidia: bool,
    pub has_amd: bool,
    pub has_intel_gpu: bool,
    pub has_hdd: bool,
    pub gpu_names: Vec<String>,
    pub os_display: String,
    #[serde(default)]
    pub cpu_name: String,
    #[serde(default)]
    pub ram_total_gb: f32,
}

impl SystemCapabilities {
    pub fn is_win7_or_8(&self) -> bool {
        self.windows_build > 0 && self.windows_build < 10240
    }

    #[allow(dead_code)]
    pub fn is_win10(&self) -> bool {
        self.windows_build >= 10240 && self.windows_build < 22000
    }

    pub fn check_passes(&self, key: &str) -> bool {
        match key {
            "CheckNVIDIA" => self.has_nvidia,
            "CheckAMD" => self.has_amd,
            "CheckIntel" => self.has_intel_gpu,
            "CheckW11" => self.is_win11,
            "CheckW10AndLess" => self.is_win10_or_less,
            "CheckHDDPresent" => self.has_hdd,
            "CheckOldAltTab" => self.is_win11,
            _ => true,
        }
    }

    pub fn supports_optimization(&self, opt: &OptimizationDef) -> bool {
        opt.checks.iter().all(|c| self.check_passes(c))
    }

    pub fn check_summary(&self, checks: &[String]) -> Vec<(&'static str, bool)> {
        checks
            .iter()
            .map(|c| {
                let label = match c.as_str() {
                    "CheckNVIDIA" => "NVIDIA GPU",
                    "CheckAMD" => "AMD GPU",
                    "CheckIntel" => "Intel GPU",
                    "CheckW11" => "Windows 11",
                    "CheckW10AndLess" => "Windows 10 or older",
                    "CheckHDDPresent" => "HDD Drive",
                    "CheckOldAltTab" => "Classic Alt-Tab Eligible",
                    _ => "System Check",
                };
                (label, self.check_passes(c))
            })
            .collect()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserGuardrails {
    pub uses_printer: bool,
    pub uses_xbox_gamepass: bool,
    pub uses_onedrive: bool,
    pub plays_kernel_anticheat: bool,
    pub keep_security_protections: bool,
    pub uses_vpn: bool,
    pub is_laptop: bool,
}

impl Default for UserGuardrails {
    fn default() -> Self {
        Self {
            uses_printer: false,
            uses_xbox_gamepass: false,
            uses_onedrive: false,
            plays_kernel_anticheat: true,
            keep_security_protections: true,
            uses_vpn: false,
            is_laptop: false,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppState {
    pub applied_ids: HashSet<String>,
    pub pending_restart_ids: HashSet<String>,
    pub dry_run_mode: bool,
    pub advanced_warning_acknowledged: bool,
    pub saved_presets: Vec<UserPreset>,
    #[serde(default)]
    pub completed_guide_steps: HashSet<String>,
    #[serde(default)]
    pub active_guide_phase: usize,
    #[serde(default)]
    pub onboarding_completed: bool,
    #[serde(default)]
    pub baseline_backup_taken: bool,
    #[serde(default)]
    pub guardrails: UserGuardrails,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserPreset {
    pub name: String,
    pub optimization_ids: Vec<String>,
    pub created_at: String,
}

pub fn load_catalog() -> Vec<OptimizationDef> {
    let raw = include_str!("../assets/optimizations.json");
    serde_json::from_str(raw).expect("embedded optimizations.json must be valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_sections_and_checks_are_complete() {
        let cat = load_catalog();
        assert_eq!(cat.len(), 98);

        let count = |s: Section| cat.iter().filter(|o| o.section == s).count();
        assert_eq!(count(Section::Recommended), 15);
        assert_eq!(count(Section::Free), 35);
        assert_eq!(count(Section::Intermediate), 14);
        assert_eq!(count(Section::Expert), 20);
        assert_eq!(count(Section::Advanced), 14);

        let mut ids = HashSet::new();
        for o in &cat {
            assert!(ids.insert(o.id.clone()), "Duplicate ID {}", o.id);
            assert!(!o.name.trim().is_empty());
            assert!(!o.description.trim().is_empty());
        }

        let win11_nv = SystemCapabilities {
            is_admin: true,
            windows_build: 26100,
            is_win11: true,
            is_win10_or_less: false,
            has_nvidia: true,
            has_amd: false,
            has_intel_gpu: false,
            has_hdd: false,
            gpu_names: vec!["NVIDIA".into()],
            os_display: "Windows 11".into(),
            cpu_name: "Test CPU".into(),
            ram_total_gb: 32.0,
        };
        assert!(win11_nv.check_passes("CheckNVIDIA"));
        assert!(!win11_nv.check_passes("CheckAMD"));
        assert!(win11_nv.check_passes("CheckW11"));
        assert!(!win11_nv.check_passes("CheckW10AndLess"));

        let win7_nv = SystemCapabilities {
            windows_build: 7601,
            is_win11: false,
            is_win10_or_less: true,
            ..win11_nv.clone()
        };
        assert!(win7_nv.is_win7_or_8());
        assert!(!win7_nv.is_win10());
        assert!(win7_nv.check_passes("CheckW10AndLess"));
        assert!(!win7_nv.check_passes("CheckW11"));

        let amd_opt = cat.iter().find(|o| o.id == "ehOxENN4").unwrap();
        assert!(!win11_nv.supports_optimization(amd_opt));
        assert_eq!(win11_nv.check_summary(&amd_opt.checks), vec![("AMD GPU", false)]);
    }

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
}
