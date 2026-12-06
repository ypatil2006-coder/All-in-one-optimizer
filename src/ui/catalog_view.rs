use super::theme::{
    card_frame, pill_badge, risk_badge, toggle_switch, ACCENT_BLUE, ACCENT_ORANGE, AMBER_WARN,
    BG_CARD_ALT, BORDER_SUBTLE, GREEN_OK, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::{describe_action, HoneApp, StateFilter};
use crate::engine::actions_for_id;
use crate::guidance::{classify_guidance, guardrail_conflict, RiskLevel};
use crate::model::{OptimizationDef, Section};
use eframe::egui::{self, Color32, RichText};

impl HoneApp {
    pub fn render_optimizations(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Search:").strong().color(TEXT_PRIMARY));
            ui.add(
                egui::TextEdit::singleline(&mut self.search_query)
                    .hint_text("Search 98 tweaks (e.g. thermal, power, mpo, network)...")
                    .desired_width(290.0),
            );
            ui.checkbox(&mut self.hide_unsupported, "Hide unsupported for this PC");
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Categories:").size(12.0).color(TEXT_MUTED));
            for cat in ["FPS & Latency", "Network & Ping", "Quality of Life", "Privacy & Security"] {
                let active = self.selected_categories.contains(cat);
                if ui.selectable_label(active, cat).clicked() {
                    if active {
                        self.selected_categories.remove(cat);
                    } else {
                        self.selected_categories.insert(cat.to_string());
                    }
                }
            }
            ui.separator();
            for (sf, lbl) in [
                (StateFilter::All, "All"),
                (StateFilter::SafeOnly, "Safe Only"),
                (StateFilter::ActiveOnly, "Active"),
                (StateFilter::Experimental, "Experimental"),
                (StateFilter::FeatureBreaking, "Feature Breaking"),
                (StateFilter::Privacy, "Privacy"),
            ] {
                if ui.selectable_label(self.state_filter == sf, lbl).clicked() {
                    self.state_filter = sf;
                }
            }
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            let total_available = self
                .catalog
                .iter()
                .filter(|o| !self.hide_unsupported || self.caps.supports_optimization(o))
                .count();
            if ui
                .selectable_label(self.selected_section.is_none(), format!("All Sections ({total_available})"))
                .clicked()
            {
                self.selected_section = None;
            }
            for sec in Section::ALL {
                let count = self
                    .catalog
                    .iter()
                    .filter(|o| o.section == sec)
                    .filter(|o| !self.hide_unsupported || self.caps.supports_optimization(o))
                    .count();
                if ui
                    .selectable_label(self.selected_section == Some(sec), format!("{} ({})", sec.title(), count))
                    .clicked()
                {
                    self.selected_section = Some(sec);
                }
            }
        });
        ui.add_space(8.0);
        ui.separator();

        let sections: Vec<Section> = match self.selected_section {
            Some(s) => vec![s],
            None => Section::ALL.to_vec(),
        };

        let mut toggle_target: Option<OptimizationDef> = None;
        let mut enable_prereq_and_target: Option<(String, OptimizationDef)> = None;
        let two_cols = ui.available_width() >= 760.0;

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut total_shown = 0;
            for sec in sections {
                let items: Vec<OptimizationDef> = self.filtered_items(sec).into_iter().cloned().collect();
                if items.is_empty() {
                    continue;
                }
                total_shown += items.len();
                ui.add_space(10.0);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("{} ({})", sec.title(), items.len()))
                            .size(17.5)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                });
                ui.label(RichText::new(sec.description()).size(12.0).color(TEXT_MUTED));
                ui.add_space(8.0);

                if two_cols {
                    for chunk in items.chunks(2) {
                        ui.columns(2, |cols| {
                            for (idx, opt) in chunk.iter().enumerate() {
                                self.render_opt_card(
                                    &mut cols[idx],
                                    opt,
                                    &mut toggle_target,
                                    &mut enable_prereq_and_target,
                                );
                            }
                        });
                        ui.add_space(6.0);
                    }
                } else {
                    for opt in &items {
                        self.render_opt_card(
                            ui,
                            opt,
                            &mut toggle_target,
                            &mut enable_prereq_and_target,
                        );
                        ui.add_space(6.0);
                    }
                }
            }

            if total_shown == 0 {
                ui.add_space(30.0);
                ui.label(RichText::new("No optimizations match your active filters.").color(TEXT_MUTED));
            }
        });

        if let Some((prereq_id, opt)) = enable_prereq_and_target {
            self.start_custom_batch(
                ctx,
                format!("Prerequisite + {}", opt.name),
                vec![prereq_id, opt.id],
                true,
            );
        } else if let Some(opt) = toggle_target {
            self.start_toggle(ctx, opt, false);
        }
    }

    fn render_opt_card(
        &mut self,
        ui: &mut egui::Ui,
        opt: &OptimizationDef,
        toggle_target: &mut Option<OptimizationDef>,
        enable_prereq_and_target: &mut Option<(String, OptimizationDef)>,
    ) {
        let is_applied = self.state.applied_ids.contains(&opt.id);
        let supported = self.caps.supports_optimization(opt);
        let is_busy = self.in_flight_id.as_deref() == Some(opt.id.as_str());
        let guidance = classify_guidance(opt);
        let guardrail_msg = guardrail_conflict(&opt.id, &self.state.guardrails);

        let border = if is_applied && guardrail_msg.is_some() {
            AMBER_WARN
        } else if is_applied {
            GREEN_OK
        } else if guidance.risk == RiskLevel::HighRisk {
            Color32::from_rgb(90, 36, 36)
        } else {
            BORDER_SUBTLE
        };

        card_frame(border).show(ui, |ui| {
            // Card Header + Pill Toggle Switch
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 62.0).max(160.0));
                    ui.label(RichText::new(&opt.name).size(14.5).strong().color(TEXT_PRIMARY));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can_click = !is_busy && self.in_flight_id.is_none() && (supported || is_applied);
                    let resp = toggle_switch(ui, is_applied, can_click, GREEN_OK);
                    if resp.clicked() {
                        *toggle_target = Some(opt.clone());
                    }
                    if is_busy {
                        ui.label(RichText::new("...").size(11.0).color(ACCENT_ORANGE));
                    }
                });
            });

            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                risk_badge(ui, guidance.risk);
                for cat in &opt.categories {
                    pill_badge(ui, cat, BG_CARD_ALT, ACCENT_BLUE);
                }
                if opt.is_restart {
                    pill_badge(ui, "Restart", Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 186, 116));
                }
                if !supported {
                    pill_badge(ui, "Unsupported", Color32::from_rgb(55, 65, 81), Color32::from_rgb(209, 213, 219));
                }
            });

            ui.add_space(6.0);
            ui.label(RichText::new(&opt.description).size(12.0).color(TEXT_SECONDARY));

            // Plain-English Guidance Strip
            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(BG_CARD_ALT)
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(8, 6))
                .show(ui, |ui| {
                    ui.label(RichText::new(format!("Best for: {}", guidance.best_for)).size(11.0).color(TEXT_MUTED));
                    if guidance.risk != RiskLevel::Safe {
                        ui.label(RichText::new(format!("Trade-off: {}", guidance.impact_note)).size(11.0).color(AMBER_WARN));
                    }
                });

            if let Some(reason) = guardrail_msg {
                ui.add_space(4.0);
                ui.label(RichText::new(format!("Guardrail: {reason}")).size(11.0).color(RED_DANGER));
            }

            // Inline dependency helper
            if !is_applied {
                for dep_id in &opt.depends_on {
                    if !self.state.applied_ids.contains(dep_id) {
                        let dep_name = self
                            .catalog
                            .iter()
                            .find(|c| &c.id == dep_id)
                            .map(|c| c.name.as_str())
                            .unwrap_or(dep_id.as_str());
                        ui.add_space(4.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(format!("Requires '{dep_name}'")).size(11.0).color(AMBER_WARN));
                            if ui.small_button("Enable Prerequisite & Apply").clicked() {
                                *enable_prereq_and_target = Some((dep_id.clone(), opt.clone()));
                            }
                        });
                    }
                }
                for inc_id in &opt.incompatible_with {
                    if self.state.applied_ids.contains(inc_id) {
                        let inc_name = self
                            .catalog
                            .iter()
                            .find(|c| &c.id == inc_id)
                            .map(|c| c.name.as_str())
                            .unwrap_or(inc_id.as_str());
                        ui.add_space(4.0);
                        ui.label(RichText::new(format!("Conflicts with active '{inc_name}' (revert it first).")).size(11.0).color(RED_DANGER));
                    }
                }
            }

            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let expanded = self.expanded_details.contains(&opt.id);
                if ui.small_button(if expanded { "Hide Changes" } else { "Inspect Changes" }).clicked() {
                    if expanded {
                        self.expanded_details.remove(&opt.id);
                    } else {
                        self.expanded_details.insert(opt.id.clone());
                    }
                }
                if is_applied {
                    ui.label(RichText::new("Snapshot saved").size(11.0).color(GREEN_OK));
                }
            });

            if self.expanded_details.contains(&opt.id) {
                ui.add_space(4.0);
                ui.separator();
                if let Some(acts) = actions_for_id(&opt.id) {
                    for a in acts {
                        ui.label(RichText::new(describe_action(&a)).monospace().size(10.5).color(TEXT_MUTED));
                    }
                }
            }
        });
    }
}
