use super::theme::{
    action_button, card_frame, draw_icon, filter_chip, icon_button_compact, page_header,
    pill_badge_outlined, toggle_switch, ButtonVariant, IconKind, ACCENT_CYAN, ACCENT_CYAN_BG,
    ACCENT_GOLD, ACCENT_GOLD_BRIGHT, BG_CARD, BG_CARD_ALT, BG_CONSOLE, BORDER_HAIRLINE, GREEN_BG,
    GREEN_BORDER, GREEN_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::{describe_dyn_action, HoneApp};
use crate::engine::ctt::{
    ctt_tweak_actions, launch_official_ctt_winutil, snapshot_id_for_ctt, CttTweakDef,
};
use eframe::egui::{self, Align, Color32, CornerRadius, Margin, RichText, Stroke, Vec2};

impl HoneApp {
    pub fn render_ctt_tools(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut ctt_preset_run: Option<(String, Vec<String>)> = None;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_max_width((ui.available_width() - 250.0).max(260.0));
                page_header(
                    ui,
                    "Chris Titus Tech WinUtil (CTT)",
                    "69 official CTT WinUtil tweaks integrated with Hone-RS rollback snapshots, plus launcher for the full PowerShell GUI.",
                );
            });
            ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                if action_button(
                    ui,
                    Some(IconKind::Terminal),
                    "Launch CTT WinUtil GUI",
                    ButtonVariant::Primary,
                    true,
                )
                .clicked()
                {
                    match launch_official_ctt_winutil(&self.store) {
                        Ok(p) => {
                            let msg = format!("Launched CTT WinUtil GUI ({})", p.display());
                            self.push_log(msg.clone());
                            self.banner_message = Some((msg, false));
                        }
                        Err(e) => self.banner_message = Some((e, true)),
                    }
                }
            });
        });

        card_frame(BORDER_HAIRLINE).show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Quick CTT Presets:").size(12.5).strong().color(TEXT_SECONDARY));
                for pname in ["Minimal", "Standard", "Advanced"] {
                    if let Some(pids) = self.ctt_presets.get(pname) {
                        if action_button(
                            ui,
                            Some(IconKind::Zap),
                            &format!("Apply {pname} ({})", pids.len()),
                            ButtonVariant::Secondary,
                            self.in_flight_id.is_none(),
                        )
                        .clicked()
                        {
                            ctt_preset_run = Some((pname.to_string(), pids.clone()));
                        }
                    }
                }
            });

            ui.add_space(10.0);

            ui.horizontal_wrapped(|ui| {
                let (ic_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), egui::Sense::hover());
                draw_icon(ui.painter(), ic_r.center(), 14.0, IconKind::Search, TEXT_MUTED);
                ui.add(
                    egui::TextEdit::singleline(&mut self.ctt_search)
                        .hint_text("Search 69 CTT WinUtil tweaks...")
                        .desired_width(250.0),
                );
                ui.add_space(6.0);
                if filter_chip(ui, self.ctt_category.is_none(), "All Categories").clicked() {
                    self.ctt_category = None;
                }
                for cat in [
                    "Essential Tweaks",
                    "Customize Preferences",
                    "z__Advanced Tweaks - CAUTION",
                    "Performance Plans - NOT FOR LAPTOPS",
                ] {
                    let label = cat.replace("z__", "");
                    if filter_chip(ui, self.ctt_category.as_deref() == Some(cat), &label).clicked() {
                        self.ctt_category = Some(cat.to_string());
                    }
                }
            });
        });

        if let Some((pname, pids)) = ctt_preset_run {
            self.start_ctt_preset(ctx, pname, pids);
        }

        ui.add_space(14.0);

        let q = self.ctt_search.trim().to_lowercase();
        let filtered: Vec<CttTweakDef> = self
            .ctt_tweaks
            .iter()
            .filter(|t| self.ctt_category.as_deref().map(|c| c == t.category).unwrap_or(true))
            .filter(|t| {
                q.is_empty()
                    || t.name.to_lowercase().contains(&q)
                    || t.description.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();

        let mut ctt_toggle_target: Option<CttTweakDef> = None;
        let two_cols = ui.available_width() >= 760.0;

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if filtered.is_empty() {
                    card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                        ui.label(
                            RichText::new("No CTT tweaks match your current search/category.")
                                .size(14.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(8.0);
                        if action_button(
                            ui,
                            Some(IconKind::RotateCcw),
                            "Show All 69 Tweaks",
                            ButtonVariant::Secondary,
                            true,
                        )
                        .clicked()
                        {
                            self.ctt_search.clear();
                            self.ctt_category = None;
                        }
                    });
                } else if two_cols {
                    for chunk in filtered.chunks(2) {
                        ui.columns(2, |cols| {
                            for (idx, t) in chunk.iter().enumerate() {
                                self.render_ctt_card(&mut cols[idx], t, &mut ctt_toggle_target);
                            }
                        });
                        ui.add_space(10.0);
                    }
                } else {
                    for t in &filtered {
                        self.render_ctt_card(ui, t, &mut ctt_toggle_target);
                        ui.add_space(10.0);
                    }
                }
            });

        if let Some(t) = ctt_toggle_target {
            self.start_ctt_toggle(ctx, t);
        }
    }

    fn render_ctt_card(
        &mut self,
        ui: &mut egui::Ui,
        t: &CttTweakDef,
        ctt_toggle_target: &mut Option<CttTweakDef>,
    ) {
        let snap_id = snapshot_id_for_ctt(&t.id);
        let is_applied = self.state.applied_ids.contains(&snap_id);
        let is_busy = self.in_flight_id.as_deref() == Some(snap_id.as_str());
        let acts_res = ctt_tweak_actions(t);
        let border = if is_applied {
            GREEN_BORDER
        } else {
            BORDER_HAIRLINE
        };

        egui::Frame::NONE
            .fill(if is_applied { BG_CARD_ALT } else { BG_CARD })
            .stroke(Stroke::new(1.0_f32, border))
            .corner_radius(CornerRadius::same(12))
            .inner_margin(Margin::same(16))
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.set_max_width((ui.available_width() - 64.0).max(160.0));
                        ui.label(RichText::new(&t.name).size(14.5).strong().color(TEXT_PRIMARY));
                    });
                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if acts_res.is_ok() {
                            let resp = toggle_switch(
                                ui,
                                is_applied,
                                !is_busy && self.in_flight_id.is_none(),
                                GREEN_OK,
                            );
                            if resp.clicked() {
                                *ctt_toggle_target = Some(t.clone());
                            }
                            if is_busy {
                                ui.label(
                                    RichText::new("Applying")
                                        .size(11.0)
                                        .monospace()
                                        .color(ACCENT_GOLD),
                                );
                            }
                        } else {
                            pill_badge_outlined(
                                ui,
                                "GUI Action",
                                BG_CARD_ALT,
                                BORDER_HAIRLINE,
                                ACCENT_GOLD_BRIGHT,
                            );
                        }
                    });
                });

                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    pill_badge_outlined(
                        ui,
                        &t.category.replace("z__", ""),
                        ACCENT_CYAN_BG,
                        BORDER_HAIRLINE,
                        ACCENT_CYAN,
                    );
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

                if !t.description.is_empty() {
                    ui.add_space(8.0);
                    ui.label(RichText::new(&t.description).size(12.5).color(TEXT_SECONDARY));
                }

                ui.add_space(8.0);
                let exp = self.expanded_details.contains(&snap_id);
                if icon_button_compact(
                    ui,
                    if exp {
                        IconKind::ChevronDown
                    } else {
                        IconKind::ChevronRight
                    },
                    if exp { "Hide Actions" } else { "Inspect Actions" },
                )
                .clicked()
                {
                    if exp {
                        self.expanded_details.remove(&snap_id);
                    } else {
                        self.expanded_details.insert(snap_id.clone());
                    }
                }

                if self.expanded_details.contains(&snap_id) {
                    ui.add_space(6.0);
                    egui::Frame::NONE
                        .fill(BG_CONSOLE)
                        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(6))
                        .inner_margin(Margin::symmetric(10, 8))
                        .show(ui, |ui| {
                            if let Ok(acts) = acts_res {
                                for a in acts {
                                    ui.label(
                                        RichText::new(describe_dyn_action(&a))
                                            .monospace()
                                            .size(11.0)
                                            .color(TEXT_SECONDARY),
                                    );
                                }
                            } else if let Err(msg) = acts_res {
                                ui.label(RichText::new(msg).size(11.5).color(TEXT_MUTED));
                            }
                        });
                }
            });
    }
}
