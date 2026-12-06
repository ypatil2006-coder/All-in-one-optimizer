use super::theme::{
    card_frame, pill_badge, ACCENT_BLUE, BG_CARD_ALT, BORDER_SUBTLE, GREEN_OK, RED_DANGER,
    TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::engine::reset::{reset_def, WINDOWS_RESET_ID};
use eframe::egui::{self, Color32, RichText};

impl HoneApp {
    pub fn render_safety(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut trigger_reset = false;
        let mut revert_id: Option<String> = None;

        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Safety, Rollback Snapshots & Logs").size(20.0).strong().color(TEXT_PRIMARY));
                ui.label(
                    RichText::new(format!("Snapshot directory: {}", self.store.data_dir().display()))
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Reset Windows to Stock Defaults").color(Color32::WHITE).strong())
                            .fill(Color32::from_rgb(185, 28, 28)),
                    )
                    .clicked()
                {
                    trigger_reset = true;
                }
                if ui.button("Export Full Backup JSON").clicked() {
                    match self.store.export_full_backup(&self.state) {
                        Ok(p) => {
                            self.state.baseline_backup_taken = true;
                            let _ = self.store.save_state(&self.state);
                            let msg = format!("Exported full backup to {}", p.display());
                            self.push_log(msg.clone());
                            self.banner_message = Some((msg, false));
                        }
                        Err(e) => self.banner_message = Some((e, true)),
                    }
                }
            });
        });

        ui.add_space(10.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.label(RichText::new(format!("Saved Rollback Snapshots ({})", self.snapshots.len())).size(15.5).strong().color(TEXT_PRIMARY));
            ui.add_space(6.0);

            if self.snapshots.is_empty() {
                card_frame(BORDER_SUBTLE).show(ui, |ui| {
                    ui.label(
                        RichText::new("No rollback snapshots recorded yet. Activate any optimization or CTT tweak to create an automatic pre-change snapshot.")
                            .color(TEXT_MUTED),
                    );
                });
            }

            for snap in &self.snapshots {
                card_frame(BORDER_SUBTLE).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.vertical(|ui| {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(&snap.optimization_name).strong().size(14.0).color(TEXT_PRIMARY));
                                pill_badge(ui, &format!("{} saved state(s)", snap.actions.len()), BG_CARD_ALT, ACCENT_BLUE);
                            });
                            ui.label(RichText::new(format!("Recorded at: {}", snap.applied_at)).size(11.5).color(TEXT_MUTED));
                        });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Restore / Revert").color(Color32::WHITE).strong())
                                        .fill(RED_DANGER),
                                )
                                .clicked()
                            {
                                revert_id = Some(snap.optimization_id.clone());
                            }
                            let exp_key = format!("snap_{}", snap.optimization_id);
                            let exp = self.expanded_details.contains(&exp_key);
                            if ui.small_button(if exp { "Hide Saved Values" } else { "Inspect Saved Values" }).clicked() {
                                if exp {
                                    self.expanded_details.remove(&exp_key);
                                } else {
                                    self.expanded_details.insert(exp_key);
                                }
                            }
                        });
                    });

                    let exp_key = format!("snap_{}", snap.optimization_id);
                    if self.expanded_details.contains(&exp_key) {
                        ui.add_space(6.0);
                        ui.separator();
                        for act in &snap.actions {
                            ui.label(RichText::new(format!("{act:?}")).monospace().size(10.5).color(TEXT_MUTED));
                        }
                    }
                });
                ui.add_space(6.0);
            }

            ui.add_space(12.0);
            card_frame(BORDER_SUBTLE).show(ui, |ui| {
                ui.label(RichText::new("System Capabilities & Execution Log").size(15.5).strong().color(TEXT_PRIMARY));
                ui.add_space(4.0);
                ui.label(RichText::new(format!("OS: {}  |  CPU: {}  |  RAM: {:.1} GB", self.caps.os_display, self.caps.cpu_name, self.caps.ram_total_gb)).size(12.0).color(TEXT_SECONDARY));
                ui.label(
                    RichText::new(format!(
                        "Admin: {}  |  NVIDIA: {}  |  AMD: {}  |  Intel: {}  |  HDD: {}",
                        if self.caps.is_admin { "Yes" } else { "No" },
                        self.caps.has_nvidia,
                        self.caps.has_amd,
                        self.caps.has_intel_gpu,
                        self.caps.has_hdd
                    ))
                    .size(12.0)
                    .color(if self.caps.is_admin { GREEN_OK } else { RED_DANGER }),
                );
                ui.add_space(8.0);
                ui.separator();
                for line in &self.logs {
                    ui.label(RichText::new(line).monospace().size(11.0).color(TEXT_MUTED));
                }
            });
        });

        if trigger_reset {
            self.start_toggle(ctx, reset_def(), false);
        }
        if let Some(id) = revert_id {
            if id == WINDOWS_RESET_ID {
                let mut def = reset_def();
                def.id = WINDOWS_RESET_ID.into();
                self.state.applied_ids.insert(WINDOWS_RESET_ID.into());
                self.start_toggle(ctx, def, true);
            } else if let Some(cid) = id.strip_prefix("ctt_") {
                if let Some(tweak) = self.ctt_tweaks.iter().find(|t| t.id == cid).cloned() {
                    self.start_ctt_toggle(ctx, tweak);
                }
            } else if let Some(opt) = self.catalog.iter().find(|o| o.id == id).cloned() {
                self.start_toggle(ctx, opt, true);
            }
        }
    }
}
