use super::theme::{
    action_button, card_frame, filter_chip, page_header, pill_badge_outlined, progress_bar,
    responsive_grid, section_overline, show_luminous_card, toggle_switch, ButtonVariant, IconKind,
    ACCENT_CYAN, ACCENT_CYAN_BG, ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER, AMBER_WARN,
    BG_CARD, BG_CARD_ALT, BORDER_HAIRLINE, BORDER_STRONG, GREEN_BG, GREEN_BORDER, GREEN_OK, RED_BG,
    RED_BORDER, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::engine::ctt::snapshot_id_for_ctt;
use crate::guide::{
    checklist_for_phase, clamp_guide_phase, execute_quick_action, phase_completion,
    GuideQuickAction, GuideRiskLevel, GUIDE_PHASES,
};
use crate::model::OptimizationDef;
use eframe::egui::{self, Align, Color32, RichText, Vec2};

impl HoneApp {
    pub fn render_roadmap(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut quick_run: Option<(String, GuideQuickAction)> = None;
        let mut toggle_opt: Option<OptimizationDef> = None;
        let mut toggle_ctt: Option<String> = None;
        let mut batch_apply: Option<(String, Vec<String>)> = None;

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
                        "Fresh Windows Setup Roadmap",
                        "Recommended 6-phase setup sequence from safety backup and GPU drivers through advanced tuning.",
                    );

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
                            let lbl = format!(
                                "{}. {}  ({done}/{total})",
                                phase.step_number, phase.title
                            );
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
                        GuideRiskLevel::Low => {
                            (ACCENT_CYAN, ACCENT_CYAN_BG, Color32::from_rgb(30, 68, 92))
                        }
                        GuideRiskLevel::Moderate => {
                            (ACCENT_GOLD, ACCENT_GOLD_BG, ACCENT_GOLD_BORDER)
                        }
                        GuideRiskLevel::High => (RED_DANGER, RED_BG, RED_BORDER),
                    };

                    card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                        let card_w = ui.available_width().max(220.0);
                        let stack_btn = card_w < 560.0;
                        let ids: Vec<String> = phase
                            .tweak_entries
                            .iter()
                            .filter_map(|e| self.catalog.iter().find(|o| o.id == e.id))
                            .filter(|o| self.caps.supports_optimization(o))
                            .map(|o| o.id.clone())
                            .collect();
                        let show_batch = phase.allow_batch_apply && !phase.tweak_entries.is_empty();

                        if stack_btn || !show_batch {
                            ui.horizontal_wrapped(|ui| {
                                pill_badge_outlined(
                                    ui,
                                    &format!("Phase {} of 6", phase.step_number),
                                    ACCENT_GOLD_BG,
                                    ACCENT_GOLD_BORDER,
                                    ACCENT_GOLD,
                                );
                                pill_badge_outlined(
                                    ui,
                                    phase.risk.label(),
                                    risk_bg,
                                    risk_border,
                                    risk_color,
                                );
                                pill_badge_outlined(
                                    ui,
                                    &format!("{done}/{total} Completed"),
                                    BG_CARD_ALT,
                                    BORDER_HAIRLINE,
                                    TEXT_SECONDARY,
                                );
                            });
                            ui.add_space(8.0);
                            ui.label(
                                RichText::new(phase.title)
                                    .size(18.0)
                                    .strong()
                                    .color(TEXT_PRIMARY),
                            );
                            ui.add_space(2.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(phase.subtitle)
                                        .size(13.0)
                                        .color(TEXT_SECONDARY),
                                )
                                .wrap(),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "Why this order matters: {}",
                                        phase.why_this_order
                                    ))
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                )
                                .wrap(),
                            );
                            if show_batch {
                                ui.add_space(10.0);
                                if action_button(
                                    ui,
                                    Some(IconKind::Zap),
                                    &format!("Apply Supported ({})", ids.len()),
                                    ButtonVariant::Primary,
                                    self.in_flight_id.is_none() && !ids.is_empty(),
                                )
                                .clicked()
                                {
                                    batch_apply = Some((
                                        format!("Phase {} {}", phase.step_number, phase.title),
                                        ids,
                                    ));
                                }
                            }
                        } else {
                            let left_w = (card_w - 230.0).max(200.0);
                            ui.horizontal_top(|ui| {
                                ui.allocate_ui_with_layout(
                                    Vec2::new(left_w, 0.0),
                                    egui::Layout::top_down(Align::Min),
                                    |ui| {
                                        ui.set_width(left_w);
                                        ui.set_max_width(left_w);
                                        ui.horizontal_wrapped(|ui| {
                                            pill_badge_outlined(
                                                ui,
                                                &format!("Phase {} of 6", phase.step_number),
                                                ACCENT_GOLD_BG,
                                                ACCENT_GOLD_BORDER,
                                                ACCENT_GOLD,
                                            );
                                            pill_badge_outlined(
                                                ui,
                                                phase.risk.label(),
                                                risk_bg,
                                                risk_border,
                                                risk_color,
                                            );
                                            pill_badge_outlined(
                                                ui,
                                                &format!("{done}/{total} Completed"),
                                                BG_CARD_ALT,
                                                BORDER_HAIRLINE,
                                                TEXT_SECONDARY,
                                            );
                                        });
                                        ui.add_space(8.0);
                                        ui.label(
                                            RichText::new(phase.title)
                                                .size(18.0)
                                                .strong()
                                                .color(TEXT_PRIMARY),
                                        );
                                        ui.add_space(2.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(phase.subtitle)
                                                    .size(13.0)
                                                    .color(TEXT_SECONDARY),
                                            )
                                            .wrap(),
                                        );
                                        ui.add_space(4.0);
                                        ui.add(
                                            egui::Label::new(
                                                RichText::new(format!(
                                                    "Why this order matters: {}",
                                                    phase.why_this_order
                                                ))
                                                .size(12.0)
                                                .color(TEXT_MUTED),
                                            )
                                            .wrap(),
                                        );
                                    },
                                );
                                ui.with_layout(
                                    egui::Layout::right_to_left(Align::Center),
                                    |ui| {
                                        if action_button(
                                            ui,
                                            Some(IconKind::Zap),
                                            &format!("Apply Supported ({})", ids.len()),
                                            ButtonVariant::Primary,
                                            self.in_flight_id.is_none() && !ids.is_empty(),
                                        )
                                        .clicked()
                                        {
                                            batch_apply = Some((
                                                format!(
                                                    "Phase {} {}",
                                                    phase.step_number, phase.title
                                                ),
                                                ids,
                                            ));
                                        }
                                    },
                                );
                            });
                        }

                        ui.add_space(12.0);
                        let frac = if total == 0 {
                            0.0
                        } else {
                            done as f32 / total as f32
                        };
                        progress_bar(ui, frac, risk_color, 6.0);
                    });

                    ui.add_space(18.0);

                    let checklist = checklist_for_phase(phase.key, &self.caps);
                    if !checklist.is_empty() {
                        section_overline(ui, "Checklist & Quick Actions");
                        ui.add_space(8.0);

                        responsive_grid(ui, &checklist, 340.0, 2, 12.0, |cell, _, item| {
                            self.render_roadmap_checklist_card(
                                cell,
                                item,
                                &mut toggle_ctt,
                                &mut quick_run,
                            );
                        });
                        ui.add_space(16.0);
                    }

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

                        responsive_grid(
                            ui,
                            &supported_entries,
                            340.0,
                            2,
                            12.0,
                            |cell, _, (entry, opt)| {
                                self.render_roadmap_opt_card(
                                    cell,
                                    entry.tier_label,
                                    entry.note,
                                    opt,
                                    &mut toggle_opt,
                                );
                            },
                        );
                    }
                });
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

        show_luminous_card(
            ui,
            egui::Id::new(("roadmap_chk", &item.id)),
            if is_done { BG_CARD_ALT } else { BG_CARD },
            if is_done { GREEN_BORDER } else { BORDER_HAIRLINE },
            if is_done { GREEN_OK } else { BORDER_STRONG },
            if is_done { Some(GREEN_OK) } else { None },
            16,
            |ui| {
                let row_w = ui.available_width().max(180.0);
                let title_w = if item.ctt_tweak_id.is_some() {
                    (row_w - 56.0).max(120.0)
                } else {
                    row_w
                };
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(title_w, 0.0),
                        egui::Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(title_w);
                            ui.set_max_width(title_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.title)
                                        .strong()
                                        .size(14.0)
                                        .color(TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                            ui.add_space(3.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&item.detail)
                                        .size(12.0)
                                        .color(TEXT_SECONDARY),
                                )
                                .wrap(),
                            );
                        },
                    );
                    if let Some(cid) = item.ctt_tweak_id {
                        ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                            let active = self.state.applied_ids.contains(&snapshot_id_for_ctt(cid));
                            let resp =
                                toggle_switch(ui, active, self.in_flight_id.is_none(), GREEN_OK);
                            if resp.clicked() {
                                *toggle_ctt = Some(cid.to_string());
                            }
                        });
                    }
                });

                if item.ctt_tweak_id.is_none() {
                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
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
            },
        );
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
        show_luminous_card(
            ui,
            egui::Id::new(("roadmap_opt", &opt.id)),
            if is_applied { BG_CARD_ALT } else { BG_CARD },
            if is_applied {
                GREEN_BORDER
            } else {
                BORDER_HAIRLINE
            },
            if is_applied { GREEN_OK } else { BORDER_STRONG },
            if is_applied { Some(GREEN_OK) } else { None },
            16,
            |ui| {
                let row_w = ui.available_width().max(180.0);
                let title_w = (row_w - 54.0).max(120.0);
                ui.horizontal_top(|ui| {
                    ui.allocate_ui_with_layout(
                        Vec2::new(title_w, 0.0),
                        egui::Layout::top_down(Align::Min),
                        |ui| {
                            ui.set_width(title_w);
                            ui.set_max_width(title_w);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&opt.name)
                                        .strong()
                                        .size(14.0)
                                        .color(TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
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
                ui.add(egui::Label::new(RichText::new(note).size(12.0).color(AMBER_WARN)).wrap());
            },
        );
    }
}
