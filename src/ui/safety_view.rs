use super::theme::{
    action_button, card_frame, icon_button_compact, inset_frame, key_value_row, page_header,
    pill_badge_outlined, section_overline, ButtonVariant, IconKind, ACCENT_CYAN, ACCENT_CYAN_BG,
    BG_CARD, BG_CONSOLE, BORDER_HAIRLINE, BORDER_STRONG, GREEN_OK, RED_DANGER, TEXT_MUTED,
    TEXT_PRIMARY, TEXT_SECONDARY,
};
use super::HoneApp;
use crate::engine::reset::{reset_def, WINDOWS_RESET_ID};
use eframe::egui::{self, Align, CornerRadius, Margin, RichText, Stroke};

impl HoneApp {
    pub fn render_safety(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut trigger_reset = false;
        let mut trigger_reapply = false;
        let mut export_backup = false;
        let mut revert_id: Option<String> = None;

        let busy = self.in_flight_id.is_some();
        let active_reapply_count = self
            .state
            .applied_ids
            .iter()
            .filter(|id| id.as_str() != WINDOWS_RESET_ID)
            .count();

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                page_header(
                    ui,
                    "Safety, Rollback Snapshots & Logs",
                    &format!(
                        "Every change records its prior Windows value here ({}). Restore single tweaks, reapply after updates, or export JSON backups.",
                        self.store.data_dir().display()
                    ),
                );

                // Top 3-Column Utility Deck
                ui.columns(3, |cols| {
                    // Column 1: Reapply Active Tweaks
                    card_frame(BORDER_HAIRLINE).show(&mut cols[0], |ui| {
                        section_overline(ui, "Update Drift Recovery");
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Reapply Applied Changes")
                                .size(15.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Enforce all currently active tweaks again after Windows Updates without touching original rollback snapshots.")
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                        );
                        ui.add_space(12.0);
                        if action_button(
                            ui,
                            Some(IconKind::Refresh),
                            &format!("Reapply ({active_reapply_count})"),
                            ButtonVariant::Primary,
                            !busy && active_reapply_count > 0,
                        )
                        .clicked()
                        {
                            trigger_reapply = true;
                        }
                    });

                    // Column 2: Full Backup JSON
                    card_frame(BORDER_HAIRLINE).show(&mut cols[1], |ui| {
                        section_overline(ui, "Portable Snapshot Bundle");
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Export Full Backup JSON")
                                .size(15.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Save your complete optimization state, custom presets, and pre-tweak Windows snapshot archive to disk.")
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                        );
                        ui.add_space(12.0);
                        if action_button(
                            ui,
                            Some(IconKind::Download),
                            "Export Backup JSON",
                            ButtonVariant::Success,
                            !busy,
                        )
                        .clicked()
                        {
                            export_backup = true;
                        }
                    });

                    // Column 3: Windows Stock Reset
                    card_frame(BORDER_HAIRLINE).show(&mut cols[2], |ui| {
                        section_overline(ui, "Recovery Zone");
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Reset to Windows Stock")
                                .size(15.5)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Restore power plans, core services, Defender policies, and Windows defaults if an external tool broke your PC.")
                                .size(12.0)
                                .color(TEXT_SECONDARY),
                        );
                        ui.add_space(12.0);
                        if action_button(
                            ui,
                            Some(IconKind::RotateCcw),
                            "Reset Windows Defaults",
                            ButtonVariant::Danger,
                            !busy,
                        )
                        .clicked()
                        {
                            trigger_reset = true;
                        }
                    });
                });

                ui.add_space(20.0);

                // Rollback Snapshots Section
                ui.horizontal(|ui| {
                    section_overline(ui, "Saved Rollback Snapshots");
                    pill_badge_outlined(
                        ui,
                        &format!("{}", self.snapshots.len()),
                        ACCENT_CYAN_BG,
                        BORDER_STRONG,
                        ACCENT_CYAN,
                    );
                });
                ui.add_space(8.0);

                if self.snapshots.is_empty() {
                    card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                        ui.label(
                            RichText::new("No rollback snapshots recorded yet.")
                                .size(14.0)
                                .strong()
                                .color(TEXT_PRIMARY),
                        );
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Whenever you enable any optimization or CTT tweak, Hone-RS snapshots your original registry keys and service states before making changes.")
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    });
                }

                for snap in &self.snapshots {
                    egui::Frame::NONE
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(10))
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 270.0).max(200.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(
                                            RichText::new(&snap.optimization_name)
                                                .strong()
                                                .size(14.0)
                                                .color(TEXT_PRIMARY),
                                        );
                                        pill_badge_outlined(
                                            ui,
                                            &format!("{} saved values", snap.actions.len()),
                                            ACCENT_CYAN_BG,
                                            BORDER_STRONG,
                                            ACCENT_CYAN,
                                        );
                                    });
                                    ui.add_space(2.0);
                                    ui.label(
                                        RichText::new(format!("Recorded at: {}", snap.applied_at))
                                            .size(11.5)
                                            .monospace()
                                            .color(TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                                    if action_button(
                                        ui,
                                        Some(IconKind::RotateCcw),
                                        "Restore",
                                        ButtonVariant::Danger,
                                        !busy,
                                    )
                                    .clicked()
                                    {
                                        revert_id = Some(snap.optimization_id.clone());
                                    }
                                    let exp_key = format!("snap_{}", snap.optimization_id);
                                    let exp = self.expanded_details.contains(&exp_key);
                                    if icon_button_compact(
                                        ui,
                                        if exp {
                                            IconKind::ChevronDown
                                        } else {
                                            IconKind::ChevronRight
                                        },
                                        if exp { "Hide Values" } else { "Inspect Values" },
                                    )
                                    .clicked()
                                    {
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
                                ui.add_space(8.0);
                                egui::Frame::NONE
                                    .fill(BG_CONSOLE)
                                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                                    .corner_radius(CornerRadius::same(6))
                                    .inner_margin(Margin::symmetric(10, 8))
                                    .show(ui, |ui| {
                                        for act in &snap.actions {
                                            ui.label(
                                                RichText::new(format!("{act:?}"))
                                                    .monospace()
                                                    .size(11.0)
                                                    .color(TEXT_SECONDARY),
                                            );
                                        }
                                    });
                            }
                        });
                    ui.add_space(8.0);
                }

                ui.add_space(16.0);

                // System Capabilities & Execution Console
                card_frame(BORDER_HAIRLINE).show(ui, |ui| {
                    section_overline(ui, "Environment Diagnostics & Activity Console");
                    ui.add_space(8.0);
                    inset_frame().show(ui, |ui| {
                        key_value_row(
                            ui,
                            "Platform",
                            &format!(
                                "{}  |  {}  |  {:.1} GB RAM",
                                self.caps.os_display, self.caps.cpu_name, self.caps.ram_total_gb
                            ),
                            false,
                            TEXT_PRIMARY,
                        );
                        ui.add_space(4.0);
                        key_value_row(
                            ui,
                            "Hardware Checks",
                            &format!(
                                "NVIDIA: {}  |  AMD: {}  |  Intel: {}  |  HDD: {}",
                                self.caps.has_nvidia,
                                self.caps.has_amd,
                                self.caps.has_intel_gpu,
                                self.caps.has_hdd
                            ),
                            true,
                            TEXT_SECONDARY,
                        );
                        ui.add_space(4.0);
                        key_value_row(
                            ui,
                            "Admin Privilege",
                            if self.caps.is_admin { "Elevated" } else { "Not Elevated" },
                            false,
                            if self.caps.is_admin { GREEN_OK } else { RED_DANGER },
                        );
                    });

                    ui.add_space(10.0);
                    egui::Frame::NONE
                        .fill(BG_CONSOLE)
                        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(12))
                        .show(ui, |ui| {
                            for line in &self.logs {
                                ui.label(
                                    RichText::new(line)
                                        .monospace()
                                        .size(11.5)
                                        .color(TEXT_SECONDARY),
                                );
                            }
                        });
                });
            });

        if export_backup {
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
        if trigger_reapply {
            self.start_reapply(ctx);
        }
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
