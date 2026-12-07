use super::theme::{
    action_button, card_frame, draw_icon, health_ring, inset_frame, key_value_row, page_header,
    pill_badge_outlined, progress_bar, risk_badge, section_overline, toggle_switch, ButtonVariant,
    IconKind, ACCENT_CYAN, ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER, ACCENT_GOLD_BRIGHT,
    AMBER_BG, AMBER_BORDER, AMBER_WARN, BG_CARD, BG_CARD_ALT, BORDER_HAIRLINE, BORDER_STRONG,
    GREEN_BG, GREEN_BORDER, GREEN_OK, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::checks::live_memory_usage;
use crate::engine::reset::{reset_def, WINDOWS_RESET_ID};
use crate::guidance::{build_guided_plan, classify_guidance, optimization_health_summary};
use eframe::egui::{self, Align, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

impl HoneApp {
    pub fn render_home(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let (mem_pct, mem_used, mem_total) = live_memory_usage();
        let (score, health_label, guardrail_warnings) =
            optimization_health_summary(&self.catalog, &self.state.applied_ids, &self.state.guardrails);

        let active_reapply_count = self
            .state
            .applied_ids
            .iter()
            .filter(|id| id.as_str() != WINDOWS_RESET_ID)
            .count();
        let busy = self.in_flight_id.is_some();

        let mut start_backup = false;
        let mut start_stock_reset = false;
        let mut trigger_reapply = false;
        let mut apply_guided: Option<(&'static str, Vec<String>)> = None;

        let current_plan = build_guided_plan(
            &self.guided_profile,
            &self.catalog,
            &self.caps,
            &self.state.guardrails,
            &self.state.applied_ids,
        );
        let top_apply_ids: Vec<String> = current_plan
            .as_ref()
            .map(|p| p.to_apply.iter().map(|o| o.id.clone()).collect())
            .unwrap_or_default();
        let top_plan_title = current_plan.as_ref().map(|p| p.preset_title).unwrap_or("Basic");

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                page_header(
                    ui,
                    "Command Overview",
                    "Real-time system health, safety-guarded gaming profiles, and automatic pre-change rollback.",
                );

                // Row 1: Optimization Health + System Telemetry
                ui.columns(2, |cols| {
                    cols[0].set_min_height(214.0);
                    cols[1].set_min_height(214.0);

                    card_frame(BORDER_HAIRLINE).show(&mut cols[0], |ui| {
                        let ring_color = if !guardrail_warnings.is_empty() {
                            AMBER_WARN
                        } else if score >= 75 {
                            GREEN_OK
                        } else {
                            ACCENT_GOLD
                        };

                        ui.horizontal(|ui| {
                            health_ring(ui, score, ring_color, 94.0);
                            ui.add_space(12.0);
                            ui.vertical(|ui| {
                                section_overline(ui, "Optimization Health");
                                ui.add_space(2.0);
                                ui.label(
                                    RichText::new(health_label)
                                        .size(18.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new(format!(
                                        "{} active tweaks  |  {} snapshots  |  {} reboot pending",
                                        active_reapply_count,
                                        self.snapshots.len(),
                                        self.state.pending_restart_ids.len()
                                    ))
                                    .size(12.0)
                                    .monospace()
                                    .color(TEXT_SECONDARY),
                                );
                                ui.add_space(6.0);
                                ui.horizontal_wrapped(|ui| {
                                    if self.state.baseline_backup_taken || !self.snapshots.is_empty() {
                                        pill_badge_outlined(
                                            ui,
                                            "Rollback Protected",
                                            GREEN_BG,
                                            GREEN_BORDER,
                                            Color32::from_rgb(134, 239, 172),
                                        );
                                    } else {
                                        pill_badge_outlined(
                                            ui,
                                            "Backup Recommended",
                                            AMBER_BG,
                                            AMBER_BORDER,
                                            ACCENT_GOLD_BRIGHT,
                                        );
                                    }
                                    if self.state.dry_run_mode {
                                        pill_badge_outlined(
                                            ui,
                                            "Simulation Mode",
                                            AMBER_BG,
                                            AMBER_BORDER,
                                            AMBER_WARN,
                                        );
                                    }
                                });
                            });
                        });

                        if !guardrail_warnings.is_empty() {
                            ui.add_space(8.0);
                            egui::Frame::NONE
                                .fill(AMBER_BG)
                                .stroke(Stroke::new(1.0_f32, AMBER_BORDER))
                                .corner_radius(CornerRadius::same(8))
                                .inner_margin(Margin::symmetric(10, 7))
                                .show(ui, |ui| {
                                    ui.horizontal(|ui| {
                                        let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(16.0), egui::Sense::hover());
                                        draw_icon(ui.painter(), ic_r.center(), 14.0, IconKind::Alert, AMBER_WARN);
                                        ui.label(
                                            RichText::new(format!(
                                                "{} active tweak(s) conflict with your guardrails ({})",
                                                guardrail_warnings.len(),
                                                guardrail_warnings[0]
                                            ))
                                            .size(11.5)
                                            .color(Color32::from_rgb(252, 211, 77)),
                                        );
                                    });
                                });
                        }

                        ui.add_space(12.0);
                        ui.horizontal_wrapped(|ui| {
                            let apply_label = if busy {
                                "Working...".to_string()
                            } else if top_apply_ids.is_empty() {
                                format!("{top_plan_title} Plan Active")
                            } else {
                                format!("Apply {} (+{})", top_plan_title, top_apply_ids.len())
                            };
                            if action_button(
                                ui,
                                Some(IconKind::Zap),
                                &apply_label,
                                ButtonVariant::Primary,
                                !busy && !top_apply_ids.is_empty(),
                            )
                            .clicked()
                            {
                                apply_guided = Some((top_plan_title, top_apply_ids.clone()));
                            }

                            let reapply_lbl = format!("Reapply Active ({active_reapply_count})");
                            let reapply_resp = action_button(
                                ui,
                                Some(IconKind::Refresh),
                                &reapply_lbl,
                                ButtonVariant::Secondary,
                                !busy && active_reapply_count > 0,
                            );
                            if reapply_resp
                                .on_hover_text(
                                    "Re-applies all active optimizations & CTT tweaks (e.g. after Windows Update) while preserving your original rollback snapshots.",
                                )
                                .clicked()
                            {
                                trigger_reapply = true;
                            }

                            if action_button(
                                ui,
                                Some(IconKind::Download),
                                "Export Backup",
                                ButtonVariant::Success,
                                !busy,
                            )
                            .clicked()
                            {
                                start_backup = true;
                            }
                        });
                    });

                    card_frame(BORDER_HAIRLINE).show(&mut cols[1], |ui| {
                        section_overline(ui, "Hardware & OS Telemetry");
                        ui.add_space(8.0);
                        key_value_row(ui, "Operating System", &self.caps.os_display, false, TEXT_PRIMARY);
                        ui.add_space(5.0);
                        key_value_row(
                            ui,
                            "Processor",
                            if self.caps.cpu_name.is_empty() {
                                "Detected CPU"
                            } else {
                                &self.caps.cpu_name
                            },
                            false,
                            TEXT_PRIMARY,
                        );
                        ui.add_space(5.0);
                        let gpu_text = if self.caps.gpu_names.is_empty() {
                            "Standard Display Adapter".to_string()
                        } else {
                            self.caps.gpu_names.join(" · ")
                        };
                        key_value_row(ui, "Graphics", &gpu_text, false, TEXT_PRIMARY);
                        ui.add_space(5.0);
                        key_value_row(
                            ui,
                            "Security Context",
                            if self.caps.is_admin {
                                "Elevated Administrator"
                            } else {
                                "Standard User"
                            },
                            false,
                            if self.caps.is_admin { GREEN_OK } else { AMBER_WARN },
                        );
                        ui.add_space(12.0);
                        inset_frame().show(ui, |ui| {
                            key_value_row(
                                ui,
                                "System Memory (Live)",
                                &format!("{mem_used:.1} / {mem_total:.1} GB  ({mem_pct}%)"),
                                true,
                                ACCENT_CYAN,
                            );
                            ui.add_space(6.0);
                            progress_bar(ui, (mem_pct as f32) / 100.0, ACCENT_CYAN, 6.0);
                        });
                    });
                });

                ui.add_space(20.0);

                // Row 2: 3-Tier Optimization Profile Selector
                ui.horizontal(|ui| {
                    section_overline(ui, "Choose Comfort Tier");
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Profiles auto-skip unsupported hardware & respect your Guardrails below")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                });
                ui.add_space(8.0);

                ui.columns(3, |cols| {
                    for (idx, (key, title, tag, summary, accent, tag_bg, tag_border)) in [
                        (
                            "basic",
                            "Basic",
                            "SAFE",
                            "Everyday speed, explorer snappiness & zero breakage.",
                            GREEN_OK,
                            GREEN_BG,
                            GREEN_BORDER,
                        ),
                        (
                            "intermediate",
                            "Intermediate",
                            "GAMING",
                            "Low-latency input, CPU boost, MPO & network tuning.",
                            ACCENT_GOLD,
                            ACCENT_GOLD_BG,
                            ACCENT_GOLD_BORDER,
                        ),
                        (
                            "max_performance",
                            "Max Performance",
                            "EXTREME",
                            "Aggressive FPS, active cooling, MSI mode & timer tuning.",
                            RED_DANGER,
                            Color32::from_rgb(44, 18, 21),
                            Color32::from_rgb(106, 36, 42),
                        ),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let selected = self.guided_profile == key;
                        let plan = build_guided_plan(
                            key,
                            &self.catalog,
                            &self.caps,
                            &self.state.guardrails,
                            &self.state.applied_ids,
                        );
                        let (ready_n, active_n, guard_n) = plan
                            .map(|p| (p.to_apply.len(), p.already_active.len(), p.protected.len()))
                            .unwrap_or((0, 0, 0));

                        let frame = egui::Frame::NONE
                            .fill(if selected { BG_CARD_ALT } else { BG_CARD })
                            .stroke(Stroke::new(
                                1.0_f32,
                                if selected { accent } else { BORDER_HAIRLINE },
                            ))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(16));

                        frame.show(&mut cols[idx], |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(title).size(16.0).strong().color(TEXT_PRIMARY));
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    pill_badge_outlined(ui, tag, tag_bg, tag_border, accent);
                                });
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(summary).size(12.5).color(TEXT_SECONDARY));
                            ui.add_space(10.0);
                            ui.label(
                                RichText::new(format!(
                                    "+{ready_n} ready  |  {active_n} active  |  {guard_n} guarded"
                                ))
                                .size(11.5)
                                .monospace()
                                .color(TEXT_MUTED),
                            );
                            ui.add_space(10.0);
                            if action_button(
                                ui,
                                if selected { Some(IconKind::Check) } else { None },
                                if selected { "Selected Profile" } else { "Inspect Profile" },
                                if selected {
                                    ButtonVariant::Primary
                                } else {
                                    ButtonVariant::Secondary
                                },
                                true,
                            )
                            .clicked()
                            {
                                self.guided_profile = key.to_string();
                            }
                        });
                    }
                });

                ui.add_space(20.0);

                // Row 3: Personal Guardrails (Toggle Switches) + Exact Plan Diff & Stock Reset
                ui.columns(2, |cols| {
                    // Left: Personal Safety Guardrails
                    card_frame(BORDER_HAIRLINE).show(&mut cols[0], |ui| {
                        section_overline(ui, "Personal Safety Guardrails");
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new("Features enabled here are automatically excluded from batch presets so updates never break what you rely on.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(12.0);

                        let mut changed = false;
                        changed |= guardrail_toggle_row(
                            ui,
                            "Core Windows Security",
                            "Keeps Defender, SmartScreen, UAC & Security policies active",
                            &mut self.state.guardrails.keep_security_protections,
                            GREEN_OK,
                        );
                        changed |= guardrail_toggle_row(
                            ui,
                            "Kernel Anti-Cheat Games",
                            "Protects Valorant, FACEIT & EA Anti-Cheat compatibility (VBS/HVCI)",
                            &mut self.state.guardrails.plays_kernel_anticheat,
                            ACCENT_GOLD,
                        );
                        changed |= guardrail_toggle_row(
                            ui,
                            "Printer & Scanner Spooler",
                            "Keeps local/network printing and PDF export services running",
                            &mut self.state.guardrails.uses_printer,
                            ACCENT_CYAN,
                        );
                        changed |= guardrail_toggle_row(
                            ui,
                            "Xbox App, Game Pass & Game Bar",
                            "Preserves Xbox Live auth, party chat & MS Store game installs",
                            &mut self.state.guardrails.uses_xbox_gamepass,
                            ACCENT_CYAN,
                        );
                        changed |= guardrail_toggle_row(
                            ui,
                            "Microsoft OneDrive Sync",
                            "Prevents removing OneDrive shell integration and sync tasks",
                            &mut self.state.guardrails.uses_onedrive,
                            ACCENT_CYAN,
                        );
                        changed |= guardrail_toggle_row(
                            ui,
                            "Work / School / Privacy VPN",
                            "Keeps VPN & virtual network adapter telemetry dependencies intact",
                            &mut self.state.guardrails.uses_vpn,
                            ACCENT_CYAN,
                        );
                        changed |= guardrail_toggle_row(
                            ui,
                            "Laptop Battery & Thermal Safe Mode",
                            "Preserves hibernation, sleep states & passive cooling limits",
                            &mut self.state.guardrails.is_laptop,
                            ACCENT_GOLD,
                        );

                        if changed {
                            let _ = self.store.save_state(&self.state);
                        }
                    });

                    // Right: Exact Plan Preview & Recovery
                    card_frame(BORDER_HAIRLINE).show(&mut cols[1], |ui| {
                        if let Some(plan) = build_guided_plan(
                            &self.guided_profile,
                            &self.catalog,
                            &self.caps,
                            &self.state.guardrails,
                            &self.state.applied_ids,
                        ) {
                            ui.horizontal(|ui| {
                                section_overline(ui, &format!("{} Plan Breakdown", plan.preset_title));
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    ui.label(
                                        RichText::new(format!("{} changes queued", plan.to_apply.len()))
                                            .size(11.5)
                                            .monospace()
                                            .color(ACCENT_GOLD_BRIGHT),
                                    );
                                });
                            });
                            ui.add_space(8.0);

                            inset_frame().show(ui, |ui| {
                                if plan.to_apply.is_empty() {
                                    ui.label(
                                        RichText::new("All safe, guardrail-compliant tweaks in this profile are already applied.")
                                            .size(12.5)
                                            .color(GREEN_OK),
                                    );
                                } else {
                                    egui::ScrollArea::vertical()
                                        .id_salt("home_plan_preview")
                                        .max_height(190.0)
                                        .show(ui, |ui| {
                                            for opt in &plan.to_apply {
                                                let g = classify_guidance(opt);
                                                ui.horizontal(|ui| {
                                                    risk_badge(ui, g.risk);
                                                    ui.label(
                                                        RichText::new(&opt.name)
                                                            .size(12.5)
                                                            .strong()
                                                            .color(TEXT_PRIMARY),
                                                    );
                                                });
                                                ui.add_space(4.0);
                                            }
                                        });
                                }
                            });

                            if !plan.protected.is_empty() {
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(format!(
                                        "Protected & skipped by Guardrails ({}):",
                                        plan.protected.len()
                                    ))
                                    .size(12.0)
                                    .strong()
                                    .color(AMBER_WARN),
                                );
                                ui.add_space(4.0);
                                for (opt, reason) in plan.protected.iter().take(4) {
                                    ui.label(
                                        RichText::new(format!("  {} — {}", opt.name, reason))
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                    );
                                }
                                if plan.protected.len() > 4 {
                                    ui.label(
                                        RichText::new(format!("  ... and {} more", plan.protected.len() - 4))
                                            .size(11.5)
                                            .color(TEXT_MUTED),
                                    );
                                }
                            }

                            ui.add_space(14.0);
                            ui.horizontal_wrapped(|ui| {
                                let apply_ids: Vec<String> = plan.to_apply.iter().map(|o| o.id.clone()).collect();
                                if action_button(
                                    ui,
                                    Some(IconKind::Zap),
                                    if busy {
                                        "Applying..."
                                    } else {
                                        "Apply Selected Profile"
                                    },
                                    ButtonVariant::Primary,
                                    !busy && !apply_ids.is_empty(),
                                )
                                .clicked()
                                {
                                    apply_guided = Some((plan.preset_title, apply_ids));
                                }

                                if action_button(
                                    ui,
                                    Some(IconKind::RotateCcw),
                                    "Reset Windows Stock",
                                    ButtonVariant::Danger,
                                    !busy,
                                )
                                .clicked()
                                {
                                    start_stock_reset = true;
                                }
                            });
                        }
                    });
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
        if trigger_reapply {
            self.start_reapply(ctx);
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

fn guardrail_toggle_row(
    ui: &mut egui::Ui,
    title: &str,
    desc: &str,
    val: &mut bool,
    accent: Color32,
) -> bool {
    let mut changed = false;
    let resp = egui::Frame::NONE
        .fill(if *val { BG_CARD_ALT } else { BG_CARD })
        .stroke(Stroke::new(1.0_f32, if *val { BORDER_STRONG } else { BORDER_HAIRLINE }))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 56.0).max(150.0));
                    ui.label(RichText::new(title).size(13.0).strong().color(TEXT_PRIMARY));
                    ui.label(RichText::new(desc).size(11.5).color(TEXT_MUTED));
                });
                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                    let sw = toggle_switch(ui, *val, true, accent);
                    if sw.clicked() {
                        *val = !*val;
                        changed = true;
                    }
                });
            });
        })
        .response;
    let _ = resp;
    ui.add_space(6.0);
    changed
}
