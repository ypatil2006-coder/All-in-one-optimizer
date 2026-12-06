mod catalog_view;
mod ctt_view;
mod home;
mod presets_view;
mod roadmap_view;
mod safety_view;
pub mod theme;

use crate::checks::relaunch_as_admin;
use crate::engine::ctt::{
    apply_ctt_tweak, ctt_tweak_actions, load_ctt_presets, load_ctt_tweaks, revert_ctt_tweak,
    snapshot_id_for_ctt, CttTweakDef,
};
use crate::engine::executor::{DynAction, OpAction, TweakResult};
use crate::engine::reset::{reset_windows_to_stock_defaults, WINDOWS_RESET_ID};
use crate::engine::{apply_optimization, check_apply_preconditions, revert_optimization};
use crate::guidance::classify_guidance;
use crate::model::{load_catalog, AppState, OptimizationDef, Section, SystemCapabilities};
use crate::presets::{apply_preset_batch, revert_preset_batch, BatchResult};
use crate::snapshot::{OptimizationSnapshot, SnapshotStore};
use chrono::Utc;
use eframe::egui::{self, Color32, CornerRadius, RichText, Vec2};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use theme::{
    apply_theme, pill_badge, ACCENT_BLUE, ACCENT_ORANGE, AMBER_WARN, BG_CANVAS, BG_CARD_ALT,
    BG_SIDEBAR, GREEN_OK, RED_DANGER, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
};

pub const DEFAULT_HIDE_UNSUPPORTED: bool = true;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavTab {
    Home,
    Roadmap,
    Presets,
    Optimizations,
    CttTools,
    Safety,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateFilter {
    All,
    SafeOnly,
    ActiveOnly,
    Experimental,
    FeatureBreaking,
    Privacy,
}

pub struct PendingModal {
    pub opt: OptimizationDef,
    pub needs_advanced_warning: bool,
    pub needs_acknowledgement: bool,
}

pub enum WorkerOutcome {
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
}

pub struct HoneApp {
    pub catalog: Arc<Vec<OptimizationDef>>,
    pub ctt_tweaks: Arc<Vec<CttTweakDef>>,
    pub ctt_presets: HashMap<String, Vec<String>>,
    pub caps: Arc<SystemCapabilities>,
    pub store: Arc<SnapshotStore>,
    pub state: AppState,
    pub snapshots: Vec<OptimizationSnapshot>,

    pub active_tab: NavTab,
    pub guided_profile: String,
    pub selected_section: Option<Section>,
    pub selected_categories: HashSet<String>,
    pub state_filter: StateFilter,
    pub hide_unsupported: bool,
    pub search_query: String,
    pub expanded_details: HashSet<String>,
    pub expanded_presets: HashSet<String>,

    pub ctt_search: String,
    pub ctt_category: Option<String>,

    pub pending_modal: Option<PendingModal>,
    pub new_preset_name: String,
    pub logs: Vec<String>,
    pub banner_message: Option<(String, bool)>,

    pub in_flight_id: Option<String>,
    pub worker_rx: Option<Receiver<WorkerOutcome>>,
}

impl HoneApp {
    pub fn new(cc: &eframe::CreationContext<'_>, caps: SystemCapabilities) -> Self {
        apply_theme(&cc.egui_ctx);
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

        Self {
            catalog,
            ctt_tweaks,
            ctt_presets,
            caps: Arc::new(caps),
            store,
            state,
            snapshots,
            active_tab: NavTab::Home,
            guided_profile: "basic".into(),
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

    pub fn push_log(&mut self, msg: String) {
        let ts = Utc::now().format("%H:%M:%S");
        self.logs.insert(0, format!("[{ts}] {msg}"));
        if self.logs.len() > 300 {
            self.logs.truncate(300);
        }
    }

    pub fn start_toggle(&mut self, ctx: &egui::Context, opt: OptimizationDef, bypass_modals: bool) {
        if self.in_flight_id.is_some() {
            return;
        }
        let is_applied = self.state.applied_ids.contains(&opt.id);
        if !is_applied {
            if opt.id != WINDOWS_RESET_ID {
                if let Err(err) = check_apply_preconditions(&opt, &self.catalog, &self.state.applied_ids, &self.caps) {
                    self.banner_message = Some((err.clone(), true));
                    self.push_log(format!("Blocked '{}': {}", opt.name, err));
                    return;
                }
            }
            if !bypass_modals {
                let needs_adv = matches!(opt.section, Section::Expert | Section::Advanced)
                    && !self.state.advanced_warning_acknowledged;
                let update_lock_warn = crate::guide::should_warn_before_update_lock(
                    &opt.id,
                    &self.caps,
                    &self.state.completed_guide_steps,
                );
                let needs_ack = (opt.show_acknowledgement && !opt.acknowledgement_description.is_empty())
                    || update_lock_warn.is_some();
                if needs_adv || needs_ack {
                    let mut modal_opt = opt.clone();
                    if let Some(w) = update_lock_warn {
                        if modal_opt.acknowledgement_description.is_empty() {
                            modal_opt.acknowledgement_description = w.to_string();
                        } else {
                            modal_opt.acknowledgement_description = format!("{w}\n\n{}", modal_opt.acknowledgement_description);
                        }
                    }
                    self.pending_modal = Some(PendingModal {
                        opt: modal_opt,
                        needs_advanced_warning: needs_adv,
                        needs_acknowledgement: needs_ack,
                    });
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

    pub fn start_ctt_toggle(&mut self, ctx: &egui::Context, tweak: CttTweakDef) {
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

    pub fn start_custom_batch(&mut self, ctx: &egui::Context, label: String, ids: Vec<String>, is_apply: bool) {
        if self.in_flight_id.is_some() {
            return;
        }
        self.in_flight_id = Some(format!("batch_{label}"));
        let catalog = Arc::clone(&self.catalog);
        let caps = Arc::clone(&self.caps);
        let store = Arc::clone(&self.store);
        let mut applied = self.state.applied_ids.clone();
        let dry_run = self.state.dry_run_mode;
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let id_refs: Vec<&str> = ids.iter().map(|s| s.as_str()).collect();
            let batch = if is_apply {
                apply_preset_batch(&id_refs, &catalog, &mut applied, &caps, &store, dry_run)
            } else {
                revert_preset_batch(&id_refs, &catalog, &mut applied, &caps, &store, dry_run)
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

    pub fn start_ctt_preset(&mut self, ctx: &egui::Context, label: String, ctt_ids: Vec<String>) {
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
                            if let Some(step_id) = opt_id.strip_prefix("qa_") {
                                if !res.dry_run {
                                    self.state.completed_guide_steps.insert(step_id.to_string());
                                }
                            } else if opt_id == WINDOWS_RESET_ID && is_apply {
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
                            "'{}' {}: {} {}, {} skipped, {} errors",
                            label,
                            verb,
                            batch.applied_count,
                            verb,
                            batch.skipped_count,
                            batch.errors.len()
                        );
                        for e in &batch.errors {
                            self.push_log(format!("Batch error ({label}): {e}"));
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
                }
            }
        }
    }

    pub fn filtered_items(&self, section: Section) -> Vec<&OptimizationDef> {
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
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(18, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("HONE-RS")
                            .size(20.0)
                            .strong()
                            .color(ACCENT_ORANGE),
                    );
                    ui.label(
                        RichText::new("Guided All-in-One Windows Optimizer")
                            .size(12.5)
                            .color(TEXT_MUTED),
                    );

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.caps.is_admin {
                            pill_badge(ui, "Administrator", Color32::from_rgb(20, 83, 45), Color32::from_rgb(134, 239, 172));
                        } else {
                            if ui.button("Restart as Admin").clicked() {
                                if let Err(e) = relaunch_as_admin() {
                                    self.banner_message = Some((e, true));
                                }
                            }
                            pill_badge(ui, "Standard User", Color32::from_rgb(120, 53, 15), Color32::from_rgb(253, 186, 116));
                        }

                        let mut dry = self.state.dry_run_mode;
                        if ui
                            .checkbox(&mut dry, "Dry-Run (Simulate)")
                            .changed()
                        {
                            self.state.dry_run_mode = dry;
                            let _ = self.store.save_state(&self.state);
                        }

                        pill_badge(
                            ui,
                            &format!("{} Active", self.state.applied_ids.len()),
                            BG_CARD_ALT,
                            ACCENT_BLUE,
                        );
                    });
                });
            });

        // Left Navigation Rail
        egui::SidePanel::left("sidebar")
            .exact_width(210.0)
            .frame(
                egui::Frame::NONE
                    .fill(BG_SIDEBAR)
                    .inner_margin(egui::Margin::symmetric(12, 16)),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 8.0);
                for (tab, label) in [
                    (NavTab::Home, "Home & Guided Setup"),
                    (NavTab::Roadmap, "Setup Roadmap (6)"),
                    (NavTab::Presets, "Presets (Basic / Max)"),
                    (NavTab::Optimizations, "All Optimizations"),
                    (NavTab::CttTools, "CTT WinUtil (69)"),
                    (NavTab::Safety, "Safety & Snapshots"),
                ] {
                    let selected = self.active_tab == tab;
                    let fill = if selected {
                        ACCENT_ORANGE
                    } else {
                        Color32::from_rgb(22, 28, 41)
                    };
                    let txt_color = if selected {
                        Color32::from_rgb(12, 15, 22)
                    } else {
                        TEXT_PRIMARY
                    };
                    let btn = egui::Button::new(RichText::new(label).strong().size(13.0).color(txt_color))
                        .fill(fill)
                        .min_size(Vec2::new(186.0, 36.0))
                        .corner_radius(CornerRadius::same(7));
                    if ui.add(btn).clicked() {
                        self.active_tab = tab;
                    }
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(8.0);
                ui.label(RichText::new("PC Overview").strong().size(11.5).color(TEXT_MUTED));
                ui.label(RichText::new(&self.caps.os_display).size(11.0).color(TEXT_SECONDARY));
                ui.label(RichText::new(format!("RAM: {:.1} GB", self.caps.ram_total_gb)).size(11.0).color(TEXT_SECONDARY));
                for g in &self.caps.gpu_names {
                    ui.label(RichText::new(format!("GPU: {g}")).size(11.0).color(TEXT_SECONDARY));
                }
                ui.label(
                    RichText::new(if self.state.dry_run_mode {
                        "Mode: Dry-Run Simulation"
                    } else {
                        "Mode: Live System"
                    })
                    .size(11.0)
                    .color(if self.state.dry_run_mode { AMBER_WARN } else { GREEN_OK }),
                );
            });

        // Bottom Restart / Status Banner
        if !self.state.pending_restart_ids.is_empty() || self.banner_message.is_some() {
            egui::TopBottomPanel::bottom("bottom_banner")
                .frame(
                    egui::Frame::NONE
                        .fill(Color32::from_rgb(18, 23, 34))
                        .inner_margin(egui::Margin::symmetric(16, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if !self.state.pending_restart_ids.is_empty() {
                            pill_badge(
                                ui,
                                &format!("Restart recommended ({} change(s) pending reboot)", self.state.pending_restart_ids.len()),
                                Color32::from_rgb(120, 53, 15),
                                Color32::from_rgb(254, 243, 199),
                            );
                        }
                        if let Some((msg, is_err)) = &self.banner_message {
                            let color = if *is_err { RED_DANGER } else { GREEN_OK };
                            ui.label(RichText::new(msg).color(color));
                        }
                    });
                });
        }

        // Main Content Area
        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(egui::Margin::symmetric(20, 16)),
            )
            .show(ctx, |ui| match self.active_tab {
                NavTab::Home => self.render_home(ctx, ui),
                NavTab::Roadmap => self.render_roadmap(ctx, ui),
                NavTab::Presets => self.render_presets(ctx, ui),
                NavTab::Optimizations => self.render_optimizations(ctx, ui),
                NavTab::CttTools => self.render_ctt_tools(ctx, ui),
                NavTab::Safety => self.render_safety(ctx, ui),
            });

        // Confirmation / Warning Modal
        if let Some(modal) = self.pending_modal.take() {
            let mut keep_open = true;
            let mut confirmed = false;
            egui::Window::new("Review Before Applying")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.set_max_width(480.0);
                    ui.label(RichText::new(&modal.opt.name).size(17.0).strong().color(TEXT_PRIMARY));
                    ui.add_space(6.0);
                    if modal.needs_advanced_warning {
                        ui.label(
                            RichText::new("Expert / Advanced Notice: This setting modifies core Windows services, power/cooling behavior, or security policies. A rollback snapshot will be saved automatically.")
                                .color(AMBER_WARN),
                        );
                        ui.add_space(6.0);
                    }
                    if modal.needs_acknowledgement {
                        ui.label(RichText::new(&modal.opt.acknowledgement_description).color(TEXT_SECONDARY));
                        ui.add_space(8.0);
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(RichText::new("Confirm & Apply").color(Color32::BLACK).strong())
                                    .fill(ACCENT_ORANGE),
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

pub fn describe_action(action: &OpAction) -> String {
    describe_dyn_action(&DynAction::from(action))
}

pub fn describe_dyn_action(action: &DynAction) -> String {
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
pub fn filter_catalog_items<'a>(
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
            StateFilter::SafeOnly => classify_guidance(o).risk == crate::guidance::RiskLevel::Safe,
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
    fn describe_action_formats_all_98_optimizations() {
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
            ..Default::default()
        };
        let empty = HashSet::new();

        let rec_all = filter_catalog_items(&cat, Section::Recommended, &caps, &empty, &empty, StateFilter::All, false, "");
        let rec_supported = filter_catalog_items(&cat, Section::Recommended, &caps, &empty, &empty, StateFilter::All, true, "");
        assert_eq!(rec_all.len(), 15);
        assert!(rec_supported.len() < rec_all.len());

        for pair in rec_all.windows(2) {
            assert!(pair[0].name.to_lowercase() <= pair[1].name.to_lowercase());
        }

        let mut net_cats = HashSet::new();
        net_cats.insert("Network & Ping".to_string());
        let net_items = filter_catalog_items(&cat, Section::Recommended, &caps, &empty, &net_cats, StateFilter::All, false, "");
        assert_eq!(net_items.len(), 1);
        assert_eq!(net_items[0].id, "XLSEdxVW");

        let mut active = HashSet::new();
        active.insert("5Q8oOtIH".to_string());
        let active_items = filter_catalog_items(&cat, Section::Recommended, &caps, &active, &empty, StateFilter::ActiveOnly, false, "");
        assert_eq!(active_items.len(), 1);
        assert_eq!(active_items[0].id, "5Q8oOtIH");

        let searched = filter_catalog_items(&cat, Section::Free, &caps, &empty, &empty, StateFilter::All, false, "wallpaper");
        assert_eq!(searched.len(), 1);
        assert_eq!(searched[0].id, "bAK0k9Cd");

        let safe_only = filter_catalog_items(&cat, Section::Advanced, &caps, &empty, &empty, StateFilter::SafeOnly, false, "");
        assert!(safe_only.is_empty());

        assert!(DEFAULT_HIDE_UNSUPPORTED, "Hide unsupported tweaks must be enabled by default");
    }
}
