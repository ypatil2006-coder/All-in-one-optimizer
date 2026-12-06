use super::theme::{
    card_frame, pill_badge, progress_bar, risk_badge, ACCENT_BLUE, ACCENT_ORANGE, AMBER_WARN,
    BG_CARD_ALT, BORDER_SUBTLE, GREEN_OK, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::checks::live_memory_usage;
use crate::engine::reset::reset_def;
use crate::guidance::{build_guided_plan, classify_guidance, optimization_health_summary};
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};

impl HoneApp {
    pub fn render_home(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let (mem_pct, mem_used, mem_total) = live_memory_usage();
        let (score, health_label, guardrail_warnings) =
            optimization_health_summary(&self.catalog, &self.state.applied_ids, &self.state.guardrails);

        let mut start_backup = false;
        let mut start_stock_reset = false;
        let mut apply_guided: Option<(&'static str, Vec<String>)> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            // Hero Header
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.label(
                        RichText::new("Guided PC Optimization")
                            .size(22.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.label(
                        RichText::new("Safe, transparent, step-by-step tuning with automatic rollback snapshots and personal guardrails.")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );
                });
            });
            ui.add_space(12.0);

            // Top Telemetry & Health Cards (2 columns)
            ui.columns(2, |cols| {
                // Left: Optimization Health Card
                card_frame(BORDER_SUBTLE).show(&mut cols[0], |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Optimization Health").size(15.0).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let badge_color = if !guardrail_warnings.is_empty() {
                                RED_DANGER
                            } else if score >= 75 {
                                GREEN_OK
                            } else {
                                ACCENT_ORANGE
                            };
                            pill_badge(ui, &format!("{score}/100 · {health_label}"), BG_CARD_ALT, badge_color);
                        });
                    });
                    ui.add_space(6.0);
                    let bar_color = if !guardrail_warnings.is_empty() {
                        AMBER_WARN
                    } else if score >= 75 {
                        GREEN_OK
                    } else {
                        ACCENT_ORANGE
                    };
                    progress_bar(ui, score as f32 / 100.0, bar_color, 8.0);
                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(format!(
                            "Active: {} tweaks  |  Safety Backup: {}  |  Pending Reboot: {}",
                            self.state.applied_ids.len(),
                            if self.state.baseline_backup_taken || !self.snapshots.is_empty() {
                                "Protected"
                            } else {
                                "Not taken yet"
                            },
                            self.state.pending_restart_ids.len()
                        ))
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                    );
                    if !guardrail_warnings.is_empty() {
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!("{} active tweak(s) conflict with your safety guardrails:", guardrail_warnings.len()))
                                .size(11.5)
                                .strong()
                                .color(AMBER_WARN),
                        );
                        for w in guardrail_warnings.iter().take(2) {
                            ui.label(RichText::new(format!("• {w}")).size(11.0).color(AMBER_WARN));
                        }
                    }
                });

                // Right: Live Hardware & OS Telemetry Card
                card_frame(BORDER_SUBTLE).show(&mut cols[1], |ui| {
                    ui.label(RichText::new("Detected System").size(15.0).strong().color(TEXT_PRIMARY));
                    ui.add_space(4.0);
                    ui.label(RichText::new(format!("OS: {}", self.caps.os_display)).size(12.0).color(TEXT_SECONDARY));
                    ui.label(RichText::new(format!("CPU: {}", self.caps.cpu_name)).size(12.0).color(TEXT_SECONDARY));
                    let gpu_text = if self.caps.gpu_names.is_empty() {
                        "Unknown".to_string()
                    } else {
                        self.caps.gpu_names.join(" · ")
                    };
                    ui.label(RichText::new(format!("GPU: {gpu_text}")).size(12.0).color(TEXT_SECONDARY));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(format!("RAM: {mem_used:.1} / {mem_total:.1} GB ({mem_pct}%)"))
                                .size(12.0)
                                .color(ACCENT_BLUE),
                        );
                    });
                    progress_bar(ui, (mem_pct as f32) / 100.0, ACCENT_BLUE, 6.0);
                });
            });

            ui.add_space(14.0);

            // STEP 1: Safety Net First
            card_frame(if self.state.baseline_backup_taken { GREEN_OK } else { ACCENT_ORANGE }).show(ui, |ui| {
                ui.horizontal(|ui| {
                    pill_badge(ui, "STEP 1", BG_CARD_ALT, ACCENT_ORANGE);
                    ui.label(RichText::new("Create Your Safety Net First").size(15.5).strong().color(TEXT_PRIMARY));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Reset Windows to Stock Defaults").color(Color32::WHITE))
                                    .fill(Color32::from_rgb(153, 27, 27)),
                            )
                            .clicked()
                        {
                            start_stock_reset = true;
                        }
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Export Safety Backup JSON").strong().color(Color32::BLACK))
                                    .fill(GREEN_OK),
                            )
                            .clicked()
                        {
                            start_backup = true;
                        }
                    });
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("Unlike other optimizers, every tweak automatically records your exact previous Windows registry/service state before applying. If earlier tools changed your PC, you can also reset Windows to stock Microsoft defaults first.")
                        .size(12.0)
                        .color(TEXT_SECONDARY),
                );
            });

            ui.add_space(10.0);

            // STEP 2: Tell Us How You Use Your PC (Guardrails)
            card_frame(BORDER_SUBTLE).show(ui, |ui| {
                ui.horizontal(|ui| {
                    pill_badge(ui, "STEP 2", BG_CARD_ALT, ACCENT_BLUE);
                    ui.label(RichText::new("Tell Us What You Use (Automatic Safety Guardrails)").size(15.5).strong().color(TEXT_PRIMARY));
                });
                ui.add_space(4.0);
                ui.label(
                    RichText::new("We automatically protect features you rely on so optimizations never accidentally break your printer, anti-cheat games, security, or laptop battery.")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
                ui.add_space(8.0);

                let mut changed = false;
                ui.columns(2, |cols| {
                    changed |= cols[0].checkbox(&mut self.state.guardrails.keep_security_protections, "Keep Windows Defender, SmartScreen, UAC & Updates ON (Recommended)").changed();
                    changed |= cols[0].checkbox(&mut self.state.guardrails.plays_kernel_anticheat, "I play Kernel Anti-Cheat games (Valorant, FACEIT, EA Anti-Cheat)").changed();
                    changed |= cols[0].checkbox(&mut self.state.guardrails.uses_printer, "I use a Printer / Scanner / PDF Print").changed();
                    changed |= cols[0].checkbox(&mut self.state.guardrails.uses_xbox_gamepass, "I use Xbox App / Game Pass / Game Bar").changed();

                    changed |= cols[1].checkbox(&mut self.state.guardrails.uses_onedrive, "I use Microsoft OneDrive cloud sync").changed();
                    changed |= cols[1].checkbox(&mut self.state.guardrails.uses_vpn, "I connect to a VPN (work, school, or privacy)").changed();
                    changed |= cols[1].checkbox(&mut self.state.guardrails.is_laptop, "This PC is a Laptop (preserve battery, hibernation & thermals)").changed();
                });

                if changed {
                    let _ = self.store.save_state(&self.state);
                }
            });

            ui.add_space(10.0);

            // STEP 3: Choose Comfort Level & Review Tailored Plan
            card_frame(BORDER_SUBTLE).show(ui, |ui| {
                ui.horizontal(|ui| {
                    pill_badge(ui, "STEP 3", BG_CARD_ALT, ACCENT_ORANGE);
                    ui.label(RichText::new("Choose Your Profile & Preview Exact Changes").size(15.5).strong().color(TEXT_PRIMARY));
                });
                ui.add_space(8.0);

                ui.columns(3, |cols| {
                    for (idx, (key, title, sub, accent)) in [
                        ("basic", "Basic (Safe)", "Everyday speed & zero breakage", GREEN_OK),
                        ("intermediate", "Intermediate (Gaming)", "Low latency, CPU boost, MPO & network", ACCENT_ORANGE),
                        ("max_performance", "Max Performance", "Aggressive FPS + thermal & timer tuning", RED_DANGER),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let selected = self.guided_profile == key;
                        let border = if selected { accent } else { BORDER_SUBTLE };
                        egui::Frame::NONE
                            .fill(if selected { BG_CARD_ALT } else { Color32::from_rgb(16, 20, 30) })
                            .stroke(Stroke::new(if selected { 1.5_f32 } else { 1.0_f32 }, border))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(egui::Margin::same(10))
                            .show(&mut cols[idx], |ui| {
                                ui.label(RichText::new(title).size(14.0).strong().color(TEXT_PRIMARY));
                                ui.label(RichText::new(sub).size(11.5).color(TEXT_MUTED));
                                ui.add_space(6.0);
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(if selected { "Selected" } else { "Preview Plan" })
                                                .strong()
                                                .color(if selected { Color32::BLACK } else { TEXT_PRIMARY }),
                                        )
                                        .fill(if selected { accent } else { Color32::from_rgb(33, 41, 58) }),
                                    )
                                    .clicked()
                                {
                                    self.guided_profile = key.to_string();
                                }
                            });
                    }
                });

                ui.add_space(10.0);
                if let Some(plan) = build_guided_plan(
                    &self.guided_profile,
                    &self.catalog,
                    &self.caps,
                    &self.state.guardrails,
                    &self.state.applied_ids,
                ) {
                    ui.horizontal_wrapped(|ui| {
                        pill_badge(ui, &format!("Ready to Apply: {}", plan.to_apply.len()), Color32::from_rgb(20, 83, 45), Color32::from_rgb(134, 239, 172));
                        pill_badge(ui, &format!("Already Active: {}", plan.already_active.len()), BG_CARD_ALT, ACCENT_BLUE);
                        pill_badge(ui, &format!("Protected by Guardrails: {}", plan.protected.len()), Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 211, 130));
                        pill_badge(ui, &format!("Unsupported Hardware/OS: {}", plan.unsupported.len()), BG_CARD_ALT, TEXT_MUTED);
                    });

                    ui.add_space(8.0);
                    if !plan.to_apply.is_empty() {
                        ui.label(RichText::new("What will be applied:").strong().size(12.5).color(TEXT_PRIMARY));
                        for opt in &plan.to_apply {
                            let g = classify_guidance(opt);
                            ui.horizontal_wrapped(|ui| {
                                risk_badge(ui, g.risk);
                                ui.label(RichText::new(&opt.name).strong().size(12.0).color(TEXT_PRIMARY));
                                ui.label(RichText::new(format!("— {}", g.impact_note)).size(11.5).color(TEXT_MUTED));
                            });
                        }
                    } else {
                        ui.label(RichText::new("All safe tweaks in this profile for your PC are already active!").color(GREEN_OK));
                    }

                    if !plan.protected.is_empty() {
                        ui.add_space(6.0);
                        ui.label(RichText::new("Automatically excluded by your Guardrails:").strong().size(12.0).color(AMBER_WARN));
                        for (opt, reason) in &plan.protected {
                            ui.label(RichText::new(format!("• {} — {}", opt.name, reason)).size(11.5).color(TEXT_MUTED));
                        }
                    }

                    ui.add_space(10.0);
                    let busy = self.in_flight_id.is_some();
                    let apply_ids: Vec<String> = plan.to_apply.iter().map(|o| o.id.clone()).collect();
                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !busy && !apply_ids.is_empty(),
                                egui::Button::new(
                                    RichText::new(if busy {
                                        "Applying..."
                                    } else {
                                        "STEP 4: Apply Tailored Plan Safely"
                                    })
                                    .strong()
                                    .size(13.5)
                                    .color(Color32::BLACK),
                                )
                                .fill(ACCENT_ORANGE)
                                .min_size(Vec2::new(260.0, 34.0)),
                            )
                            .clicked()
                        {
                            apply_guided = Some((plan.preset_title, apply_ids));
                        }
                    });
                }
            });
        });

        if start_backup {
            match self.store.export_full_backup(&self.state) {
                Ok(p) => {
                    self.state.baseline_backup_taken = true;
                    let _ = self.store.save_state(&self.state);
                    let msg = format!("Safety backup saved to {}", p.display());
                    self.push_log(msg.clone());
                    self.banner_message = Some((msg, false));
                }
                Err(e) => self.banner_message = Some((e, true)),
            }
        }
        if start_stock_reset {
            self.start_toggle(ctx, reset_def(), false);
        }
        if let Some((title, ids)) = apply_guided {
            self.state.onboarding_completed = true;
            let _ = self.store.save_state(&self.state);
            self.start_custom_batch(ctx, format!("Guided {title}"), ids, true);
        }
    }
}
