use super::theme::{
    action_button, card_frame, draw_icon, filter_chip, icon_button_compact, inset_frame,
    page_header, pill_badge_outlined, responsive_grid, risk_badge, section_overline,
    show_luminous_card, toggle_switch, ButtonVariant, IconKind, ACCENT_CYAN, ACCENT_CYAN_BG,
    ACCENT_GOLD, ACCENT_GOLD_BRIGHT, AMBER_BG, AMBER_BORDER, AMBER_WARN, BG_CARD, BG_CARD_ALT,
    BG_CONSOLE, BORDER_HAIRLINE, BORDER_STRONG, GREEN_BG, GREEN_BORDER, GREEN_OK, RED_BG,
    RED_BORDER, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::{describe_action, HoneApp, StateFilter};
use crate::engine::actions_for_id;
use crate::guidance::{classify_guidance, guardrail_conflict, RiskLevel};
use crate::model::{OptimizationDef, Section};
use eframe::egui::{self, Align, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

impl HoneApp {
    pub fn render_optimizations(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let viewport_w = ui.available_width().max(260.0);

        let mut toggle_target: Option<OptimizationDef> = None;
        let mut enable_prereq_and_target: Option<(String, OptimizationDef)> = None;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let content_w = (viewport_w - 14.0).max(240.0);
                ui.vertical(|ui| {
                    ui.set_width(content_w);
                    ui.set_max_width(content_w);

                    page_header(
                        ui,
                        "All Optimizations",
                        "Inspect, search, and toggle all 98 system tweaks individually with live registry transparency and rollback protection.",
                    );

                    // Unified Filter Toolbar Card
                    card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                        let search_w = (ui.available_width() - 230.0).clamp(160.0, 420.0);
                        ui.horizontal_wrapped(|ui| {
                            let (ic_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                            draw_icon(
                                ui.painter(),
                                ic_rect.center(),
                                14.0,
                                IconKind::Search,
                                TEXT_MUTED,
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut self.search_query)
                                    .hint_text("Search 98 tweaks (thermal, power, mpo, network)...")
                                    .desired_width(search_w),
                            );
                            if !self.search_query.is_empty()
                                && icon_button_compact(ui, IconKind::RotateCcw, "Clear").clicked()
                            {
                                self.search_query.clear();
                            }

                            let sw = toggle_switch(ui, self.hide_unsupported, true, ACCENT_GOLD);
                            if sw.clicked() {
                                self.hide_unsupported = !self.hide_unsupported;
                            }
                            ui.label(
                                RichText::new("Hide unsupported")
                                    .size(12.5)
                                    .color(TEXT_SECONDARY),
                            );
                        });

                        ui.add_space(10.0);

                        ui.horizontal_wrapped(|ui| {
                            let total_available = self
                                .catalog
                                .iter()
                                .filter(|o| {
                                    !self.hide_unsupported || self.caps.supports_optimization(o)
                                })
                                .count();
                            if filter_chip(
                                ui,
                                self.selected_section.is_none(),
                                &format!("All Sections ({total_available})"),
                            )
                            .clicked()
                            {
                                self.selected_section = None;
                            }
                            for sec in Section::ALL {
                                let count = self
                                    .catalog
                                    .iter()
                                    .filter(|o| o.section == sec)
                                    .filter(|o| {
                                        !self.hide_unsupported
                                            || self.caps.supports_optimization(o)
                                    })
                                    .count();
                                if filter_chip(
                                    ui,
                                    self.selected_section == Some(sec),
                                    &format!("{} ({})", sec.title(), count),
                                )
                                .clicked()
                                {
                                    self.selected_section = Some(sec);
                                }
                            }
                        });

                        ui.add_space(8.0);

                        ui.horizontal_wrapped(|ui| {
                            for cat in [
                                "FPS & Latency",
                                "Network & Ping",
                                "Quality of Life",
                                "Privacy & Security",
                            ] {
                                let active = self.selected_categories.contains(cat);
                                if filter_chip(ui, active, cat).clicked() {
                                    if active {
                                        self.selected_categories.remove(cat);
                                    } else {
                                        self.selected_categories.insert(cat.to_string());
                                    }
                                }
                            }
                            ui.add_space(8.0);
                            for (sf, lbl) in [
                                (StateFilter::All, "All States"),
                                (StateFilter::SafeOnly, "Safe Only"),
                                (StateFilter::ActiveOnly, "Active"),
                                (StateFilter::Experimental, "Experimental"),
                                (StateFilter::FeatureBreaking, "Feature Breaking"),
                                (StateFilter::Privacy, "Privacy"),
                            ] {
                                if filter_chip(ui, self.state_filter == sf, lbl).clicked() {
                                    self.state_filter = sf;
                                }
                            }
                        });
                    });

                    ui.add_space(14.0);

                    let sections: Vec<Section> = match self.selected_section {
                        Some(s) => vec![s],
                        None => Section::ALL.to_vec(),
                    };

                    let mut total_shown = 0;
                    for sec in sections {
                        let items: Vec<OptimizationDef> =
                            self.filtered_items(sec).into_iter().cloned().collect();
                        if items.is_empty() {
                            continue;
                        }
                        total_shown += items.len();
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            section_overline(ui, sec.title());
                            ui.label(
                                RichText::new(format!("{} tweaks", items.len()))
                                    .size(11.0)
                                    .monospace()
                                    .color(ACCENT_GOLD_BRIGHT),
                            );
                        });
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(sec.description())
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                            )
                            .wrap(),
                        );
                        ui.add_space(10.0);

                        responsive_grid(ui, &items, 340.0, 2, 12.0, |cell, _, opt| {
                            self.render_opt_card(
                                cell,
                                opt,
                                &mut toggle_target,
                                &mut enable_prereq_and_target,
                            );
                        });
                        ui.add_space(16.0);
                    }

                    if total_shown == 0 {
                        card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                            ui.label(
                                RichText::new(
                                    "No optimizations match your current search or filters.",
                                )
                                .size(14.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                            );
                            ui.add_space(4.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new("Clear the search box or switch back to 'All Sections' / 'All States' to see every supported tweak.")
                                        .size(12.5)
                                        .color(TEXT_MUTED),
                                )
                                .wrap(),
                            );
                            ui.add_space(10.0);
                            if action_button(
                                ui,
                                Some(IconKind::RotateCcw),
                                "Reset Filters",
                                ButtonVariant::Secondary,
                                true,
                            )
                            .clicked()
                            {
                                self.search_query.clear();
                                self.selected_categories.clear();
                                self.selected_section = None;
                                self.state_filter = StateFilter::All;
                            }
                        });
                    }
                });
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
            AMBER_BORDER
        } else if is_applied {
            GREEN_BORDER
        } else if guidance.risk == RiskLevel::HighRisk {
            RED_BORDER
        } else {
            BORDER_HAIRLINE
        };

        show_luminous_card(
            ui,
            egui::Id::new(("opt_card", &opt.id)),
            if is_applied { BG_CARD_ALT } else { BG_CARD },
            border,
            if is_applied { GREEN_OK } else { BORDER_STRONG },
            if is_applied { Some(GREEN_OK) } else { None },
            16,
            |ui| {
                let row_w = ui.available_width().max(180.0);
                let title_w = (row_w - 60.0).max(120.0);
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
                                        .size(14.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                        },
                    );
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        let can_click =
                            !is_busy && self.in_flight_id.is_none() && (supported || is_applied);
                        let resp = toggle_switch(ui, is_applied, can_click, GREEN_OK);
                        if resp.clicked() {
                            *toggle_target = Some(opt.clone());
                        }
                        if is_busy {
                            ui.label(
                                RichText::new("Applying")
                                    .size(11.0)
                                    .monospace()
                                    .color(ACCENT_GOLD),
                            );
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    risk_badge(ui, guidance.risk);
                    for cat in &opt.categories {
                        pill_badge_outlined(ui, cat, ACCENT_CYAN_BG, BORDER_HAIRLINE, ACCENT_CYAN);
                    }
                    if opt.is_restart {
                        pill_badge_outlined(ui, "Reboot", AMBER_BG, AMBER_BORDER, AMBER_WARN);
                    }
                    if !supported {
                        pill_badge_outlined(
                            ui,
                            "Unsupported",
                            BG_CARD_ALT,
                            BORDER_HAIRLINE,
                            TEXT_MUTED,
                        );
                    }
                });

                ui.add_space(8.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(&opt.description)
                            .size(12.5)
                            .color(TEXT_SECONDARY),
                    )
                    .wrap(),
                );

                ui.add_space(8.0);
                inset_frame().show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Best for: {}", guidance.best_for))
                                .size(11.5)
                                .color(TEXT_MUTED),
                        )
                        .wrap(),
                    );
                    if guidance.risk != RiskLevel::Safe {
                        ui.add_space(2.0);
                        ui.add(
                            egui::Label::new(
                                RichText::new(format!("Trade-off: {}", guidance.impact_note))
                                    .size(11.5)
                                    .color(AMBER_WARN),
                            )
                            .wrap(),
                        );
                    }
                });

                if let Some(reason) = guardrail_msg {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(RED_BG)
                        .stroke(Stroke::new(1.0_f32, RED_BORDER))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(8, 5))
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!("Guardrail notice: {reason}"))
                                        .size(11.5)
                                        .color(Color32::from_rgb(252, 165, 165)),
                                )
                                .wrap(),
                            );
                        });
                }

                if !is_applied {
                    for dep_id in &opt.depends_on {
                        if !self.state.applied_ids.contains(dep_id) {
                            let dep_name = self
                                .catalog
                                .iter()
                                .find(|c| &c.id == dep_id)
                                .map(|c| c.name.as_str())
                                .unwrap_or(dep_id.as_str());
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(format!("Requires '{dep_name}'"))
                                            .size(11.5)
                                            .color(AMBER_WARN),
                                    )
                                    .wrap(),
                                );
                                if action_button(
                                    ui,
                                    Some(IconKind::Zap),
                                    "Enable Both",
                                    ButtonVariant::Secondary,
                                    self.in_flight_id.is_none(),
                                )
                                .clicked()
                                {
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
                            ui.add_space(6.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(format!(
                                        "Conflicts with active '{inc_name}' — revert it first."
                                    ))
                                    .size(11.5)
                                    .color(RED_DANGER),
                                )
                                .wrap(),
                            );
                        }
                    }
                }

                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    let expanded = self.expanded_details.contains(&opt.id);
                    if icon_button_compact(
                        ui,
                        if expanded {
                            IconKind::ChevronDown
                        } else {
                            IconKind::ChevronRight
                        },
                        if expanded {
                            "Hide Registry Changes"
                        } else {
                            "Inspect Registry Changes"
                        },
                    )
                    .clicked()
                    {
                        if expanded {
                            self.expanded_details.remove(&opt.id);
                        } else {
                            self.expanded_details.insert(opt.id.clone());
                        }
                    }
                    if is_applied {
                        pill_badge_outlined(
                            ui,
                            "Snapshot Active",
                            GREEN_BG,
                            GREEN_BORDER,
                            Color32::from_rgb(134, 239, 172),
                        );
                    }
                });

                if self.expanded_details.contains(&opt.id) {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(BG_CONSOLE)
                        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            if let Some(acts) = actions_for_id(&opt.id) {
                                for a in acts {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(describe_action(&a))
                                                .monospace()
                                                .size(11.0)
                                                .color(TEXT_SECONDARY),
                                        )
                                        .wrap(),
                                    );
                                }
                            }
                        });
                }
            },
        );
    }
}
