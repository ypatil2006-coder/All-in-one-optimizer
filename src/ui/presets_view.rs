use super::theme::{
    action_button, card_frame, icon_button_compact, inset_frame, page_header, pill_badge_outlined,
    progress_bar, responsive_grid, risk_badge, section_overline, two_col_responsive, ButtonVariant,
    IconKind, ACCENT_CYAN, ACCENT_CYAN_BG, ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER,
    AMBER_WARN, BG_CARD, BG_CARD_ALT, BORDER_HAIRLINE, BORDER_STRONG, GREEN_BG, GREEN_BORDER,
    GREEN_OK, RED_BG, RED_BORDER, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::engine::reset::WINDOWS_RESET_ID;
use crate::guidance::{build_guided_plan, classify_guidance};
use crate::model::UserPreset;
use crate::presets::BUILTIN_PRESETS;
use chrono::Utc;
use eframe::egui::{self, Align, Color32, CornerRadius, Margin, RichText, Stroke};

impl HoneApp {
    pub fn render_presets(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut custom_batch_action: Option<(String, Vec<String>, bool)> = None;
        let mut trigger_reapply = false;
        let busy = self.in_flight_id.is_some();
        let active_reapply_count = self
            .state
            .applied_ids
            .iter()
            .filter(|id| id.as_str() != WINDOWS_RESET_ID)
            .count();

        let viewport_w = ui.available_width().max(260.0);

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let content_w = (viewport_w - 14.0).max(240.0);
                ui.vertical(|ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);

                    page_header(
                        ui,
                        "Presets & Profiles",
                        "Curated Safe, Gaming, and Max Performance profiles — filtered automatically by your hardware & Guardrails.",
                    );

                    section_overline(ui, "Built-in Performance Tiers");
                    ui.add_space(8.0);

                    let preset_refs: Vec<_> = BUILTIN_PRESETS.iter().collect();
                    responsive_grid(ui, &preset_refs, 260.0, 3, 14.0, |cell, _, p| {
                        let Some(plan) = build_guided_plan(
                            p.key,
                            &self.catalog,
                            &self.caps,
                            &self.state.guardrails,
                            &self.state.applied_ids,
                        ) else {
                            return;
                        };

                        let all_supported_ids: Vec<String> = p
                            .ids
                            .iter()
                            .filter_map(|id| self.catalog.iter().find(|o| o.id == *id))
                            .filter(|o| self.caps.supports_optimization(o))
                            .map(|o| o.id.clone())
                            .collect();
                        let active_in_preset = all_supported_ids
                            .iter()
                            .filter(|id| self.state.applied_ids.contains(*id))
                            .count();

                        let (accent, tag_bg, tag_border) = match p.key {
                            "basic" => (GREEN_OK, GREEN_BG, GREEN_BORDER),
                            "intermediate" => (ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER),
                            _ => (RED_DANGER, RED_BG, RED_BORDER),
                        };

                        egui::Frame::NONE
                            .fill(BG_CARD)
                            .stroke(Stroke::new(
                                1.0_f32,
                                if active_in_preset == all_supported_ids.len()
                                    && active_in_preset > 0
                                {
                                    accent
                                } else {
                                    BORDER_HAIRLINE
                                },
                            ))
                            .corner_radius(CornerRadius::same(12))
                            .inner_margin(Margin::same(18))
                            .show(cell, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(p.title)
                                            .size(17.5)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            pill_badge_outlined(
                                                ui,
                                                &format!(
                                                    "{active_in_preset}/{}",
                                                    all_supported_ids.len()
                                                ),
                                                tag_bg,
                                                tag_border,
                                                accent,
                                            );
                                        },
                                    );
                                });
                                ui.add_space(2.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(p.subtitle).size(12.0).color(accent),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(8.0);
                                let frac = if all_supported_ids.is_empty() {
                                    0.0
                                } else {
                                    active_in_preset as f32 / all_supported_ids.len() as f32
                                };
                                progress_bar(ui, frac, accent, 5.0);
                                ui.add_space(10.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(p.description)
                                            .size(12.5)
                                            .color(TEXT_SECONDARY),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(10.0);

                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!(
                                            "+{} ready · {} guardrail protected",
                                            plan.to_apply.len(),
                                            plan.protected.len()
                                        ))
                                        .size(11.5)
                                        .monospace()
                                        .color(TEXT_MUTED),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(12.0);

                                let to_apply_ids: Vec<String> =
                                    plan.to_apply.iter().map(|o| o.id.clone()).collect();
                                ui.horizontal_wrapped(|ui| {
                                    if action_button(
                                        ui,
                                        Some(IconKind::Zap),
                                        if busy { "Applying..." } else { "Apply Plan" },
                                        ButtonVariant::Primary,
                                        !busy && !to_apply_ids.is_empty(),
                                    )
                                    .clicked()
                                    {
                                        custom_batch_action =
                                            Some((p.title.to_string(), to_apply_ids, true));
                                    }
                                    if active_in_preset > 0
                                        && action_button(
                                            ui,
                                            Some(IconKind::RotateCcw),
                                            "Revert",
                                            ButtonVariant::Danger,
                                            !busy,
                                        )
                                        .clicked()
                                    {
                                        custom_batch_action = Some((
                                            p.title.to_string(),
                                            all_supported_ids.clone(),
                                            false,
                                        ));
                                    }
                                });

                                ui.add_space(6.0);
                                let is_exp = self.expanded_presets.contains(p.key);
                                if icon_button_compact(
                                    ui,
                                    if is_exp {
                                        IconKind::ChevronDown
                                    } else {
                                        IconKind::ChevronRight
                                    },
                                    if is_exp {
                                        "Hide Preset Tweaks"
                                    } else {
                                        "Inspect Preset Tweaks"
                                    },
                                )
                                .clicked()
                                {
                                    if is_exp {
                                        self.expanded_presets.remove(p.key);
                                    } else {
                                        self.expanded_presets.insert(p.key.to_string());
                                    }
                                }
                            });
                    });

                    // Expanded preset breakdown drawer
                    for p in &BUILTIN_PRESETS {
                        if !self.expanded_presets.contains(p.key) {
                            continue;
                        }
                        if let Some(plan) = build_guided_plan(
                            p.key,
                            &self.catalog,
                            &self.caps,
                            &self.state.guardrails,
                            &self.state.applied_ids,
                        ) {
                            ui.add_space(12.0);
                            card_frame(BORDER_STRONG).show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new(format!("{} Tier — Exact Breakdown", p.title))
                                            .size(15.0)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(Align::Center),
                                        |ui| {
                                            if icon_button_compact(
                                                ui,
                                                IconKind::ChevronDown,
                                                "Collapse",
                                            )
                                            .clicked()
                                            {
                                                self.expanded_presets.remove(p.key);
                                            }
                                        },
                                    );
                                });
                                ui.add_space(8.0);
                                for opt in &plan.to_apply {
                                    let g = classify_guidance(opt);
                                    ui.horizontal_wrapped(|ui| {
                                        pill_badge_outlined(
                                            ui,
                                            "QUEUED",
                                            ACCENT_GOLD_BG,
                                            ACCENT_GOLD_BORDER,
                                            ACCENT_GOLD,
                                        );
                                        risk_badge(ui, g.risk);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&opt.name)
                                                    .size(12.5)
                                                    .color(TEXT_PRIMARY),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }
                                for opt in &plan.already_active {
                                    ui.horizontal_wrapped(|ui| {
                                        pill_badge_outlined(
                                            ui,
                                            "ACTIVE",
                                            GREEN_BG,
                                            GREEN_BORDER,
                                            Color32::from_rgb(134, 239, 172),
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(&opt.name)
                                                    .size(12.5)
                                                    .color(TEXT_SECONDARY),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }
                                for (opt, reason) in &plan.protected {
                                    ui.horizontal_wrapped(|ui| {
                                        pill_badge_outlined(
                                            ui,
                                            "GUARDED",
                                            BG_CARD_ALT,
                                            BORDER_HAIRLINE,
                                            AMBER_WARN,
                                        );
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!("{} — {}", opt.name, reason))
                                                    .size(12.0)
                                                    .color(TEXT_MUTED),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }
                            });
                        }
                    }

                    ui.add_space(20.0);

                    // Row 2: Drift Recovery (Reapply) & Custom Saved Presets
                    two_col_responsive(
                        ui,
                        820.0,
                        14.0,
                        |col| {
                            card_frame(BORDER_HAIRLINE).show(col, |ui| {
                                section_overline(ui, "Update Drift Protection");
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Reapply Already Applied Changes")
                                        .size(16.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.add_space(6.0);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new("Windows Updates and GPU driver installs occasionally reset registry keys or power plans back to stock. Run Reapply to enforce every active optimization and CTT tweak without overwriting your original baseline rollback snapshots.")
                                            .size(12.5)
                                            .color(TEXT_SECONDARY),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(12.0);
                                inset_frame().show(ui, |ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(format!(
                                                "Queued for reapply: {} active optimization(s) / CTT tweak(s)",
                                                active_reapply_count
                                            ))
                                            .size(12.0)
                                            .monospace()
                                            .color(ACCENT_CYAN),
                                        )
                                        .wrap(),
                                    );
                                });
                                ui.add_space(12.0);
                                if action_button(
                                    ui,
                                    Some(IconKind::Refresh),
                                    if busy {
                                        "Working..."
                                    } else {
                                        "Reapply All Applied Changes"
                                    },
                                    ButtonVariant::Primary,
                                    !busy && active_reapply_count > 0,
                                )
                                .clicked()
                                {
                                    trigger_reapply = true;
                                }
                            });
                        },
                        |col| {
                            card_frame(BORDER_HAIRLINE).show(col, |ui| {
                                section_overline(ui, "Custom Configurations");
                                ui.add_space(4.0);
                                ui.label(
                                    RichText::new("Saved User Presets")
                                        .size(16.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.add_space(10.0);

                                let input_w = (ui.available_width() - 155.0).clamp(120.0, 260.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.add(
                                        egui::TextEdit::singleline(&mut self.new_preset_name)
                                            .hint_text("Preset name...")
                                            .desired_width(input_w),
                                    );
                                    if action_button(
                                        ui,
                                        Some(IconKind::Download),
                                        "Save Current",
                                        ButtonVariant::Secondary,
                                        !self.new_preset_name.trim().is_empty()
                                            && !self.state.applied_ids.is_empty(),
                                    )
                                    .clicked()
                                    {
                                        let name = self.new_preset_name.trim().to_string();
                                        let preset = UserPreset {
                                            name: name.clone(),
                                            optimization_ids: self
                                                .state
                                                .applied_ids
                                                .iter()
                                                .cloned()
                                                .collect(),
                                            created_at: Utc::now().to_rfc3339(),
                                        };
                                        self.state.saved_presets.push(preset);
                                        let _ = self.store.save_state(&self.state);
                                        self.new_preset_name.clear();
                                        self.push_log(format!("Saved custom preset '{name}'"));
                                    }
                                });

                                ui.add_space(12.0);
                                let mut delete_idx: Option<usize> = None;
                                let mut apply_custom: Option<(String, Vec<String>)> = None;

                                if self.state.saved_presets.is_empty() {
                                    inset_frame().show(ui, |ui| {
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new("No custom presets saved yet. Apply your favorite tweaks and save them as a reusable profile.")
                                                    .size(12.0)
                                                    .color(TEXT_MUTED),
                                            )
                                            .wrap(),
                                        );
                                    });
                                }

                                for (idx, preset) in self.state.saved_presets.iter().enumerate() {
                                    inset_frame().show(ui, |ui| {
                                        ui.horizontal_wrapped(|ui| {
                                            pill_badge_outlined(
                                                ui,
                                                &format!("{} tweaks", preset.optimization_ids.len()),
                                                ACCENT_CYAN_BG,
                                                BORDER_STRONG,
                                                ACCENT_CYAN,
                                            );
                                            ui.label(
                                                RichText::new(&preset.name)
                                                    .strong()
                                                    .color(TEXT_PRIMARY),
                                            );
                                        });
                                        ui.add_space(6.0);
                                        ui.horizontal(|ui| {
                                            if action_button(
                                                ui,
                                                Some(IconKind::Zap),
                                                "Apply",
                                                ButtonVariant::Secondary,
                                                !busy,
                                            )
                                            .clicked()
                                            {
                                                apply_custom = Some((
                                                    preset.name.clone(),
                                                    preset.optimization_ids.clone(),
                                                ));
                                            }
                                            if action_button(
                                                ui,
                                                None,
                                                "Delete",
                                                ButtonVariant::Danger,
                                                !busy,
                                            )
                                            .clicked()
                                            {
                                                delete_idx = Some(idx);
                                            }
                                        });
                                    });
                                    ui.add_space(6.0);
                                }

                                if let Some(i) = delete_idx {
                                    self.state.saved_presets.remove(i);
                                    let _ = self.store.save_state(&self.state);
                                }
                                if let Some((name, ids)) = apply_custom {
                                    custom_batch_action = Some((name, ids, true));
                                }
                            });
                        },
                    );
                });
            });

        if trigger_reapply {
            self.start_reapply(ctx);
        } else if let Some((title, ids, is_apply)) = custom_batch_action {
            self.start_custom_batch(ctx, title, ids, is_apply);
        }
    }
}
