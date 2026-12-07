use crate::model::{OptimizationDef, Section, SystemCapabilities, UserGuardrails};
use crate::presets::BUILTIN_PRESETS;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RiskLevel {
    Safe,
    TradeOff,
    Caution,
    HighRisk,
}

impl RiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            RiskLevel::Safe => "Safe",
            RiskLevel::TradeOff => "Trade-off",
            RiskLevel::Caution => "Caution",
            RiskLevel::HighRisk => "High Risk",
        }
    }
}

#[derive(Debug, Clone)]
pub struct GuidanceInfo {
    pub risk: RiskLevel,
    pub best_for: &'static str,
    pub impact_note: String,
}

pub fn classify_guidance(opt: &OptimizationDef) -> GuidanceInfo {
    let high_risk_ids = ["a6xuekjx", "6r5xk7sb", "0m4cgflh", "GVENRCnG"];
    if high_risk_ids.contains(&opt.id.as_str()) {
        return GuidanceInfo {
            risk: RiskLevel::HighRisk,
            best_for: "Isolated test/benchmark PCs only (reduces Windows security).",
            impact_note: if !opt.acknowledgement_description.is_empty() {
                opt.acknowledgement_description.clone()
            } else {
                "Weakens built-in Windows security protections. Keep off for daily use.".into()
            },
        };
    }

    let risk = if opt.section == Section::Advanced
        || opt.section == Section::Expert
        || opt.tags.iter().any(|t| t == "Experimental")
    {
        if opt.tags.iter().any(|t| t == "Feature Breaking") || opt.show_acknowledgement {
            RiskLevel::Caution
        } else if opt.section == Section::Advanced {
            RiskLevel::Caution
        } else {
            RiskLevel::TradeOff
        }
    } else if opt.tags.iter().any(|t| t == "Feature Breaking") || opt.show_acknowledgement {
        RiskLevel::TradeOff
    } else {
        RiskLevel::Safe
    };

    let best_for = match opt.id.as_str() {
        "pwr_throt01" | "5Q8oOtIH" | "XLSEdxVW" | "3WwEZo0M" => {
            "All gaming & productivity PCs — balanced latency and throughput gains."
        }
        "cpu_park01" | "cpu_boost01" | "k6ad89bg" | "thm_throt01" | "tmr_res001" => {
            "Desktop gaming PCs (increases idle power draw or fan speed on laptops)."
        }
        "gpu_mpo001" | "NuWCOu4K" | "ehOxENN4" | "9fg3h5sr" | "QDMUbWag" => {
            "Gamers experiencing frame pacing issues, alt-tab flicker, or GPU downclocking."
        }
        "boywrotd" => "Offline/non-kernel-anticheat gaming only (may break Vanguard/FACEIT).",
        "HpV3uIvW" => "Desktops without printers or PDF print drivers.",
        "DM9dsxiF" | "tKM21cdI" => "Gamers who do not use Xbox Game Pass, Party Chat, or Game Bar.",
        "uycq83fy" => "Users who do not sync files with Microsoft OneDrive.",
        "012p0r0x" => "PCs that never connect to VPNs (work, school, or privacy VPNs).",
        _ => match risk {
            RiskLevel::Safe => "Safe for almost all users; no core Windows features break.",
            RiskLevel::TradeOff => "Turns off an optional Windows feature in exchange for speed or clarity.",
            RiskLevel::Caution => "Advanced system change; review what changes before enabling.",
            RiskLevel::HighRisk => "Benchmark-only; not recommended for everyday machines.",
        },
    };

    let impact_note = if !opt.acknowledgement_description.is_empty() {
        opt.acknowledgement_description.clone()
    } else if opt.tags.iter().any(|t| t == "Feature Breaking") {
        "Disables or alters a built-in Windows feature. Easily reversible via Snapshot."
            .to_string()
    } else if opt.is_restart {
        "Safe and reversible; requires a PC restart to take full effect.".to_string()
    } else {
        "Applies cleanly with automatic pre-change snapshot backup.".to_string()
    };

    GuidanceInfo {
        risk,
        best_for,
        impact_note,
    }
}

pub fn guardrail_conflict(opt_id: &str, g: &UserGuardrails) -> Option<&'static str> {
    if g.uses_printer && opt_id == "HpV3uIvW" {
        return Some("Protected: you indicated you use a Printer / Scanner.");
    }
    if g.uses_xbox_gamepass && matches!(opt_id, "DM9dsxiF" | "tKM21cdI") {
        return Some("Protected: you indicated you use Xbox / Game Pass / Game Bar.");
    }
    if g.uses_onedrive && opt_id == "uycq83fy" {
        return Some("Protected: you indicated you use OneDrive cloud sync.");
    }
    if g.uses_vpn && opt_id == "012p0r0x" {
        return Some("Protected: you indicated you use a VPN.");
    }
    if g.plays_kernel_anticheat && matches!(opt_id, "boywrotd" | "GVENRCnG" | "a6xuekjx") {
        return Some("Protected: Kernel anti-cheats (Valorant/FACEIT) often require VBS/Security.");
    }
    if g.keep_security_protections
        && matches!(
            opt_id,
            "a6xuekjx" | "6r5xk7sb" | "0m4cgflh" | "GVENRCnG" | "iMXahycT" | "vxlrldeq"
        )
    {
        return Some("Protected: Security Guardrail keeps Defender, UAC, SmartScreen & updates active.");
    }
    if g.is_laptop
        && matches!(
            opt_id,
            "Ug4IxWMf" | "k6ad89bg" | "thm_throt01" | "tmr_res001" | "kHfXNuV9"
        )
    {
        return Some("Protected for Laptop: preserves battery life, hibernation, touch, and safe thermals.");
    }
    None
}

#[derive(Debug, Clone)]
pub struct GuidedPlan<'a> {
    #[allow(dead_code)]
    pub preset_key: &'static str,
    pub preset_title: &'static str,
    pub to_apply: Vec<&'a OptimizationDef>,
    pub already_active: Vec<&'a OptimizationDef>,
    pub protected: Vec<(&'a OptimizationDef, &'static str)>,
    #[allow(dead_code)]
    pub unsupported: Vec<&'a OptimizationDef>,
}

pub fn build_guided_plan<'a>(
    preset_key: &str,
    catalog: &'a [OptimizationDef],
    caps: &SystemCapabilities,
    guardrails: &UserGuardrails,
    applied_ids: &HashSet<String>,
) -> Option<GuidedPlan<'a>> {
    let preset = BUILTIN_PRESETS.iter().find(|p| p.key == preset_key)?;
    let mut to_apply = Vec::new();
    let mut already_active = Vec::new();
    let mut protected = Vec::new();
    let mut unsupported = Vec::new();

    for id in preset.ids {
        let Some(opt) = catalog.iter().find(|o| o.id == *id) else {
            continue;
        };
        if !caps.supports_optimization(opt) {
            unsupported.push(opt);
            continue;
        }
        if applied_ids.contains(&opt.id) {
            already_active.push(opt);
            continue;
        }
        if let Some(reason) = guardrail_conflict(&opt.id, guardrails) {
            protected.push((opt, reason));
            continue;
        }
        to_apply.push(opt);
    }

    Some(GuidedPlan {
        preset_key: preset.key,
        preset_title: preset.title,
        to_apply,
        already_active,
        protected,
        unsupported,
    })
}

pub fn optimization_health_summary(
    catalog: &[OptimizationDef],
    applied_ids: &HashSet<String>,
    guardrails: &UserGuardrails,
) -> (u32, &'static str, Vec<String>) {
    let rec_total = catalog.iter().filter(|o| o.section == Section::Recommended).count().max(1);
    let rec_active = catalog
        .iter()
        .filter(|o| o.section == Section::Recommended && applied_ids.contains(&o.id))
        .count();

    let mut warnings = Vec::new();
    for id in applied_ids {
        if let Some(reason) = guardrail_conflict(id, guardrails) {
            if let Some(opt) = catalog.iter().find(|o| &o.id == id) {
                warnings.push(format!("{}: {}", opt.name, reason));
            }
        }
    }

    let base_score = if applied_ids.is_empty() {
        25
    } else {
        let rec_pts = ((rec_active as f32 / rec_total as f32) * 55.0) as u32;
        let extra_pts = (applied_ids.len().min(30) as u32) * 2;
        (25 + rec_pts + extra_pts / 2).min(100)
    };
    let penalty = (warnings.len() as u32) * 15;
    let score = base_score.saturating_sub(penalty).min(100);

    let status = if !warnings.is_empty() {
        "Review Guardrail Warnings"
    } else if score >= 75 {
        "Well Optimized"
    } else if score >= 45 {
        "Partially Optimized"
    } else {
        "Stock / Baseline"
    };

    (score, status, warnings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::load_catalog;

    #[test]
    fn guardrails_protect_user_features_in_guided_plan() {
        let cat = load_catalog();
        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 19045,
            is_win10_or_less: true,
            has_nvidia: true,
            ..Default::default()
        };
        let guardrails = UserGuardrails {
            uses_printer: true,
            uses_xbox_gamepass: true,
            uses_onedrive: true,
            plays_kernel_anticheat: true,
            keep_security_protections: true,
            uses_vpn: true,
            is_laptop: true,
        };
        let applied = HashSet::new();

        let plan = build_guided_plan("max_performance", &cat, &caps, &guardrails, &applied).unwrap();
        let apply_ids: HashSet<&str> = plan.to_apply.iter().map(|o| o.id.as_str()).collect();
        // Laptop & anticheat & xbox & security tweaks must be protected out of to_apply
        assert!(!apply_ids.contains("boywrotd"));
        assert!(!apply_ids.contains("GVENRCnG"));
        assert!(!apply_ids.contains("DM9dsxiF"));
        assert!(!apply_ids.contains("tKM21cdI"));
        assert!(!apply_ids.contains("thm_throt01"));
        assert!(!apply_ids.contains("Ug4IxWMf"));
        assert!(!plan.protected.is_empty());

        let (score, _, _) = optimization_health_summary(&cat, &applied, &guardrails);
        assert_eq!(score, 25);
    }

    #[test]
    fn all_catalog_items_have_guidance() {
        let cat = load_catalog();
        for o in &cat {
            let g = classify_guidance(o);
            assert!(!g.best_for.is_empty());
            assert!(!g.impact_note.is_empty());
        }
    }
}
