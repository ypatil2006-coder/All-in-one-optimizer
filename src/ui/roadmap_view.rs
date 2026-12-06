use super::theme::{
    card_frame, pill_badge, progress_bar, toggle_switch, ACCENT_BLUE, ACCENT_ORANGE, AMBER_WARN,
    BG_CARD_ALT, BORDER_SUBTLE, GREEN_OK, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::engine::ctt::snapshot_id_for_ctt;
use crate::guide::{
    checklist_for_phase, clamp_guide_phase, execute_quick_action, phase_completion,
    GuideQuickAction, GuideRiskLevel, GUIDE_PHASES,
};
use crate::model::OptimizationDef;
use eframe::egui::{self, Color32, RichText, Vec2};

impl HoneApp {
    pub fn render_roadmap(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.label(
            RichText::new("Fresh Windows Setup Roadmap (6 Phases)")
                .size(20.0)
                .strong()
                .color(TEXT_PRIMARY),
        );
        ui.label(
            RichText::new("Follow these phases in order after a fresh Windows install or stock reset: Backup → Drivers → Essential → Good to Have → Power User → Niche.")
                .size(12.0)
                .color(TEXT_MUTED),
        );
        ui.add_space(10.0);

        // Phase selector strip
        ui.horizontal_wrapped(|ui| {
            for (idx, phase) in GUIDE_PHASES.iter().enumerate() {
                let (done, total) = phase_completion(
                    phase,
                    &self.catalog,
                    &self.caps,
                    &self.state.applied_ids,
                    &self.state.completed_guide_steps,
                );
                let active = self.state.active_guide_phase == idx;
                let lbl = format!("Step {}: {} ({done}/{total})", phase.step_number, phase.title);
                if ui.selectable_label(active, lbl).clicked() {
                    self.state.active_guide_phase = idx;
                    let _ = self.store.save_state(&self.state);
                }
            }
        });
        ui.add_space(8.0);
        ui.separator();

        let idx = clamp_guide_phase(self.state.active_guide_phase);
        let phase = &GUIDE_PHASES[idx];
        let (done, total) = phase_completion(
            phase,
            &self.catalog,
            &self.caps,
            &self.state.applied_ids,
            &self.state.completed_guide_steps,
        );

        let risk_color = match phase.risk {
            GuideRiskLevel::Safe => GREEN_OK,
            GuideRiskLevel::Low => ACCENT_BLUE,
            GuideRiskLevel::Moderate => ACCENT_ORANGE,
            GuideRiskLevel::High => RED_DANGER,
        };

        let mut quick_run: Option<(String, GuideQuickAction)> = None;
        let mut toggle_opt: Option<OptimizationDef> = None;
        let mut toggle_ctt: Option<String> = None;
        let mut batch_apply: Option<(String, Vec<String>)> = None;

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            card_frame(risk_color).show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal_wrapped(|ui| {
                            pill_badge(ui, &format!("PHASE {}", phase.step_number), BG_CARD_ALT, ACCENT_ORANGE);
                            pill_badge(ui, phase.risk.label(), BG_CARD_ALT, risk_color);
                            pill_badge(ui, &format!("{done}/{total} Complete"), BG_CARD_ALT, GREEN_OK);
                        });
                        ui.add_space(4.0);
                        ui.label(RichText::new(phase.title).size(17.0).strong().color(TEXT_PRIMARY));
                        ui.label(RichText::new(phase.subtitle).size(12.5).color(TEXT_SECONDARY));
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("Why this order: {}", phase.why_this_order)).size(11.5).color(TEXT_MUTED));
                    });
                    if phase.allow_batch_apply && !phase.tweak_entries.is_empty() {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let ids: Vec<String> = phase
                                .tweak_entries
                                .iter()
                                .filter_map(|e| self.catalog.iter().find(|o| o.id == e.id))
                                .filter(|o| self.caps.supports_optimization(o))
                                .map(|o| o.id.clone())
                                .collect();
                            if ui
                                .add_enabled(
                                    self.in_flight_id.is_none() && !ids.is_empty(),
                                    egui::Button::new(
                                        RichText::new("Apply All Supported in Phase")
                                            .strong()
                                            .color(Color32::BLACK),
                                    )
                                    .fill(risk_color)
                                    .min_size(Vec2::new(190.0, 32.0)),
                                )
                                .clicked()
                            {
                                batch_apply = Some((format!("Phase {} {}", phase.step_number, phase.title), ids));
                            }
                        });
                    }
                });
                ui.add_space(6.0);
                let frac = if total == 0 { 0.0 } else { done as f32 / total as f32 };
                progress_bar(ui, frac, risk_color, 7.0);
            });

            ui.add_space(10.0);

            // Checklist items (e.g. Phase 1 Restore Point / Backup, Phase 2 Drivers, Phase 3 CTT items)
            let checklist = checklist_for_phase(phase.key, &self.caps);
            if !checklist.is_empty() {
                ui.label(RichText::new("Checklist & Quick Actions").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(4.0);
                for item in checklist {
                    let is_done = item
                        .ctt_tweak_id
                        .map(|cid| self.state.applied_ids.contains(&snapshot_id_for_ctt(cid)))
                        .unwrap_or(false)
                        || self.state.completed_guide_steps.contains(&item.id);

                    card_frame(if is_done { GREEN_OK } else { BORDER_SUBTLE }).show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 210.0).max(200.0));
                                ui.label(RichText::new(&item.title).strong().size(13.5).color(TEXT_PRIMARY));
                                ui.label(RichText::new(&item.detail).size(11.5).color(TEXT_MUTED));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(cid) = item.ctt_tweak_id {
                                    let active = self.state.applied_ids.contains(&snapshot_id_for_ctt(cid));
                                    let resp = toggle_switch(ui, active, self.in_flight_id.is_none(), ACCENT_BLUE);
                                    if resp.clicked() {
                                        toggle_ctt = Some(cid.to_string());
                                    }
                                } else {
                                    let mut checked = is_done;
                                    if ui.checkbox(&mut checked, "Done").changed() {
                                        if checked {
                                            self.state.completed_guide_steps.insert(item.id.clone());
                                        } else {
                                            self.state.completed_guide_steps.remove(&item.id);
                                        }
                                        let _ = self.store.save_state(&self.state);
                                    }
                                    if let Some(qa) = &item.quick_action {
                                        if ui.button("Run Action").clicked() {
                                            quick_run = Some((item.id.clone(), qa.clone()));
                                        }
                                    }
                                }
                            });
                        });
                    });
                    ui.add_space(6.0);
                }
            }

            // Phase Optimization Tweaks
            if !phase.tweak_entries.is_empty() {
                ui.add_space(6.0);
                ui.label(RichText::new("Phase Optimizations").size(15.0).strong().color(TEXT_PRIMARY));
                ui.add_space(4.0);
                for entry in phase.tweak_entries {
                    if let Some(opt) = self.catalog.iter().find(|o| o.id == entry.id) {
                        if !self.caps.supports_optimization(opt) {
                            continue;
                        }
                        let is_applied = self.state.applied_ids.contains(&opt.id);
                        card_frame(if is_applied { GREEN_OK } else { BORDER_SUBTLE }).show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 70.0).max(200.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(&opt.name).strong().size(13.5).color(TEXT_PRIMARY));
                                        pill_badge(ui, entry.tier_label, BG_CARD_ALT, ACCENT_BLUE);
                                    });
                                    ui.label(RichText::new(entry.note).size(11.5).color(AMBER_WARN));
                                });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let resp = toggle_switch(ui, is_applied, self.in_flight_id.is_none(), GREEN_OK);
                                    if resp.clicked() {
                                        toggle_opt = Some(opt.clone());
                                    }
                                });
                            });
                        });
                        ui.add_space(5.0);
                    }
                }
            }
        });

        if let Some((item_id, qa)) = quick_run {
            let dry = self.state.dry_run_mode;
            if qa.runs_in_background() && !dry {
                let store = std::sync::Arc::clone(&self.store);
                let state_clone = self.state.clone();
                let ctx_clone = ctx.clone();
                let (tx, rx) = std::sync::mpsc::channel();
                self.in_flight_id = Some(format!("qa_{item_id}"));
                self.worker_rx = Some(rx);
                let bg_id = item_id.clone();
                std::thread::spawn(move || {
                    let res = execute_quick_action(&qa, &store, &state_clone, false).map(|msg| {
                        crate::engine::executor::TweakResult {
                            summary: msg,
                            warnings: vec![],
                            dry_run: false,
                        }
                    });
                    let _ = tx.send(super::WorkerOutcome::Single {
                        opt_id: format!("qa_{bg_id}"),
                        opt_name: "System Restore Point".into(),
                        is_apply: true,
                        is_restart: false,
                        result: res,
                    });
                    ctx_clone.request_repaint();
                });
            } else {
                match execute_quick_action(&qa, &self.store, &self.state, dry) {
                    Ok(msg) => {
                        if qa.auto_completes_step() && !dry {
                            self.state.completed_guide_steps.insert(item_id);
                            let _ = self.store.save_state(&self.state);
                        }
                        self.push_log(msg.clone());
                        self.banner_message = Some((msg, false));
                    }
                    Err(e) => self.banner_message = Some((e, true)),
                }
            }
        }
        if let Some(opt) = toggle_opt {
            self.start_toggle(ctx, opt, false);
        }
        if let Some(cid) = toggle_ctt {
            if let Some(tweak) = self.ctt_tweaks.iter().find(|t| t.id == cid).cloned() {
                self.start_ctt_toggle(ctx, tweak);
            }
        }
        if let Some((label, ids)) = batch_apply {
            self.start_custom_batch(ctx, label, ids, true);
        }
    }
}
