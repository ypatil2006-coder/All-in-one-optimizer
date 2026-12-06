use crate::checks::relaunch_as_admin;
use crate::engine::ctt::{
    apply_ctt_tweak, ctt_tweak_actions, launch_official_ctt_winutil, load_ctt_presets,
    load_ctt_tweaks, revert_ctt_tweak, snapshot_id_for_ctt, CttTweakDef,
};
use crate::engine::executor::{DynAction, OpAction, TweakResult};
use crate::engine::reset::{reset_def, reset_windows_to_stock_defaults, WINDOWS_RESET_ID};
use crate::engine::{actions_for_id, apply_optimization, check_apply_preconditions, revert_optimization};
use crate::guide::{
    checklist_for_phase, clamp_guide_phase, drivers_phase_completed, execute_quick_action,
    phase_completion, should_warn_before_update_lock, GuidePhaseDef, GuidePhaseKey,
    GuideQuickAction, GuideRiskLevel, GUIDE_PHASES,
};
use crate::model::{load_catalog, AppState, OptimizationDef, Section, SystemCapabilities, UserPreset};
use crate::presets::{apply_preset_batch, revert_preset_batch, BatchResult, BUILTIN_PRESETS};
use crate::snapshot::{OptimizationSnapshot, SnapshotStore};
use chrono::Utc;
use eframe::egui::{self, Color32, CornerRadius, RichText, Stroke, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;

pub const DEFAULT_HIDE_UNSUPPORTED: bool = true;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavTab {
    Guide,
    Optimizations,
    Presets,
    CttTools,
    Backups,
    SystemLogs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum StateFilter {
    All,
    ActiveOnly,
    Experimental,
    FeatureBreaking,
    Privacy,
}

struct PendingModal {
    opt: OptimizationDef,
    needs_advanced_warning: bool,
    needs_acknowledgement: bool,
    pre_driver_warning: Option<&'static str>,
}

enum WorkerOutcome {
    Single {
        opt_id: String,
        opt_name: String,
        is_apply: bool,
        is_restart: bool,
        result: Result<TweakResult, String>,
    },
    Batch {
        label: String,
        is_apply: bool,
        new_applied: HashSet<String>,
        needs_restart: bool,
        batch: BatchResult,
    },
    CttBatch {
        label: String,
        applied_ids: Vec<String>,
        errors: Vec<String>,
    },
    QuickAction {
        step_id: String,
        auto_complete: bool,
        dry_run: bool,
        result: Result<String, String>,
    },
}

pub struct HoneApp {
    catalog: Arc<Vec<OptimizationDef>>,
    ctt_tweaks: Arc<Vec<CttTweakDef>>,
    ctt_presets: HashMap<String, Vec<String>>,
    caps: Arc<SystemCapabilities>,
    store: Arc<SnapshotStore>,
    state: AppState,
    snapshots: Vec<OptimizationSnapshot>,

    active_tab: NavTab,
    selected_section: Option<Section>,
    selected_categories: HashSet<String>,
    state_filter: StateFilter,
    hide_unsupported: bool,
    search_query: String,
    expanded_details: HashSet<String>,
    expanded_presets: HashSet<String>,

    ctt_search: String,
    ctt_category: Option<String>,

    pending_modal: Option<PendingModal>,
    new_preset_name: String,
    logs: Vec<String>,
    banner_message: Option<(String, bool)>,

    in_flight_id: Option<String>,
    worker_rx: Option<Receiver<WorkerOutcome>>,
}

impl HoneApp {
    pub fn new(cc: &eframe::CreationContext<'_>, caps: SystemCapabilities) -> Self {
        Self::apply_theme(&cc.egui_ctx);
        let store = Arc::new(SnapshotStore::new());
        let state = store.load_state();
        let snapshots = store.list_snapshots();
        let catalog = Arc::new(load_catalog());
        let ctt_tweaks = Arc::new(load_ctt_tweaks());
        let ctt_presets = load_ctt_presets();

        let mut logs = Vec::new();
        logs.push(format!(
            "[{}] Loaded {} optimizations + {} CTT tweaks | OS: {} | Admin: {}",
            Utc::now().format("%H:%M:%S"),
            catalog.len(),
            ctt_tweaks.len(),
            caps.os_display,
            if caps.is_admin { "Yes" } else { "No" }
        ));

        let initial_tab = default_initial_tab(&state);
        Self {
            catalog,
            ctt_tweaks,
            ctt_presets,
            caps: Arc::new(caps),
            store,
            state,
            snapshots,
            active_tab: initial_tab,
            selected_section: None,
            selected_categories: HashSet::new(),
            state_filter: StateFilter::All,
            hide_unsupported: DEFAULT_HIDE_UNSUPPORTED,
            search_query: String::new(),
            expanded_details: HashSet::new(),
            expanded_presets: HashSet::new(),
            ctt_search: String::new(),
            ctt_category: None,
            pending_modal: None,
            new_preset_name: String::new(),
            logs,
            banner_message: None,
            in_flight_id: None,
            worker_rx: None,
        }
    }

    fn apply_theme(ctx: &egui::Context) {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = Color32::from_rgb(15, 18, 25);
        visuals.window_fill = Color32::from_rgb(22, 26, 36);
        visuals.extreme_bg_color = Color32::from_rgb(10, 12, 18);
        visuals.widgets.noninteractive.bg_fill = Color32::from_rgb(25, 30, 42);
        visuals.widgets.inactive.bg_fill = Color32::from_rgb(33, 39, 54);
        visuals.widgets.hovered.bg_fill = Color32::from_rgb(48, 56, 76);
        visuals.widgets.active.bg_fill = Color32::from_rgb(249, 115, 22);
        visuals.selection.bg_fill = Color32::from_rgb(249, 115, 22);
        ctx.set_visuals(visuals);
    }

    fn push_log(&mut self, msg: String) {
        let ts = Utc::now().format("%H:%M:%S");
        self.logs.insert(0, format!("[{ts}] {msg}"));
        if self.logs.len() > 300 {
            self.logs.truncate(300);
        }
    }

    fn start_toggle(&mut self, ctx: &egui::Context, opt: OptimizationDef, bypass_modals: bool) {
        if self.in_flight_id.is_some() {
            return;
        }
        let is_applied = self.state.applied_ids.contains(&opt.id);
        if !is_applied {
            if let Err(err) = check_apply_preconditions(&opt, &self.catalog, &self.state.applied_ids, &self.caps) {
                self.banner_message = Some((err.clone(), true));
                self.push_log(format!("Blocked '{}': {}", opt.name, err));
                return;
            }
            if !bypass_modals {
                if let Some(modal) = build_pending_modal(&opt, &self.caps, &self.state) {
                    self.pending_modal = Some(modal);
                    return;
                }
            }
        }

        self.in_flight_id = Some(opt.id.clone());
        let catalog = Arc::clone(&self.catalog);
        let caps = Arc::clone(&self.caps);
        let store = Arc::clone(&self.store);
        let applied = self.state.applied_ids.clone();
        let dry_run = self.state.dry_run_mode;
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let result = if opt.id == WINDOWS_RESET_ID && !is_applied {
                reset_windows_to_stock_defaults(&caps, &store, dry_run)
            } else if is_applied {
                revert_optimization(&opt, &catalog, &applied, &caps, &store, dry_run)
            } else {
                apply_optimization(&opt, &catalog, &applied, &caps, &store, dry_run)
            };
            let _ = tx.send(WorkerOutcome::Single {
                opt_id: opt.id,
                opt_name: opt.name,
                is_apply: !is_applied,
                is_restart: opt.is_restart,
                result,
            });
            ctx_clone.request_repaint();
        });
    }

    fn start_ctt_toggle(&mut self, ctx: &egui::Context, tweak: CttTweakDef) {
        if self.in_flight_id.is_some() {
            return;
        }
        let snap_id = snapshot_id_for_ctt(&tweak.id);
        let is_applied = self.state.applied_ids.contains(&snap_id);
        self.in_flight_id = Some(snap_id.clone());

        let caps = Arc::clone(&self.caps);
        let store = Arc::clone(&self.store);
        let dry_run = self.state.dry_run_mode;
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let result = if is_applied {
                revert_ctt_tweak(&tweak, &caps, &store, dry_run)
            } else {
                apply_ctt_tweak(&tweak, &caps, &store, dry_run)
            };
            let _ = tx.send(WorkerOutcome::Single {
                opt_id: snap_id,
                opt_name: format!("[CTT] {}", tweak.name),
                is_apply: !is_applied,
                is_restart: false,
                result,
            });
            ctx_clone.request_repaint();
        });
    }

    fn start_builtin_preset(&mut self, ctx: &egui::Context, title: String, ids: &'static [&'static str], is_apply: bool) {
        self.start_id_batch(ctx, title, ids.to_vec(), is_apply);
    }

    fn start_id_batch(&mut self, ctx: &egui::Context, label: String, ids: Vec<&'static str>, is_apply: bool) {
        if self.in_flight_id.is_some() || ids.is_empty() {
            return;
        }
        self.in_flight_id = Some(format!("preset_{label}"));
        let catalog = Arc::clone(&self.catalog);
        let caps = Arc::clone(&self.caps);
        let store = Arc::clone(&self.store);
        let mut applied = self.state.applied_ids.clone();
        let dry_run = self.state.dry_run_mode;
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let batch = if is_apply {
                apply_preset_batch(&ids, &catalog, &mut applied, &caps, &store, dry_run)
            } else {
                revert_preset_batch(&ids, &catalog, &mut applied, &caps, &store, dry_run)
            };
            let _ = tx.send(WorkerOutcome::Batch {
                label,
                is_apply,
                needs_restart: batch.needs_restart,
                new_applied: applied,
                batch,
            });
            ctx_clone.request_repaint();
        });
    }

    fn start_ctt_preset(&mut self, ctx: &egui::Context, label: String, ctt_ids: Vec<String>) {
        if self.in_flight_id.is_some() {
            return;
        }
        self.in_flight_id = Some(format!("ctt_preset_{label}"));
        let tweaks = Arc::clone(&self.ctt_tweaks);
        let caps = Arc::clone(&self.caps);
        let store = Arc::clone(&self.store);
        let existing_applied = self.state.applied_ids.clone();
        let dry_run = self.state.dry_run_mode;
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let mut applied_ids = Vec::new();
            let mut errors = Vec::new();
            for cid in ctt_ids {
                let snap_id = snapshot_id_for_ctt(&cid);
                if existing_applied.contains(&snap_id) {
                    continue;
                }
                if let Some(tweak) = tweaks.iter().find(|t| t.id == cid) {
                    if ctt_tweak_actions(tweak).is_ok() {
                        match apply_ctt_tweak(tweak, &caps, &store, dry_run) {
                            Ok(_) => applied_ids.push(snap_id),
                            Err(e) => errors.push(format!("{}: {}", tweak.name, e)),
                        }
                    }
                }
            }
            let _ = tx.send(WorkerOutcome::CttBatch {
                label,
                applied_ids,
                errors,
            });
            ctx_clone.request_repaint();
        });
    }

    fn poll_worker(&mut self) {
        if let Some(rx) = &self.worker_rx {
            if let Ok(outcome) = rx.try_recv() {
                self.in_flight_id = None;
                self.worker_rx = None;
                match outcome {
                    WorkerOutcome::Single {
                        opt_id,
                        opt_name,
                        is_apply,
                        is_restart,
                        result,
                    } => match result {
                        Ok(res) => {
                            if opt_id == WINDOWS_RESET_ID && is_apply {
                                if !res.dry_run {
                                    self.state.applied_ids.clear();
                                    self.state.pending_restart_ids.insert(opt_id.clone());
                                }
                            } else if is_apply {
                                self.state.applied_ids.insert(opt_id.clone());
                                if is_restart && !res.dry_run {
                                    self.state.pending_restart_ids.insert(opt_id.clone());
                                }
                            } else {
                                self.state.applied_ids.remove(&opt_id);
                                self.state.pending_restart_ids.remove(&opt_id);
                            }
                            let _ = self.store.save_state(&self.state);
                            self.snapshots = self.store.list_snapshots();

                            for w in &res.warnings {
                                self.push_log(format!("Notice ({}): {}", opt_name, w));
                            }
                            self.push_log(res.summary.clone());
                            self.banner_message = Some((res.summary, false));
                        }
                        Err(err) => {
                            self.push_log(format!("Error ({}): {}", opt_name, err));
                            self.banner_message = Some((err, true));
                        }
                    },
                    WorkerOutcome::Batch {
                        label,
                        is_apply,
                        new_applied,
                        needs_restart,
                        batch,
                    } => {
                        self.state.applied_ids = new_applied;
                        if is_apply && needs_restart {
                            self.state.pending_restart_ids.insert(format!("preset_{label}"));
                        }
                        let _ = self.store.save_state(&self.state);
                        self.snapshots = self.store.list_snapshots();
                        let verb = if is_apply { "applied" } else { "reverted" };
                        let msg = format!(
                            "Preset '{}' {}: {} {}, {} skipped, {} errors",
                            label,
                            verb,
                            batch.applied_count,
                            verb,
                            batch.skipped_count,
                            batch.errors.len()
                        );
                        for e in &batch.errors {
                            self.push_log(format!("Preset error ({label}): {e}"));
                        }
                        self.push_log(msg.clone());
                        self.banner_message = Some((msg, !batch.errors.is_empty()));
                    }
                    WorkerOutcome::CttBatch {
                        label,
                        applied_ids,
                        errors,
                    } => {
                        let cnt = applied_ids.len();
                        for id in applied_ids {
                            self.state.applied_ids.insert(id);
                        }
                        let _ = self.store.save_state(&self.state);
                        self.snapshots = self.store.list_snapshots();
                        let msg = format!(
                            "CTT Preset '{}' applied: {} applied, {} errors",
                            label,
                            cnt,
                            errors.len()
                        );
                        for e in &errors {
                            self.push_log(format!("CTT preset error ({label}): {e}"));
                        }
                        self.push_log(msg.clone());
                        self.banner_message = Some((msg, !errors.is_empty()));
                    }
                    WorkerOutcome::QuickAction {
                        step_id,
                        auto_complete,
                        dry_run,
                        result,
                    } => match result {
                        Ok(msg) => {
                            if auto_complete && !dry_run {
                                self.state.completed_guide_steps.insert(step_id);
                                let _ = self.store.save_state(&self.state);
                            }
                            self.push_log(msg.clone());
                            self.banner_message = Some((msg, false));
                        }
                        Err(err) => {
                            self.push_log(format!("Guide action error: {err}"));
                            self.banner_message = Some((err, true));
                        }
                    },
                }
            }
        }
    }

    fn filtered_items(&self, section: Section) -> Vec<&OptimizationDef> {
        filter_catalog_items(
            &self.catalog,
            section,
            &self.caps,
            &self.state.applied_ids,
            &self.selected_categories,
            self.state_filter,
            self.hide_unsupported,
            &self.search_query,
        )
    }
}

impl eframe::App for HoneApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll_worker();

        // Top Header Bar
        egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(19, 23, 33))
                    .inner_margin(egui::Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("HONE-RS")
                            .size(20.0)
                            .strong()
                            .color(Color32::from_rgb(249, 115, 22)),
                    );
                    ui.label(
                        RichText::new("Native Rust PC Optimizer")
                            .size(13.0)
                            .color(Color32::from_rgb(148, 163, 184)),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.caps.is_admin {
                            badge(ui, "Administrator", Color32::from_rgb(22, 101, 52), Color32::from_rgb(134, 239, 172));
                        } else {
                            if ui
                                .button(RichText::new("Restart as Admin").color(Color32::WHITE))
                                .clicked()
                            {
                                if let Err(e) = relaunch_as_admin() {
                                    self.banner_message = Some((e, true));
                                }
                            }
                            badge(ui, "Standard User", Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 186, 116));
                        }

                        let mut dry = self.state.dry_run_mode;
                        if ui
                            .checkbox(&mut dry, "Dry-Run Mode (Simulate)")
                            .changed()
                        {
                            self.state.dry_run_mode = dry;
                            let _ = self.store.save_state(&self.state);
                        }

                        badge(
                            ui,
                            &format!("{} / {} Active", self.state.applied_ids.len(), self.catalog.len()),
                            Color32::from_rgb(30, 41, 59),
                            Color32::from_rgb(226, 232, 240),
                        );
                    });
                });
            });

        // Left Sidebar
        egui::SidePanel::left("sidebar")
            .exact_width(195.0)
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(18, 21, 30))
                    .inner_margin(egui::Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
                for (tab, label) in [
                    (NavTab::Guide, "Guided Setup"),
                    (NavTab::Optimizations, "Optimizations"),
                    (NavTab::Presets, "Presets (Basic / Max)"),
                    (NavTab::CttTools, "CTT WinUtil (69)"),
                    (NavTab::Backups, "Backups & Snapshots"),
                    (NavTab::SystemLogs, "System Info & Logs"),
                ] {
                    let selected = self.active_tab == tab;
                    let fill = if selected {
                        Color32::from_rgb(249, 115, 22)
                    } else {
                        Color32::from_rgb(27, 32, 46)
                    };
                    let txt_color = if selected {
                        Color32::from_rgb(15, 18, 25)
                    } else {
                        Color32::from_rgb(226, 232, 240)
                    };
                    let btn = egui::Button::new(RichText::new(label).strong().color(txt_color))
                        .fill(fill)
                        .min_size(Vec2::new(170.0, 34.0))
                        .corner_radius(CornerRadius::same(6));
                    if ui.add(btn).clicked() {
                        self.active_tab = tab;
                    }
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(RichText::new("Detected Hardware").strong().size(12.0).color(Color32::from_rgb(148, 163, 184)));
                ui.label(RichText::new(&self.caps.os_display).size(11.0));
                if self.caps.gpu_names.is_empty() {
                    ui.label(RichText::new("GPU: Not detected").size(11.0).color(Color32::GRAY));
                } else {
                    for g in &self.caps.gpu_names {
                        ui.label(RichText::new(format!("GPU: {g}")).size(11.0));
                    }
                }
                ui.label(RichText::new(format!("HDD Present: {}", if self.caps.has_hdd { "Yes" } else { "No" })).size(11.0));
            });

        // Bottom Restart / Status Banner
        if !self.state.pending_restart_ids.is_empty() || self.banner_message.is_some() {
            egui::TopBottomPanel::bottom("bottom_banner")
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(23, 28, 40))
                        .inner_margin(egui::Margin::symmetric(16, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        if !self.state.pending_restart_ids.is_empty() {
                            badge(
                                ui,
                                &format!("Restart recommended ({} change(s) pending reboot)", self.state.pending_restart_ids.len()),
                                Color32::from_rgb(146, 64, 14),
                                Color32::from_rgb(254, 243, 199),
                            );
                        }
                        if let Some((msg, is_err)) = &self.banner_message {
                            let color = if *is_err {
                                Color32::from_rgb(248, 113, 113)
                            } else {
                                Color32::from_rgb(74, 222, 128)
                            };
                            ui.label(RichText::new(msg).color(color));
                        }
                    });
                });
        }

        // Main Content Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(Color32::from_rgb(15, 18, 25))
                    .inner_margin(egui::Margin::symmetric(18, 14)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Guide => self.render_guide(ctx, ui),
                NavTab::Optimizations => self.render_optimizations(ctx, ui),
                NavTab::Presets => self.render_presets(ctx, ui),
                NavTab::CttTools => self.render_ctt_tools(ctx, ui),
                NavTab::Backups => self.render_backups(ctx, ui),
                NavTab::SystemLogs => self.render_system_logs(ui),
            });

        // Confirmation / Warning Modal
        if let Some(modal) = self.pending_modal.take() {
            let mut keep_open = true;
            let mut confirmed = false;
            egui::Window::new("Optimization Confirmation")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_max_width(460.0);
                    ui.label(RichText::new(&modal.opt.name).size(17.0).strong().color(Color32::WHITE));
                    ui.add_space(6.0);
                    if modal.needs_advanced_warning {
                        ui.label(
                            RichText::new("Expert / Advanced Warning: These tweaks modify core Windows security, services, or system behavior. Only proceed if you understand the impact.")
                                .color(Color32::from_rgb(251, 191, 36)),
                        );
                        ui.add_space(6.0);
                    }
                    if let Some(pre_warn) = modal.pre_driver_warning {
                        ui.label(RichText::new(pre_warn).color(Color32::from_rgb(251, 191, 36)));
                        ui.add_space(6.0);
                    }
                    if modal.needs_acknowledgement {
                        ui.label(RichText::new(&modal.opt.acknowledgement_description).color(Color32::from_rgb(226, 232, 240)));
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Confirm & Apply").color(Color32::BLACK).strong())
                                    .fill(Color32::from_rgb(249, 115, 22)),
                            )
                            .clicked()
                        {
                            confirmed = true;
                            keep_open = false;
                        }
                        if ui.button("Cancel").clicked() {
                            keep_open = false;
                        }
                    });
                });

            if confirmed {
                if modal.needs_advanced_warning {
                    self.state.advanced_warning_acknowledged = true;
                    let _ = self.store.save_state(&self.state);
                }
                self.start_toggle(ctx, modal.opt, true);
            } else if keep_open {
                self.pending_modal = Some(modal);
            }
        }
    }
}

impl HoneApp {
    fn render_optimizations(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        // Filter Toolbar
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Search:").strong());
            ui.add(egui::TextEdit::singleline(&mut self.search_query).hint_text("Search 89 optimizations...").desired_width(230.0));
            ui.checkbox(&mut self.hide_unsupported, "Hide unsupported for this PC");
        });
        ui.add_space(6.0);

        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new("Categories:").size(12.0).color(Color32::GRAY));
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

        egui::ScrollArea::vertical().show(ui, |ui| {
            let mut total_shown = 0;
            for sec in sections {
                let items: Vec<OptimizationDef> = self.filtered_items(sec).into_iter().cloned().collect();
                if items.is_empty() {
                    continue;
                }
                total_shown += items.len();
                ui.add_space(10.0);
                ui.label(RichText::new(format!("{} ({})", sec.title(), items.len())).size(18.0).strong().color(Color32::WHITE));
                ui.label(RichText::new(sec.description()).size(12.0).color(Color32::from_rgb(148, 163, 184)));
                ui.add_space(6.0);

                for opt in items {
                    let is_applied = self.state.applied_ids.contains(&opt.id);
                    let supported = self.caps.supports_optimization(&opt);
                    let is_busy = self.in_flight_id.as_deref() == Some(opt.id.as_str());

                    let border_color = if is_applied {
                        Color32::from_rgb(34, 197, 94)
                    } else {
                        Color32::from_rgb(45, 53, 72)
                    };

                    egui::Frame::NONE
                        .fill(Color32::from_rgb(22, 27, 38))
                        .stroke(Stroke::new(1.0_f32, border_color))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.set_max_width((ui.available_width() - 150.0).max(240.0));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(RichText::new(&opt.name).size(14.5).strong().color(Color32::WHITE));
                                        for cat in &opt.categories {
                                            badge(ui, cat, Color32::from_rgb(30, 41, 59), Color32::from_rgb(148, 163, 184));
                                        }
                                        if opt.is_restart {
                                            badge(ui, "Restart", Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 186, 116));
                                        }
                                        for tag in &opt.tags {
                                            let (bg, fg) = match tag.as_str() {
                                                "Feature Breaking" => (Color32::from_rgb(127, 29, 29), Color32::from_rgb(252, 165, 165)),
                                                "Experimental" => (Color32::from_rgb(88, 28, 135), Color32::from_rgb(216, 180, 254)),
                                                _ => (Color32::from_rgb(23, 37, 84), Color32::from_rgb(147, 197, 253)),
                                            };
                                            badge(ui, tag, bg, fg);
                                        }
                                        if !supported {
                                            badge(ui, "Unsupported on this PC", Color32::from_rgb(63, 63, 70), Color32::from_rgb(212, 212, 216));
                                        }
                                    });
                                    ui.add_space(3.0);
                                    ui.label(RichText::new(&opt.description).size(12.5).color(Color32::from_rgb(203, 213, 225)));
                                    if let Some(warn) = should_warn_before_update_lock(&opt.id, &self.caps, &self.state.completed_guide_steps) {
                                        ui.label(RichText::new(warn).size(11.5).color(Color32::from_rgb(251, 191, 36)));
                                    }
                                });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    let btn_label = if is_busy {
                                        "Working..."
                                    } else if is_applied {
                                        "Revert"
                                    } else {
                                        "Activate"
                                    };
                                    let btn_fill = if is_applied {
                                        Color32::from_rgb(220, 38, 38)
                                    } else if supported {
                                        Color32::from_rgb(249, 115, 22)
                                    } else {
                                        Color32::from_rgb(55, 65, 81)
                                    };
                                    let btn = egui::Button::new(RichText::new(btn_label).strong().color(Color32::WHITE))
                                        .fill(btn_fill)
                                        .min_size(Vec2::new(88.0, 30.0));
                                    if ui.add_enabled(!is_busy && self.in_flight_id.is_none(), btn).clicked() {
                                        toggle_target = Some(opt.clone());
                                    }

                                    let expanded = self.expanded_details.contains(&opt.id);
                                    if ui.button(if expanded { "Hide Logic" } else { "Inspect Logic" }).clicked() {
                                        if expanded {
                                            self.expanded_details.remove(&opt.id);
                                        } else {
                                            self.expanded_details.insert(opt.id.clone());
                                        }
                                    }
                                });
                            });

                            if self.expanded_details.contains(&opt.id) {
                                ui.add_space(6.0);
                                ui.separator();
                                if let Some(acts) = actions_for_id(&opt.id) {
                                    for a in acts {
                                        ui.label(RichText::new(describe_action(&a)).monospace().size(11.0).color(Color32::from_rgb(148, 163, 184)));
                                    }
                                }
                            }
                        });
                    ui.add_space(6.0);
                }
            }

            if total_shown == 0 {
                ui.add_space(30.0);
                ui.label(RichText::new("No optimizations match your active filters.").color(Color32::GRAY));
            }
        });

        if let Some(opt) = toggle_target {
            self.start_toggle(ctx, opt, false);
        }
    }

    fn render_backups(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut trigger_reset = false;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Saved Rollback Snapshots").size(18.0).strong());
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
                            let msg = format!("Exported full backup to {}", p.display());
                            self.push_log(msg.clone());
                            self.banner_message = Some((msg, false));
                        }
                        Err(e) => self.banner_message = Some((e, true)),
                    }
                }
            });
        });
        if trigger_reset {
            self.start_toggle(ctx, reset_def(), false);
        }
        ui.label(
            RichText::new(format!("Snapshot directory: {}", self.store.data_dir().display()))
                .size(11.5)
                .color(Color32::GRAY),
        );
        ui.add_space(10.0);

        let mut revert_id: Option<String> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            if self.snapshots.is_empty() {
                ui.label(RichText::new("No optimization snapshots recorded yet. Activate any optimization to create an automatic rollback snapshot.").color(Color32::GRAY));
            }
            for snap in &self.snapshots {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(22, 27, 38))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(45, 53, 72)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&snap.optimization_name).strong().size(14.0));
                                ui.label(
                                    RichText::new(format!("Applied: {} | Recorded actions: {}", snap.applied_at, snap.actions.len()))
                                        .size(11.5)
                                        .color(Color32::GRAY),
                                );
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Restore / Revert").clicked() {
                                    revert_id = Some(snap.optimization_id.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }
        });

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

    fn render_presets(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.label(RichText::new("Built-in Optimization Presets").size(18.0).strong());
        ui.label(
            RichText::new("One-click profiles automatically skip hardware/OS-unsupported tweaks and record rollback snapshots for every applied change.")
                .size(12.0)
                .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(8.0);

        let mut builtin_action: Option<(String, &'static [&'static str], bool)> = None;
        let busy = self.in_flight_id.is_some();

        egui::ScrollArea::vertical().show(ui, |ui| {
            for p in &BUILTIN_PRESETS {
                let supported_ids: Vec<&OptimizationDef> = p
                    .ids
                    .iter()
                    .filter_map(|id| self.catalog.iter().find(|o| o.id == *id))
                    .filter(|o| self.caps.supports_optimization(o))
                    .collect();
                let active_in_preset = supported_ids
                    .iter()
                    .filter(|o| self.state.applied_ids.contains(&o.id))
                    .count();

                let accent = match p.key {
                    "basic" => Color32::from_rgb(34, 197, 94),
                    "intermediate" => Color32::from_rgb(249, 115, 22),
                    _ => Color32::from_rgb(239, 68, 68),
                };

                egui::Frame::NONE
                    .fill(Color32::from_rgb(22, 27, 38))
                    .stroke(Stroke::new(1.0_f32, accent))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 250.0).max(240.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(p.title).size(16.0).strong().color(Color32::WHITE));
                                    badge(ui, p.subtitle, Color32::from_rgb(30, 41, 59), Color32::from_rgb(226, 232, 240));
                                    badge(
                                        ui,
                                        &format!("{active_in_preset} / {} active", supported_ids.len()),
                                        Color32::from_rgb(20, 83, 45),
                                        Color32::from_rgb(134, 239, 172),
                                    );
                                });
                                ui.add_space(4.0);
                                ui.label(RichText::new(p.description).size(12.5).color(Color32::from_rgb(203, 213, 225)));
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui
                                    .add_enabled(
                                        !busy,
                                        egui::Button::new(RichText::new(if busy { "Working..." } else { "Apply Preset" }).strong().color(Color32::WHITE))
                                            .fill(accent)
                                            .min_size(Vec2::new(100.0, 30.0)),
                                    )
                                    .clicked()
                                {
                                    builtin_action = Some((p.title.to_string(), p.ids, true));
                                }
                                if active_in_preset > 0
                                    && ui
                                        .add_enabled(!busy, egui::Button::new("Revert Preset"))
                                        .clicked()
                                {
                                    builtin_action = Some((p.title.to_string(), p.ids, false));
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
                            ui.add_space(6.0);
                            ui.separator();
                            for opt in &supported_ids {
                                let mark = if self.state.applied_ids.contains(&opt.id) { "[ON ]" } else { "[OFF]" };
                                ui.label(RichText::new(format!("{mark} {} ({})", opt.name, opt.section.title())).size(11.5).monospace());
                            }
                        }
                    });
                ui.add_space(8.0);
            }

            ui.add_space(10.0);
            ui.separator();
            ui.add_space(8.0);
            ui.label(RichText::new("Custom Saved Presets").size(16.0).strong());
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
                        self.push_log(format!("Saved preset '{name}'"));
                    }
                }
            });
            ui.add_space(8.0);

            let mut delete_idx: Option<usize> = None;
            let mut apply_ids: Option<Vec<String>> = None;

            for (idx, preset) in self.state.saved_presets.iter().enumerate() {
                egui::Frame::NONE
                    .fill(Color32::from_rgb(22, 27, 38))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgb(45, 53, 72)))
                    .corner_radius(CornerRadius::same(6))
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(&preset.name).strong());
                                ui.label(RichText::new(format!("{} optimizations | Created {}", preset.optimization_ids.len(), preset.created_at)).size(11.5).color(Color32::GRAY));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.button("Delete").clicked() {
                                    delete_idx = Some(idx);
                                }
                                if ui.button("Apply Next Missing").clicked() {
                                    apply_ids = Some(preset.optimization_ids.clone());
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }

            if let Some(i) = delete_idx {
                self.state.saved_presets.remove(i);
                let _ = self.store.save_state(&self.state);
            }
            if let Some(ids) = apply_ids {
                if let Some(next_id) = ids.into_iter().find(|id| !self.state.applied_ids.contains(id)) {
                    if let Some(opt) = self.catalog.iter().find(|o| o.id == next_id).cloned() {
                        self.start_toggle(ctx, opt, true);
                    }
                }
            }
        });

        if let Some((title, ids, is_apply)) = builtin_action {
            self.start_builtin_preset(ctx, title, ids, is_apply);
        }
    }

    fn render_ctt_tools(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(RichText::new("Chris Titus Tech WinUtil (CTT) Integration").size(18.0).strong());
                ui.label(
                    RichText::new("69 official CTT WinUtil tweaks integrated with rollback snapshots, plus direct launch of the bundled official winutil.ps1 GUI.")
                        .size(12.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .add(
                        egui::Button::new(RichText::new("Launch Official CTT WinUtil GUI").strong().color(Color32::WHITE))
                            .fill(Color32::from_rgb(37, 99, 235))
                            .min_size(Vec2::new(210.0, 32.0)),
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
            ui.label(RichText::new("CTT Presets:").strong().size(12.0));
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
            ui.label(RichText::new("Search CTT:").strong());
            ui.add(egui::TextEdit::singleline(&mut self.ctt_search).hint_text("Search CTT tweaks...").desired_width(220.0));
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

        egui::ScrollArea::vertical().show(ui, |ui| {
            for t in filtered {
                let snap_id = snapshot_id_for_ctt(&t.id);
                let is_applied = self.state.applied_ids.contains(&snap_id);
                let is_busy = self.in_flight_id.as_deref() == Some(snap_id.as_str());
                let acts_res = ctt_tweak_actions(&t);

                egui::Frame::NONE
                    .fill(Color32::from_rgb(22, 27, 38))
                    .stroke(Stroke::new(
                        1.0_f32,
                        if is_applied {
                            Color32::from_rgb(34, 197, 94)
                        } else {
                            Color32::from_rgb(45, 53, 72)
                        },
                    ))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 180.0).max(240.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(&t.name).size(14.0).strong().color(Color32::WHITE));
                                    badge(ui, &t.category.replace("z__", ""), Color32::from_rgb(30, 41, 59), Color32::from_rgb(148, 163, 184));
                                });
                                if !t.description.is_empty() {
                                    ui.label(RichText::new(&t.description).size(12.0).color(Color32::from_rgb(203, 213, 225)));
                                }
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if acts_res.is_ok() {
                                    let btn_lbl = if is_busy {
                                        "Working..."
                                    } else if is_applied {
                                        "Revert"
                                    } else {
                                        "Activate"
                                    };
                                    let btn_fill = if is_applied {
                                        Color32::from_rgb(220, 38, 38)
                                    } else {
                                        Color32::from_rgb(37, 99, 235)
                                    };
                                    if ui
                                        .add_enabled(
                                            !is_busy && self.in_flight_id.is_none(),
                                            egui::Button::new(RichText::new(btn_lbl).strong().color(Color32::WHITE))
                                                .fill(btn_fill)
                                                .min_size(Vec2::new(86.0, 28.0)),
                                        )
                                        .clicked()
                                    {
                                        ctt_toggle_target = Some(t.clone());
                                    }
                                } else {
                                    badge(ui, "Use WinUtil GUI", Color32::from_rgb(55, 65, 81), Color32::from_rgb(209, 213, 219));
                                }

                                let exp = self.expanded_details.contains(&snap_id);
                                if ui.button(if exp { "Hide Logic" } else { "Inspect Logic" }).clicked() {
                                    if exp {
                                        self.expanded_details.remove(&snap_id);
                                    } else {
                                        self.expanded_details.insert(snap_id.clone());
                                    }
                                }
                            });
                        });

                        if self.expanded_details.contains(&snap_id) {
                            ui.add_space(6.0);
                            ui.separator();
                            if let Ok(acts) = acts_res {
                                for a in acts {
                                    ui.label(RichText::new(describe_dyn_action(&a)).monospace().size(11.0).color(Color32::from_rgb(148, 163, 184)));
                                }
                            } else if let Err(msg) = acts_res {
                                ui.label(RichText::new(msg).size(11.5).color(Color32::GRAY));
                            }
                        }
                    });
                ui.add_space(6.0);
            }
        });

        if let Some(t) = ctt_toggle_target {
            self.start_ctt_toggle(ctx, t);
        }
    }

    fn render_system_logs(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("System Capabilities & Execution Log").size(18.0).strong());
        ui.add_space(6.0);
        ui.label(format!("OS: {}", self.caps.os_display));
        ui.label(format!("Administrator: {}", self.caps.is_admin));
        ui.label(format!(
            "GPU Flags -> NVIDIA: {} | AMD: {} | Intel: {}",
            self.caps.has_nvidia, self.caps.has_amd, self.caps.has_intel_gpu
        ));
        ui.label(format!("HDD Present: {}", self.caps.has_hdd));
        ui.add_space(10.0);
        ui.separator();
        ui.add_space(6.0);

        egui::ScrollArea::vertical().show(ui, |ui| {
            for line in &self.logs {
                ui.label(RichText::new(line).monospace().size(11.5));
            }
        });
    }

    fn render_guide(&mut self, ctx: &egui::Context, ui: &mut egui::Ui) {
        let mut active_idx = clamp_guide_phase(self.state.active_guide_phase);
        if active_idx != self.state.active_guide_phase {
            self.state.active_guide_phase = active_idx;
            let _ = self.store.save_state(&self.state);
        }

        ui.label(RichText::new("Fresh Windows Gaming Setup Guide").size(18.0).strong());
        ui.label(
            RichText::new("Follow Steps 1 -> 6 in order: safety backup & drivers first, then safe essentials, good-to-have tweaks, power-user tuning, and increasingly niche tweaks.")
                .size(12.0)
                .color(Color32::from_rgb(148, 163, 184)),
        );
        ui.add_space(8.0);

        // 6-Step Horizontal Stepper
        let mut clicked_phase: Option<usize> = None;
        ui.horizontal_wrapped(|ui| {
            for (idx, p) in GUIDE_PHASES.iter().enumerate() {
                let (done, total) = phase_completion(
                    p,
                    &self.catalog,
                    &self.caps,
                    &self.state.applied_ids,
                    &self.state.completed_guide_steps,
                );
                let is_current = idx == active_idx;
                let all_done = total > 0 && done == total;
                let fill = if is_current {
                    Color32::from_rgb(249, 115, 22)
                } else if all_done {
                    Color32::from_rgb(20, 83, 45)
                } else {
                    Color32::from_rgb(30, 41, 59)
                };
                let fg = if is_current {
                    Color32::from_rgb(15, 18, 25)
                } else {
                    Color32::from_rgb(226, 232, 240)
                };
                let short_title = match p.key {
                    GuidePhaseKey::SafetyBackup => "1. Safety",
                    GuidePhaseKey::DriversSetup => "2. Drivers",
                    GuidePhaseKey::EssentialTweaks => "3. Essential",
                    GuidePhaseKey::GoodToHave => "4. Good-to-Have",
                    GuidePhaseKey::PowerUser => "5. Power User",
                    GuidePhaseKey::NicheExtreme => "6. Niche & Risk",
                };
                let label = format!("{short_title} ({done}/{total})");
                if ui
                    .add(
                        egui::Button::new(RichText::new(label).strong().size(12.0).color(fg))
                            .fill(fill)
                            .corner_radius(CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    clicked_phase = Some(idx);
                }
            }
        });

        if let Some(idx) = clicked_phase {
            active_idx = clamp_guide_phase(idx);
            self.state.active_guide_phase = active_idx;
            let _ = self.store.save_state(&self.state);
        }

        let phase = &GUIDE_PHASES[active_idx];
        let (done, total) = phase_completion(
            phase,
            &self.catalog,
            &self.caps,
            &self.state.applied_ids,
            &self.state.completed_guide_steps,
        );
        let batch_ids = phase_batch_tweak_ids(phase, &self.catalog, &self.caps, &self.state.applied_ids);
        let drivers_ready = drivers_phase_completed(&self.caps, &self.state.completed_guide_steps);

        ui.add_space(8.0);
        let (risk_bg, risk_fg) = match phase.risk {
            GuideRiskLevel::Safe => (Color32::from_rgb(20, 83, 45), Color32::from_rgb(134, 239, 172)),
            GuideRiskLevel::Low => (Color32::from_rgb(30, 58, 138), Color32::from_rgb(147, 197, 253)),
            GuideRiskLevel::Moderate => (Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 186, 116)),
            GuideRiskLevel::High => (Color32::from_rgb(127, 29, 29), Color32::from_rgb(252, 165, 165)),
        };

        egui::Frame::NONE
            .fill(Color32::from_rgb(22, 27, 38))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(45, 53, 72)))
            .corner_radius(CornerRadius::same(8))
            .inner_margin(egui::Margin::same(12))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Step {}: {}", phase.step_number, phase.title))
                            .size(16.0)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    badge(ui, phase.risk.label(), risk_bg, risk_fg);
                    badge(
                        ui,
                        &format!("{done} / {total} completed"),
                        Color32::from_rgb(30, 41, 59),
                        Color32::from_rgb(226, 232, 240),
                    );
                });
                ui.add_space(4.0);
                ui.label(RichText::new(phase.subtitle).size(12.5).color(Color32::from_rgb(226, 232, 240)));
                ui.label(
                    RichText::new(format!("Why this order: {}", phase.why_this_order))
                        .size(12.0)
                        .color(Color32::from_rgb(148, 163, 184)),
                );
                ui.add_space(6.0);

                ui.horizontal_wrapped(|ui| {
                    if active_idx > 0 && ui.button("<- Previous Step").clicked() {
                        self.state.active_guide_phase = active_idx - 1;
                        let _ = self.store.save_state(&self.state);
                    }
                    if active_idx + 1 < GUIDE_PHASES.len() && ui.button("Next Step ->").clicked() {
                        self.state.active_guide_phase = active_idx + 1;
                        let _ = self.store.save_state(&self.state);
                    }
                    if phase.allow_batch_apply && !batch_ids.is_empty() {
                        let busy = self.in_flight_id.is_some();
                        if ui
                            .add_enabled(
                                !busy,
                                egui::Button::new(
                                    RichText::new(format!("Apply Remaining Step Tweaks ({})", batch_ids.len()))
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(249, 115, 22)),
                            )
                            .clicked()
                        {
                            self.start_id_batch(ctx, format!("Step {}", phase.step_number), batch_ids.clone(), true);
                        }
                    }
                });
            });

        if phase.key == GuidePhaseKey::NicheExtreme && !drivers_ready {
            ui.add_space(6.0);
            egui::Frame::NONE
                .fill(Color32::from_rgb(69, 26, 3))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(217, 119, 6)))
                .corner_radius(CornerRadius::same(6))
                .inner_margin(egui::Margin::same(10))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new("Reminder: Phase 2 (Windows Updates & Core Drivers) is not marked complete yet. Finish drivers before locking Windows or Driver updates.")
                            .size(12.0)
                            .color(Color32::from_rgb(254, 243, 199)),
                    );
                });
        }

        ui.add_space(8.0);
        let checklist = checklist_for_phase(phase.key, &self.caps);
        let mut toggle_opt: Option<OptimizationDef> = None;
        let mut toggle_ctt: Option<CttTweakDef> = None;
        let mut run_quick_action: Option<(String, GuideQuickAction)> = None;
        let mut state_dirty = false;

        egui::ScrollArea::vertical().show(ui, |ui| {
            for item in checklist {
                let ctt_applied = item
                    .ctt_tweak_id
                    .map(|cid| self.state.applied_ids.contains(&snapshot_id_for_ctt(cid)))
                    .unwrap_or(false);
                let mut checked = ctt_applied || self.state.completed_guide_steps.contains(&item.id);
                let border = if checked {
                    Color32::from_rgb(34, 197, 94)
                } else {
                    Color32::from_rgb(45, 53, 72)
                };

                egui::Frame::NONE
                    .fill(Color32::from_rgb(22, 27, 38))
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 210.0).max(240.0));
                                if ui
                                    .checkbox(&mut checked, RichText::new(&item.title).size(14.0).strong().color(Color32::WHITE))
                                    .changed()
                                {
                                    if checked {
                                        self.state.completed_guide_steps.insert(item.id.clone());
                                    } else {
                                        self.state.completed_guide_steps.remove(&item.id);
                                    }
                                    state_dirty = true;
                                }
                                ui.label(RichText::new(&item.detail).size(12.0).color(Color32::from_rgb(203, 213, 225)));
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if let Some(cid) = item.ctt_tweak_id {
                                    if let Some(tweak) = self.ctt_tweaks.iter().find(|t| t.id == cid) {
                                        let busy = self.in_flight_id.is_some();
                                        let lbl = if ctt_applied { "Revert CTT" } else { "Run CTT" };
                                        let fill = if ctt_applied {
                                            Color32::from_rgb(220, 38, 38)
                                        } else {
                                            Color32::from_rgb(37, 99, 235)
                                        };
                                        if ui
                                            .add_enabled(!busy, egui::Button::new(RichText::new(lbl).strong().color(Color32::WHITE)).fill(fill))
                                            .clicked()
                                        {
                                            toggle_ctt = Some(tweak.clone());
                                        }
                                    }
                                }
                                if let Some(qa) = &item.quick_action {
                                    let qa_busy = self.in_flight_id.as_deref() == Some(item.id.as_str());
                                    let btn_lbl = if qa_busy {
                                        "Working..."
                                    } else {
                                        match qa {
                                            GuideQuickAction::ExportBaselineBackup => "Export Backup JSON",
                                            GuideQuickAction::CreateRestorePoint => "Create Restore Point",
                                            GuideQuickAction::OpenWindowsUpdate => "Open Windows Update",
                                            GuideQuickAction::OpenDeviceManager => "Open Device Manager",
                                            GuideQuickAction::OpenSystemProtection => "System Protection",
                                            GuideQuickAction::OpenUrl(_) => "Open Driver Page",
                                        }
                                    };
                                    let enabled = !qa.runs_in_background() || self.in_flight_id.is_none();
                                    if ui.add_enabled(enabled, egui::Button::new(btn_lbl)).clicked() {
                                        run_quick_action = Some((item.id.clone(), qa.clone()));
                                    }
                                }
                            });
                        });
                    });
                ui.add_space(6.0);
            }

            let mut current_tier: Option<&str> = None;
            for entry in phase.tweak_entries {
                let Some(opt) = self.catalog.iter().find(|o| o.id == entry.id).cloned() else {
                    continue;
                };
                if current_tier != Some(entry.tier_label) {
                    current_tier = Some(entry.tier_label);
                    ui.add_space(8.0);
                    ui.label(RichText::new(entry.tier_label).size(15.0).strong().color(Color32::from_rgb(249, 115, 22)));
                    ui.add_space(4.0);
                }

                let is_applied = self.state.applied_ids.contains(&opt.id);
                let supported = self.caps.supports_optimization(&opt);
                let is_busy = self.in_flight_id.as_deref() == Some(opt.id.as_str());
                let lock_warning = should_warn_before_update_lock(&opt.id, &self.caps, &self.state.completed_guide_steps);
                let border = if is_applied {
                    Color32::from_rgb(34, 197, 94)
                } else {
                    Color32::from_rgb(45, 53, 72)
                };

                egui::Frame::NONE
                    .fill(Color32::from_rgb(22, 27, 38))
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(CornerRadius::same(8))
                    .inner_margin(egui::Margin::same(11))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.set_max_width((ui.available_width() - 160.0).max(240.0));
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new(&opt.name).size(14.0).strong().color(Color32::WHITE));
                                    badge(ui, opt.section.title(), Color32::from_rgb(30, 41, 59), Color32::from_rgb(148, 163, 184));
                                    if opt.is_restart {
                                        badge(ui, "Restart", Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 186, 116));
                                    }
                                    if !supported {
                                        badge(ui, "Unsupported on this PC", Color32::from_rgb(63, 63, 70), Color32::from_rgb(212, 212, 216));
                                    }
                                });
                                ui.label(RichText::new(entry.note).size(12.0).color(Color32::from_rgb(203, 213, 225)));
                                if let Some(warn) = lock_warning {
                                    ui.label(RichText::new(warn).size(11.5).color(Color32::from_rgb(251, 191, 36)));
                                }
                            });

                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let btn_lbl = if is_busy {
                                    "Working..."
                                } else if is_applied {
                                    "Revert"
                                } else {
                                    "Activate"
                                };
                                let btn_fill = if is_applied {
                                    Color32::from_rgb(220, 38, 38)
                                } else if supported {
                                    Color32::from_rgb(249, 115, 22)
                                } else {
                                    Color32::from_rgb(55, 65, 81)
                                };
                                if ui
                                    .add_enabled(
                                        !is_busy && self.in_flight_id.is_none(),
                                        egui::Button::new(RichText::new(btn_lbl).strong().color(Color32::WHITE))
                                            .fill(btn_fill)
                                            .min_size(Vec2::new(86.0, 28.0)),
                                    )
                                    .clicked()
                                {
                                    toggle_opt = Some(opt.clone());
                                }

                                let exp = self.expanded_details.contains(&opt.id);
                                if ui.button(if exp { "Hide Logic" } else { "Inspect Logic" }).clicked() {
                                    if exp {
                                        self.expanded_details.remove(&opt.id);
                                    } else {
                                        self.expanded_details.insert(opt.id.clone());
                                    }
                                }
                            });
                        });

                        if self.expanded_details.contains(&opt.id) {
                            ui.add_space(6.0);
                            ui.separator();
                            ui.label(RichText::new(&opt.description).size(11.5).color(Color32::from_rgb(148, 163, 184)));
                            if let Some(acts) = actions_for_id(&opt.id) {
                                for a in acts {
                                    ui.label(RichText::new(describe_action(&a)).monospace().size(11.0).color(Color32::from_rgb(148, 163, 184)));
                                }
                            }
                        }
                    });
                ui.add_space(6.0);
            }
        });

        if let Some((step_id, qa)) = run_quick_action {
            let auto_complete = qa.auto_completes_step();
            let dry_run = self.state.dry_run_mode;
            if qa.runs_in_background() {
                if self.in_flight_id.is_none() {
                    self.in_flight_id = Some(step_id.clone());
                    let store = Arc::clone(&self.store);
                    let state_snapshot = self.state.clone();
                    let ctx_clone = ctx.clone();
                    let (tx, rx) = mpsc::channel();
                    self.worker_rx = Some(rx);
                    std::thread::spawn(move || {
                        let result = execute_quick_action(&qa, &store, &state_snapshot, dry_run);
                        let _ = tx.send(WorkerOutcome::QuickAction {
                            step_id,
                            auto_complete,
                            dry_run,
                            result,
                        });
                        ctx_clone.request_repaint();
                    });
                }
            } else {
                match execute_quick_action(&qa, &self.store, &self.state, dry_run) {
                    Ok(msg) => {
                        if auto_complete && !dry_run {
                            self.state.completed_guide_steps.insert(step_id);
                            state_dirty = true;
                        }
                        self.push_log(msg.clone());
                        self.banner_message = Some((msg, false));
                    }
                    Err(err) => {
                        self.push_log(format!("Guide action error: {err}"));
                        self.banner_message = Some((err, true));
                    }
                }
            }
        }

        if state_dirty {
            let _ = self.store.save_state(&self.state);
        }
        if let Some(opt) = toggle_opt {
            self.start_toggle(ctx, opt, false);
        } else if let Some(tweak) = toggle_ctt {
            self.start_ctt_toggle(ctx, tweak);
        }
    }
}

fn build_pending_modal(
    opt: &OptimizationDef,
    caps: &SystemCapabilities,
    state: &AppState,
) -> Option<PendingModal> {
    let needs_adv =
        matches!(opt.section, Section::Expert | Section::Advanced) && !state.advanced_warning_acknowledged;
    let needs_ack = opt.show_acknowledgement && !opt.acknowledgement_description.is_empty();
    let pre_driver_warning = should_warn_before_update_lock(&opt.id, caps, &state.completed_guide_steps);
    if needs_adv || needs_ack || pre_driver_warning.is_some() {
        Some(PendingModal {
            opt: opt.clone(),
            needs_advanced_warning: needs_adv,
            needs_acknowledgement: needs_ack,
            pre_driver_warning,
        })
    } else {
        None
    }
}

fn default_initial_tab(state: &AppState) -> NavTab {
    if state.applied_ids.is_empty() && state.completed_guide_steps.is_empty() {
        NavTab::Guide
    } else {
        NavTab::Optimizations
    }
}

fn phase_batch_tweak_ids(
    phase: &GuidePhaseDef,
    catalog: &[OptimizationDef],
    caps: &SystemCapabilities,
    applied_ids: &HashSet<String>,
) -> Vec<&'static str> {
    if !phase.allow_batch_apply {
        return Vec::new();
    }
    phase
        .tweak_entries
        .iter()
        .filter(|entry| !applied_ids.contains(entry.id))
        .filter(|entry| {
            catalog
                .iter()
                .find(|o| o.id == entry.id)
                .map(|o| caps.supports_optimization(o) && !o.has_no_revert)
                .unwrap_or(false)
        })
        .map(|entry| entry.id)
        .collect()
}

fn badge(ui: &mut egui::Ui, text: &str, bg: Color32, fg: Color32) {
    egui::Frame::NONE
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::symmetric(6, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.0).color(fg));
        });
}

fn describe_action(action: &OpAction) -> String {
    describe_dyn_action(&DynAction::from(action))
}

fn describe_dyn_action(action: &DynAction) -> String {
    match action {
        DynAction::RegDword { hive, path, name, value } => {
            format!("REG DWORD [{:?}] {path}\\{name} = {value} (0x{value:X})", hive)
        }
        DynAction::RegQword { hive, path, name, value } => {
            format!("REG QWORD [{:?}] {path}\\{name} = {value} (0x{value:X})", hive)
        }
        DynAction::RegString { hive, path, name, value } => {
            format!("REG SZ    [{:?}] {path}\\{name} = \"{value}\"", hive)
        }
        DynAction::RegExpandString { hive, path, name, value } => {
            format!("REG EXP   [{:?}] {path}\\{name} = \"{value}\"", hive)
        }
        DynAction::RegBinary { hive, path, name, value } => {
            format!("REG BIN   [{:?}] {path}\\{name} ({} bytes)", hive, value.len())
        }
        DynAction::RegDeleteVal { hive, path, name } => {
            format!("REG DEL   [{:?}] {path}\\{name}", hive)
        }
        DynAction::ServiceStart { name, start, stop_now } => {
            format!("SERVICE   {name} Start={start} stop_now={stop_now}")
        }
        DynAction::ScheduledTaskState { path, enabled } => {
            format!("TASK      {path} enabled={enabled}")
        }
        DynAction::Hibernation { enabled } => format!("POWERCFG  hibernate enabled={enabled}"),
        DynAction::PowerPlanMaxPerformance => "POWERCFG  Activate Ultimate/High Performance scheme".into(),
        DynAction::BcdEditSet { key, value } => format!("BCDEDIT   /set {{current}} {key} {value}"),
        DynAction::BcdEditDelete { key } => format!("BCDEDIT   /deletevalue {{current}} {key}"),
        DynAction::CommandPair { program, apply_args, .. } => {
            format!("CMD       {program} {}", apply_args.join(" "))
        }
        DynAction::PowerShellPair { note, .. } => format!("POWERSHELL {note}"),
        DynAction::HostsBlock { marker, domains } => {
            format!("HOSTS     [{marker}] block {} domain(s)", domains.len())
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn filter_catalog_items<'a>(
    catalog: &'a [OptimizationDef],
    section: Section,
    caps: &SystemCapabilities,
    applied_ids: &HashSet<String>,
    selected_categories: &HashSet<String>,
    state_filter: StateFilter,
    hide_unsupported: bool,
    search_query: &str,
) -> Vec<&'a OptimizationDef> {
    let q = search_query.trim().to_lowercase();
    let mut items: Vec<&OptimizationDef> = catalog
        .iter()
        .filter(|o| o.section == section)
        .filter(|o| !hide_unsupported || caps.supports_optimization(o))
        .filter(|o| {
            selected_categories.is_empty()
                || o.categories.iter().any(|c| selected_categories.contains(c))
        })
        .filter(|o| match state_filter {
            StateFilter::All => true,
            StateFilter::ActiveOnly => applied_ids.contains(&o.id),
            StateFilter::Experimental => o.tags.iter().any(|t| t == "Experimental"),
            StateFilter::FeatureBreaking => o.tags.iter().any(|t| t == "Feature Breaking"),
            StateFilter::Privacy => o.tags.iter().any(|t| t == "Privacy"),
        })
        .filter(|o| {
            q.is_empty()
                || o.name.to_lowercase().contains(&q)
                || o.description.to_lowercase().contains(&q)
        })
        .collect();
    items.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    items
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::actions_for_id;
    use crate::model::load_catalog;

    #[test]
    fn describe_action_formats_all_89_optimizations() {
        let cat = load_catalog();
        for item in &cat {
            let acts = actions_for_id(&item.id).unwrap();
            for a in acts {
                let text = describe_action(&a);
                assert!(!text.is_empty());
            }
        }
    }

    #[test]
    fn filter_catalog_items_handles_search_categories_tags_and_sorting() {
        let cat = load_catalog();
        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 22631,
            is_win11: true,
            is_win10_or_less: false,
            has_nvidia: true,
            has_amd: false,
            has_intel_gpu: false,
            has_hdd: false,
            gpu_names: vec![],
            os_display: "Windows 11".into(),
        };
        let empty = HashSet::new();

        // Unsupported AMD optimizations hidden when hide_unsupported=true
        let rec_all = filter_catalog_items(&cat, Section::Recommended, &caps, &empty, &empty, StateFilter::All, false, "");
        let rec_supported = filter_catalog_items(&cat, Section::Recommended, &caps, &empty, &empty, StateFilter::All, true, "");
        assert_eq!(rec_all.len(), 15);
        assert!(rec_supported.len() < rec_all.len());

        // Alphabetical sorting check
        for pair in rec_all.windows(2) {
            assert!(pair[0].name.to_lowercase() <= pair[1].name.to_lowercase());
        }

        // Category filter
        let mut net_cats = HashSet::new();
        net_cats.insert("Network & Ping".to_string());
        let net_items = filter_catalog_items(&cat, Section::Recommended, &caps, &empty, &net_cats, StateFilter::All, false, "");
        assert_eq!(net_items.len(), 1);
        assert_eq!(net_items[0].id, "XLSEdxVW");

        // ActiveOnly filter
        let mut active = HashSet::new();
        active.insert("5Q8oOtIH".to_string());
        let active_items = filter_catalog_items(&cat, Section::Recommended, &caps, &active, &empty, StateFilter::ActiveOnly, false, "");
        assert_eq!(active_items.len(), 1);
        assert_eq!(active_items[0].id, "5Q8oOtIH");

        // Search filter
        let searched = filter_catalog_items(&cat, Section::Free, &caps, &empty, &empty, StateFilter::All, false, "wallpaper");
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].id, "bAK0k9Cd");

        assert!(DEFAULT_HIDE_UNSUPPORTED, "Hide unsupported tweaks must be enabled by default");
    }

    #[test]
    fn guide_ui_helpers_pick_landing_tab_and_filter_batch_ids() {
        let fresh = AppState::default();
        assert_eq!(default_initial_tab(&fresh), NavTab::Guide);

        let mut returning = AppState::default();
        returning.applied_ids.insert("5Q8oOtIH".into());
        assert_eq!(default_initial_tab(&returning), NavTab::Optimizations);

        let mut checked = AppState::default();
        checked.completed_guide_steps.insert("safety_backup_json".into());
        assert_eq!(default_initial_tab(&checked), NavTab::Optimizations);

        let cat = load_catalog();
        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 26100,
            is_win11: true,
            has_nvidia: true,
            ..Default::default()
        };
        let mut applied = HashSet::new();
        applied.insert("pwr_throt01".to_string());

        let p3_ids = phase_batch_tweak_ids(&crate::guide::GUIDE_PHASES[2], &cat, &caps, &applied);
        assert!(!p3_ids.contains(&"pwr_throt01"));
        assert!(p3_ids.contains(&"5Q8oOtIH"));

        let p4_ids = phase_batch_tweak_ids(&crate::guide::GUIDE_PHASES[3], &cat, &caps, &applied);
        assert!(p4_ids.contains(&"NuWCOu4K"));
        assert!(!p4_ids.contains(&"ehOxENN4"));

        assert!(phase_batch_tweak_ids(&crate::guide::GUIDE_PHASES[5], &cat, &caps, &applied).is_empty());
    }

    #[test]
    fn modal_gate_triggers_on_pre_driver_warning_even_after_advanced_ack() {
        let cat = load_catalog();
        let opt = cat.iter().find(|o| o.id == "iMXahycT").unwrap();
        let caps = SystemCapabilities {
            has_nvidia: true,
            is_win11: true,
            ..Default::default()
        };
        let mut state = AppState {
            advanced_warning_acknowledged: true,
            ..Default::default()
        };

        let modal = build_pending_modal(opt, &caps, &state).unwrap();
        assert!(!modal.needs_advanced_warning);
        assert!(modal.pre_driver_warning.is_some());

        for item in crate::guide::checklist_for_phase(crate::guide::GuidePhaseKey::DriversSetup, &caps) {
            state.completed_guide_steps.insert(item.id);
        }
        assert!(build_pending_modal(opt, &caps, &state).is_none());
    }
}
