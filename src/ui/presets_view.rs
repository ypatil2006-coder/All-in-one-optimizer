use super::theme::{
    card_frame, pill_badge, risk_badge, ACCENT_BLUE, ACCENT_ORANGE, AMBER_WARN, BG_CARD_ALT,
    BORDER_SUBTLE, GREEN_OK, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::guidance::{build_guided_plan, classify_guidance};
use crate::model::UserPreset;
use crate::presets::BUILTIN_PRESETS;
use chrono::Utc;
use eframe::egui::{self, Color32, RichText, Vec2};

impl HoneApp {
    pub fn render_presets(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.label(RichText::new("Built-in & Custom Presets").size(20.0).strong().color(TEXT_PRIMARY));
        ui.label(
            RichText::new("Presets respect your Step 2 Guardrails automatically, skip unsupported hardware/OS tweaks, and save individual rollback snapshots.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);

        let mut custom_batch_action: Option<(String, Vec<String>, bool)> = None;
        let busy = self.in_flight_id.is_some();

        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in &BUILTIN_PRESETS {
                let Some(plan) = build_guided_plan(
                    p.key,
                    &self.catalog,
                    &self.caps,
                    &self.state.guardrails,
                    &self.state.applied_ids,
                ) else {
                    continue;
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

                let accent = match p.key {
                    "basic" => GREEN_OK,
                    "intermediate" => ACCENT_ORANGE,
                    _ => RED_DANGER,
                };

                card_frame(accent).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 290.0).max(220.0));
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(p.title).size(16.5).strong().color(TEXT_PRIMARY));
                                pill_badge(ui, p.subtitle, BG_CARD_ALT, TEXT_SECONDARY);
                                pill_badge(
                                    ui,
                                    &format!("{active_in_preset} / {} active", all_supported_ids.len()),
                                    Color32::from_rgb(20, 83, 45),
                                    Color32::from_rgb(134, 239, 172),
                                );
                                if !plan.protected.is_empty() {
                                    pill_badge(
                                        ui,
                                        &format!("{} guardrail-protected", plan.protected.len()),
                                        Color32::from_rgb(120, 53, 15),
                                        Color32::from_rgb(253, 211, 130),
                                    );
                                }
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new(p.description).size(12.0).color(TEXT_SECONDARY));
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let to_apply_ids: Vec<String> = plan.to_apply.iter().map(|o| o.id.clone()).collect();
                            if ui
                                .add_enabled(
                                    !busy && !to_apply_ids.is_empty(),
                                    egui::Button::new(
                                        RichText::new(if busy { "Working..." } else { "Apply Safe Plan" })
                                            .strong()
                                            .color(Color32::BLACK),
                                    )
                                    .fill(accent)
                                    .min_size(Vec2::new(120.0, 30.0)),
                                )
                                .clicked()
                            {
                                custom_batch_action = Some((p.title.to_string(), to_apply_ids, true));
                            }
                            if active_in_preset > 0
                                && ui
                                    .add_enabled(!busy, egui::Button::new("Revert Preset"))
                                    .clicked()
                            {
                                let rev_ids: Vec<String> = all_supported_ids.clone();
                                custom_batch_action = Some((p.title.to_string(), rev_ids, false));
                            }
                            let is_exp = self.expanded_presets.contains(p.key);
                            if ui.button(if is_exp { "Hide Tweaks" } else { "View Tweaks" }).clicked() {
                                if is_exp {
                                    self.expanded_presets.remove(p.key);
                                } else {
                                    self.expanded_presets.insert(p.key.to_string());
                                }
                            }
                        });
                    });

                    if self.expanded_presets.contains(p.key) {
                        ui.add_space(8.0);
                        ui.separator();
                        for opt in &plan.to_apply {
                            let g = classify_guidance(opt);
                            ui.horizontal_wrapped(|ui| {
                                risk_badge(ui, g.risk);
                                ui.label(RichText::new(format!("[APPLY] {}", opt.name)).size(11.5).color(TEXT_PRIMARY));
                            });
                        }
                        for opt in &plan.already_active {
                            ui.label(RichText::new(format!("[ON   ] {}", opt.name)).size(11.5).color(GREEN_OK));
                        }
                        for (opt, reason) in &plan.protected {
                            ui.label(RichText::new(format!("[GUARD] {} — {}", opt.name, reason)).size(11.5).color(AMBER_WARN));
                        }
                    }
                });
                ui.add_space(8.0);
            }

            ui.add_space(10.0);
            card_frame(BORDER_SUBTLE).show(ui, |ui| {
                ui.label(RichText::new("Custom Saved Presets").size(15.5).strong().color(TEXT_PRIMARY));
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.new_preset_name).hint_text("Preset name...").desired_width(220.0));
                    if ui.button("Save Current Active Tweaks as Preset").clicked() {
                        let name = self.new_preset_name.trim().to_string();
                        if !name.is_empty() && !self.state.applied_ids.is_empty() {
                            let preset = UserPreset {
                                name: name.clone(),
                                optimization_ids: self.state.applied_ids.iter().cloned().collect(),
                                created_at: Utc::now().to_rfc3339(),
                            };
                            self.state.saved_presets.push(preset);
                            let _ = self.store.save_state(&self.state);
                            self.new_preset_name.clear();
                            self.push_log(format!("Saved custom preset '{name}'"));
                        }
                    }
                });
                ui.add_space(8.0);

                let mut delete_idx: Option<usize> = None;
                let mut apply_custom: Option<(String, Vec<String>)> = None;

                if self.state.saved_presets.is_empty() {
                    ui.label(RichText::new("No custom presets saved yet.").size(12.0).color(TEXT_MUTED));
                }

                for (idx, preset) in self.state.saved_presets.iter().enumerate() {
                    ui.horizontal(|ui| {
                        pill_badge(ui, &format!("{} tweaks", preset.optimization_ids.len()), BG_CARD_ALT, ACCENT_BLUE);
                        ui.label(RichText::new(&preset.name).strong().color(TEXT_PRIMARY));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Delete").clicked() {
                                delete_idx = Some(idx);
                            }
                            if ui.add_enabled(!busy, egui::Button::new("Apply All")).clicked() {
                                apply_custom = Some((preset.name.clone(), preset.optimization_ids.clone()));
                            }
                        });
                    });
                    ui.add_space(4.0);
                }

                if let Some(i) = delete_idx {
                    self.state.saved_presets.remove(i);
                    let _ = self.store.save_state(&self.state);
                }
                if let Some((name, ids)) = apply_custom {
                    custom_batch_action = Some((name, ids, true));
                }
            });
        });

        if let Some((title, ids, is_apply)) = custom_batch_action {
            self.start_custom_batch(ctx, title, ids, is_apply);
        }
    }
}
