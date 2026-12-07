use super::theme::{
    action_button, card_frame, filter_chip, page_header, pill_badge_outlined, progress_bar,
    section_overline, toggle_switch, ButtonVariant, IconKind, ACCENT_CYAN, ACCENT_CYAN_BG,
    ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER, AMBER_WARN, BG_CARD, BG_CARD_ALT,
    BORDER_HAIRLINE, BORDER_STRONG, GREEN_BG, GREEN_BORDER, GREEN_OK, RED_BG, RED_BORDER,
    RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::engine::ctt::snapshot_id_for_ctt;
use crate::guide::{
    checklist_for_phase, clamp_guide_phase, execute_quick_action, phase_completion,
    GuideQuickAction, GuideRiskLevel, GUIDE_PHASES,
};
use crate::model::OptimizationDef;
use eframe::egui::{self, Color32, CornerRadius, Margin, RichText, Stroke};

impl HoneApp {
    pub fn render_roadmap(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut quick_run: Option<(String, GuideQuickAction)> = None;
        let mut toggle_opt: Option<OptimizationDef> = None;
        let mut toggle_ctt: Option<String> = None;
        let mut batch_apply: Option<(String, Vec<String>)> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                page_header(
                    ui,
                    "Fresh Windows Setup Roadmap",
                    "Recommended 6-phase setup sequence from safety backup and GPU drivers through advanced tuning.",
                );

                // Phase Stepper Rail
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
                        let lbl = format!("{}. {}  ({done}/{total})", phase.step_number, phase.title);
                        if filter_chip(ui, active, &lbl).clicked() {
                            self.state.active_guide_phase = idx;
                            let _ = self.store.save_state(&self.state);
                        }
                    }
                });
                ui.add_space(14.0);

                let idx = clamp_guide_phase(self.state.active_guide_phase);
                let phase = &GUIDE_PHASES[idx];
                let (done, total) = phase_completion(
                    phase,
                    &self.catalog,
                    &self.caps,
                    &self.state.applied_ids,
                    &self.state.completed_guide_steps,
                );

                let (risk_color, risk_bg, risk_border) = match phase.risk {
                    GuideRiskLevel::Safe => (GREEN_OK, GREEN_BG, GREEN_BORDER),
                    GuideRiskLevel::Low => (ACCENT_CYAN, ACCENT_CYAN_BG, Color32::from_rgb(30, 68, 92)),
                    GuideRiskLevel::Moderate => (ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER),
                    GuideRiskLevel::High => (RED_DANGER, RED_BG, RED_BORDER),
                };

                // Phase Summary Header Card
                card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.set_max_width((ui.available_width() - 250.0).max(260.0));
                            ui.horizontal_wrapped(|ui| {
                                pill_badge_outlined(
                                    ui,
                                    &format!("Phase {} of 6", phase.step_number),
                                    ACCENT_GOLD_BG,
                                    ACCENT_GOLD_BORDER,
                                    ACCENT_GOLD,
                                );
                                pill_badge_outlined(ui, phase.risk.label(), risk_bg, risk_border, risk_color);
                                pill_badge_outlined(
                                    ui,
                                    &format!("{done}/{total} Completed"),
                                    BG_CARD_ALT,
                                    BORDER_HAIRLINE,
                                    TEXT_SECONDARY,
                                );
                            });
                            ui.add_space(8.0);
                            ui.label(RichText::new(phase.title).size(18.0).strong().color(TEXT_PRIMARY));
                            ui.add_space(2.0);
                            ui.label(RichText::new(phase.subtitle).size(13.0).color(TEXT_SECONDARY));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!("Why this order matters: {}", phase.why_this_order))
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            );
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
                                if action_button(
                                    ui,
                                    Some(IconKind::Zap),
                                    &format!("Apply Supported ({})", ids.len()),
                                    ButtonVariant::Primary,
                                    self.in_flight_id.is_none() && !ids.is_empty(),
                                )
                                .clicked()
                                {
                                    batch_apply =
                                        Some((format!("Phase {} {}", phase.step_number, phase.title), ids));
                                }
                            });
                        }
                    });
                    ui.add_space(12.0);
                    let frac = if total == 0 { 0.0 } else { done as f32 / total as f32 };
                    progress_bar(ui, frac, risk_color, 6.0);
                });

                ui.add_space(18.0);

                // Checklist & Quick Actions
                let checklist = checklist_for_phase(phase.key, &self.caps);
                if !checklist.is_empty() {
                    section_overline(ui, "Checklist & Quick Actions");
                    ui.add_space(8.0);

                    let two_cols = ui.available_width() >= 760.0;
                    if two_cols {
                        for chunk in checklist.chunks(2) {
                            ui.columns(2, |cols| {
                                for (i, item) in chunk.iter().enumerate() {
                                    self.render_roadmap_checklist_card(
                                        &mut cols[i],
                                        item,
                                        &mut toggle_ctt,
                                        &mut quick_run,
                                    );
                                }
                            });
                            ui.add_space(10.0);
                        }
                    } else {
                        for item in &checklist {
                            self.render_roadmap_checklist_card(
                                ui,
                                item,
                                &mut toggle_ctt,
                                &mut quick_run,
                            );
                            ui.add_space(8.0);
                        }
                    }
                    ui.add_space(12.0);
                }

                // Phase Optimizations
                if !phase.tweak_entries.is_empty() {
                    section_overline(ui, "Phase Optimizations");
                    ui.add_space(8.0);
                    let supported_entries: Vec<_> = phase
                        .tweak_entries
                        .iter()
                        .filter_map(|entry| {
                            self.catalog
                                .iter()
                                .find(|o| o.id == entry.id)
                                .filter(|o| self.caps.supports_optimization(o))
                                .map(|o| (entry, o.clone()))
                        })
                        .collect();

                    let two_cols = ui.available_width() >= 760.0;
                    if two_cols {
                        for chunk in supported_entries.chunks(2) {
                            ui.columns(2, |cols| {
                                for (i, (entry, opt)) in chunk.iter().enumerate() {
                                    self.render_roadmap_opt_card(
                                        &mut cols[i],
                                        entry.tier_label,
                                        entry.note,
                                        opt,
                                        &mut toggle_opt,
                                    );
                                }
                            });
                            ui.add_space(10.0);
                        }
                    } else {
                        for (entry, opt) in &supported_entries {
                            self.render_roadmap_opt_card(
                                ui,
                                entry.tier_label,
                                entry.note,
                                opt,
                                &mut toggle_opt,
                            );
                            ui.add_space(8.0);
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

    fn render_roadmap_checklist_card(
        &mut self,
        ui: &mut egui::Ui,
        item: &crate::guide::GuideChecklistItem,
        toggle_ctt: &mut Option<String>,
        quick_run: &mut Option<(String, GuideQuickAction)>,
    ) {
        let is_done = item
            .ctt_tweak_id
            .map(|cid| self.state.applied_ids.contains(&snapshot_id_for_ctt(cid)))
            .unwrap_or(false)
            || self.state.completed_guide_steps.contains(&item.id);

        egui::Frame::NONE
            .fill(if is_done { BG_CARD_ALT } else { BG_CARD })
            .stroke(Stroke::new(
                1.0_f32,
                if is_done { GREEN_BORDER } else { BORDER_HAIRLINE },
            ))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 60.0).max(160.0));
                        ui.label(RichText::new(&item.title).strong().size(14.0).color(TEXT_PRIMARY));
                        ui.add_space(3.0);
                        ui.label(RichText::new(&item.detail).size(12.0).color(TEXT_SECONDARY));
                    });
                    if let Some(cid) = item.ctt_tweak_id {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let active = self.state.applied_ids.contains(&snapshot_id_for_ctt(cid));
                            let resp = toggle_switch(ui, active, self.in_flight_id.is_none(), GREEN_OK);
                            if resp.clicked() {
                                *toggle_ctt = Some(cid.to_string());
                            }
                        });
                    }
                });

                if item.ctt_tweak_id.is_none() {
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if let Some(qa) = &item.quick_action {
                            if action_button(
                                ui,
                                Some(IconKind::Zap),
                                "Run Action",
                                ButtonVariant::Primary,
                                self.in_flight_id.is_none(),
                            )
                            .clicked()
                            {
                                *quick_run = Some((item.id.clone(), qa.clone()));
                            }
                        }
                        if action_button(
                            ui,
                            if is_done { Some(IconKind::Check) } else { None },
                            if is_done { "Completed" } else { "Mark Done" },
                            if is_done {
                                ButtonVariant::Success
                            } else {
                                ButtonVariant::Secondary
                            },
                            true,
                        )
                        .clicked()
                        {
                            if is_done {
                                self.state.completed_guide_steps.remove(&item.id);
                            } else {
                                self.state.completed_guide_steps.insert(item.id.clone());
                            }
                            let _ = self.store.save_state(&self.state);
                        }
                    });
                }
            });
    }

    fn render_roadmap_opt_card(
        &mut self,
        ui: &mut egui::Ui,
        tier_label: &str,
        note: &str,
        opt: &OptimizationDef,
        toggle_opt: &mut Option<OptimizationDef>,
    ) {
        let is_applied = self.state.applied_ids.contains(&opt.id);
        egui::Frame::NONE
            .fill(if is_applied { BG_CARD_ALT } else { BG_CARD })
            .stroke(Stroke::new(
                1.0_f32,
                if is_applied { GREEN_BORDER } else { BORDER_HAIRLINE },
            ))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 56.0).max(160.0));
                        ui.label(RichText::new(&opt.name).strong().size(14.0).color(TEXT_PRIMARY));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let resp =
                            toggle_switch(ui, is_applied, self.in_flight_id.is_none(), GREEN_OK);
                        if resp.clicked() {
                            *toggle_opt = Some(opt.clone());
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    pill_badge_outlined(ui, tier_label, ACCENT_CYAN_BG, BORDER_STRONG, ACCENT_CYAN);
                    if is_applied {
                        pill_badge_outlined(
                            ui,
                            "Active",
                            GREEN_BG,
                            GREEN_BORDER,
                            Color32::from_rgb(134, 239, 172),
                        );
                    }
                });
                ui.add_space(6.0);
                ui.label(RichText::new(note).size(12.0).color(AMBER_WARN));
            });
    }
}
