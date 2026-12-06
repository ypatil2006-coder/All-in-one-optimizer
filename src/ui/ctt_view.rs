use super::theme::{
    card_frame, pill_badge, toggle_switch, ACCENT_BLUE, ACCENT_INDIGO, ACCENT_ORANGE, BG_CARD_ALT,
    BORDER_SUBTLE, GREEN_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::{describe_dyn_action, HoneApp};
use crate::engine::ctt::{
    ctt_tweak_actions, launch_official_ctt_winutil, snapshot_id_for_ctt, CttTweakDef,
};
use eframe::egui::{self, Color32, RichText, Vec2};

impl HoneApp {
    pub fn render_ctt_tools(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(
                    RichText::new("Chris Titus Tech WinUtil (CTT)")
                        .size(20.0)
                        .strong()
                        .color(TEXT_PRIMARY),
                );
                ui.label(
                    RichText::new("69 official CTT WinUtil tweaks integrated with Hone-RS rollback snapshots, plus direct launch for the bundled winutil.ps1 GUI.")
                        .size(12.0)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("Launch Official CTT WinUtil GUI")
                                .strong()
                                .color(Color32::WHITE),
                        )
                        .fill(ACCENT_INDIGO)
                        .min_size(Vec2::new(220.0, 32.0)),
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

        ui.add_space(8.0);
        let mut ctt_preset_run: Option<(String, Vec<String>)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("CTT Presets:").strong().size(12.0).color(TEXT_SECONDARY));
            for pname in ["Minimal", "Standard", "Advanced"] {
                if let Some(pids) = self.ctt_presets.get(pname) {
                    if ui
                        .add_enabled(
                            self.in_flight_id.is_none(),
                            egui::Button::new(format!("Apply CTT {pname} ({})", pids.len())),
                        )
                        .clicked()
                    {
                        ctt_preset_run = Some((pname.to_string(), pids.clone()));
                    }
                }
            }
        });
        if let Some((pname, pids)) = ctt_preset_run {
            self.start_ctt_preset(ctx, pname, pids);
        }

        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Search CTT:").strong().color(TEXT_PRIMARY));
            ui.add(
                egui::TextEdit::singleline(&mut self.ctt_search)
                    .hint_text("Search CTT tweaks...")
                    .desired_width(230.0),
            );
            if ui.selectable_label(self.ctt_category.is_none(), "All Categories").clicked() {
                self.ctt_category = None;
            }
            for cat in [
                "Essential Tweaks",
                "Customize Preferences",
                "z__Advanced Tweaks - CAUTION",
                "Performance Plans - NOT FOR LAPTOPS",
            ] {
                let label = cat.replace("z__", "");
                if ui.selectable_label(self.ctt_category.as_deref() == Some(cat), label).clicked() {
                    self.ctt_category = Some(cat.to_string());
                }
            }
        });
        ui.add_space(6.0);
        ui.separator();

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

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.add_space(6.0);
            if two_cols {
                for chunk in filtered.chunks(2) {
                    ui.columns(2, |cols| {
                        for (idx, t) in chunk.iter().enumerate() {
                            self.render_ctt_card(&mut cols[idx], t, &mut ctt_toggle_target);
                        }
                    });
                    ui.add_space(6.0);
                }
            } else {
                for t in &filtered {
                    self.render_ctt_card(ui, t, &mut ctt_toggle_target);
                    ui.add_space(6.0);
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
        let border = if is_applied { GREEN_OK } else { BORDER_SUBTLE };

        card_frame(border).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    ui.set_max_width((ui.available_width() - 62.0).max(160.0));
                    ui.label(RichText::new(&t.name).size(14.0).strong().color(TEXT_PRIMARY));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if acts_res.is_ok() {
                        let resp = toggle_switch(
                            ui,
                            is_applied,
                            !is_busy && self.in_flight_id.is_none(),
                            ACCENT_INDIGO,
                        );
                        if resp.clicked() {
                            *ctt_toggle_target = Some(t.clone());
                        }
                        if is_busy {
                            ui.label(RichText::new("...").size(11.0).color(ACCENT_ORANGE));
                        }
                    } else {
                        pill_badge(ui, "WinUtil GUI", BG_CARD_ALT, TEXT_MUTED);
                    }
                });
            });

            ui.add_space(4.0);
            pill_badge(ui, &t.category.replace("z__", ""), BG_CARD_ALT, ACCENT_BLUE);

            if !t.description.is_empty() {
                ui.add_space(5.0);
                ui.label(RichText::new(&t.description).size(12.0).color(TEXT_SECONDARY));
            }

            ui.add_space(6.0);
            let exp = self.expanded_details.contains(&snap_id);
            if ui.small_button(if exp { "Hide Changes" } else { "Inspect Changes" }).clicked() {
                if exp {
                    self.expanded_details.remove(&snap_id);
                } else {
                    self.expanded_details.insert(snap_id.clone());
                }
            }

            if self.expanded_details.contains(&snap_id) {
                ui.add_space(4.0);
                ui.separator();
                if let Ok(acts) = acts_res {
                    for a in acts {
                        ui.label(RichText::new(describe_dyn_action(&a)).monospace().size(10.5).color(TEXT_MUTED));
                    }
                } else if let Err(msg) = acts_res {
                    ui.label(RichText::new(msg).size(11.5).color(TEXT_MUTED));
                }
            }
        });
    }
}
