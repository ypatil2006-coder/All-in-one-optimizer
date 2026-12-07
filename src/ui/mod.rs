mod catalog_view;
mod ctt_view;
mod home;
mod presets_view;
mod roadmap_view;
mod safety_view;
pub mod theme;

use crate::checks::{live_memory_usage, relaunch_as_admin};
use crate::engine::ctt::{
    apply_ctt_tweak, ctt_tweak_actions, load_ctt_presets, load_ctt_tweaks, revert_ctt_tweak,
    snapshot_id_for_ctt, CttTweakDef,
};
use crate::engine::executor::{DynAction, OpAction, TweakResult};
use crate::engine::reset::{reset_windows_to_stock_defaults, WINDOWS_RESET_ID};
use crate::engine::{
    apply_optimization, check_apply_preconditions, reapply_applied_tweaks, revert_optimization,
    ReapplyResult,
};
use crate::guidance::classify_guidance;
use crate::model::{load_catalog, AppState, OptimizationDef, Section, SystemCapabilities};
use crate::presets::{apply_preset_batch, revert_preset_batch, BatchResult};
use crate::snapshot::{OptimizationSnapshot, SnapshotStore};
use chrono::Utc;
use eframe::egui::{self, Align, Color32, CornerRadius, Margin, Pos2, RichText, Sense, Stroke, Vec2};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::mpsc::{self, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};
use theme::{
    action_button, apply_theme, display_family, draw_icon, draw_pulse_dot, draw_spinner,
    ease_out_expo, inset_frame, lerp_color, pill_badge_outlined, progress_bar, section_overline,
    toggle_switch, ButtonVariant, IconKind, ACCENT_CYAN, ACCENT_CYAN_BG, ACCENT_GOLD,
    ACCENT_GOLD_BG, ACCENT_GOLD_BORDER, ACCENT_GOLD_BRIGHT, AMBER_BG, AMBER_BORDER, AMBER_WARN,
    BG_CANVAS, BG_CARD, BG_HOVER, BG_RAIL, BORDER_HAIRLINE, BORDER_STRONG, GREEN_BG, GREEN_BORDER,
    GREEN_OK, TEXT_MUTED, TEXT_PRIMARY, TEXT_SECONDARY,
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
    Reapply(ReapplyResult),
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

    pub mem_history: VecDeque<f32>,
    pub last_sample_at: Instant,
    pub last_tab_switch: f64,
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

        let (init_mem_pct, _, _) = live_memory_usage();
        let mut mem_history = VecDeque::with_capacity(48);
        for _ in 0..32 {
            mem_history.push_back(init_mem_pct as f32);
        }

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
            mem_history,
            last_sample_at: Instant::now(),
            last_tab_switch: -10.0,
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

    pub fn start_reapply(&mut self, ctx: &egui::Context) {
        if self.in_flight_id.is_some() || self.state.applied_ids.is_empty() {
            return;
        }
        self.in_flight_id = Some("reapply_all".into());
        let catalog = Arc::clone(&self.catalog);
        let ctt = Arc::clone(&self.ctt_tweaks);
        let caps = Arc::clone(&self.caps);
        let store = Arc::clone(&self.store);
        let applied = self.state.applied_ids.clone();
        let dry_run = self.state.dry_run_mode;
        let ctx_clone = ctx.clone();
        let (tx, rx) = mpsc::channel();
        self.worker_rx = Some(rx);

        std::thread::spawn(move || {
            let res = reapply_applied_tweaks(&applied, &catalog, &ctt, &caps, &store, dry_run);
            let _ = tx.send(WorkerOutcome::Reapply(res));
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
                    WorkerOutcome::Reapply(res) => {
                        if res.needs_restart && !self.state.dry_run_mode {
                            self.state.pending_restart_ids.insert("reapply_all".into());
                            let _ = self.store.save_state(&self.state);
                        }
                        self.snapshots = self.store.list_snapshots();
                        let prefix = if self.state.dry_run_mode {
                            "[DRY RUN] "
                        } else {
                            ""
                        };
                        let msg = format!(
                            "{}Reapplied {} active tweak(s) ({} rollback snapshots preserved, {} skipped, {} error(s))",
                            prefix,
                            res.reapplied_count,
                            res.preserved_snapshots,
                            res.skipped_count,
                            res.errors.len()
                        );
                        for e in &res.errors {
                            self.push_log(format!("Reapply error: {e}"));
                        }
                        self.push_log(msg.clone());
                        self.banner_message = Some((msg, !res.errors.is_empty()));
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

        let now_sec = ctx.input(|i| i.time);
        let pulse = (0.5 + 0.5 * (now_sec * 2.4).sin()) as f32;

        // Sample live RAM every 1s for the telemetry sparkline
        if self.last_sample_at.elapsed() >= Duration::from_millis(950) {
            let (mem_pct, _, _) = live_memory_usage();
            if self.mem_history.len() >= 48 {
                self.mem_history.pop_front();
            }
            self.mem_history.push_back(mem_pct as f32);
            self.last_sample_at = Instant::now();
        }

        let in_tab_transition = (now_sec - self.last_tab_switch) < 0.24;
        if self.in_flight_id.is_some() || in_tab_transition {
            ctx.request_repaint_after(Duration::from_millis(16));
        } else {
            ctx.request_repaint_after(Duration::from_millis(120));
        }

        let active_reapply_count = self
            .state
            .applied_ids
            .iter()
            .filter(|id| id.as_str() != WINDOWS_RESET_ID)
            .count();
        let busy = self.in_flight_id.is_some();
        let mut trigger_reapply = false;

        // Top Command Bar (48px SaaS + Gaming Obsidian Strip)
        let top_bar_resp = egui::TopBottomPanel::top("top_bar")
            .frame(
                egui::Frame::NONE
                    .fill(BG_RAIL)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .inner_margin(Margin::symmetric(18, 9)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Brand Emblem + Title
                    let (emblem_rect, _) = ui.allocate_exact_size(Vec2::splat(26.0), Sense::hover());
                    ui.painter().rect_filled(emblem_rect, CornerRadius::same(7), ACCENT_GOLD_BG);
                    ui.painter().rect_stroke(
                        emblem_rect,
                        CornerRadius::same(7),
                        Stroke::new(1.0_f32, ACCENT_GOLD_BORDER),
                        egui::StrokeKind::Inside,
                    );
                    draw_icon(
                        ui.painter(),
                        emblem_rect.center(),
                        14.0,
                        IconKind::Zap,
                        ACCENT_GOLD_BRIGHT,
                    );
                    ui.add_space(4.0);
                    ui.label(
                        RichText::new("HONE-RS")
                            .font(egui::FontId::new(18.0, display_family()))
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    if ctx.screen_rect().width() >= 960.0 {
                        ui.label(RichText::new("/").size(14.0).color(BORDER_STRONG));
                        ui.label(
                            RichText::new("Windows Gaming & Latency Engine")
                                .size(12.5)
                                .color(TEXT_MUTED),
                        );
                    }

                    ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                        if self.caps.is_admin {
                            pill_badge_outlined(
                                ui,
                                "Administrator",
                                GREEN_BG,
                                GREEN_BORDER,
                                Color32::from_rgb(134, 239, 172),
                            );
                        } else {
                            if action_button(
                                ui,
                                Some(IconKind::Lock),
                                "Restart as Admin",
                                ButtonVariant::Primary,
                                true,
                            )
                            .clicked()
                            {
                                if let Err(e) = relaunch_as_admin() {
                                    self.banner_message = Some((e, true));
                                }
                            }
                            pill_badge_outlined(
                                ui,
                                "Standard User",
                                AMBER_BG,
                                AMBER_BORDER,
                                Color32::from_rgb(252, 211, 77),
                            );
                        }

                        let mut dry = self.state.dry_run_mode;
                        let sw = toggle_switch(ui, dry, true, AMBER_WARN);
                        if sw.clicked() {
                            dry = !dry;
                            self.state.dry_run_mode = dry;
                            let _ = self.store.save_state(&self.state);
                        }
                        ui.label(
                            RichText::new("Dry-Run")
                                .size(12.0)
                                .color(if dry { AMBER_WARN } else { TEXT_SECONDARY }),
                        );
                        draw_pulse_dot(
                            ui,
                            if dry { AMBER_WARN } else { GREEN_OK },
                            pulse,
                        );

                        ui.add_space(4.0);

                        if busy {
                            draw_spinner(ui, now_sec, ACCENT_GOLD_BRIGHT, 18.0);
                            ui.label(
                                RichText::new("Executing...")
                                    .size(12.0)
                                    .strong()
                                    .color(ACCENT_GOLD_BRIGHT),
                            );
                        } else {
                            let reapply_resp = action_button(
                                ui,
                                Some(IconKind::Refresh),
                                &format!("Reapply ({active_reapply_count})"),
                                ButtonVariant::Secondary,
                                active_reapply_count > 0,
                            );
                            if reapply_resp
                                .on_hover_text(
                                    "Reapply all active optimizations & CTT tweaks after a Windows Update (preserves original rollback snapshots).",
                                )
                                .clicked()
                            {
                                trigger_reapply = true;
                            }
                        }
                    });
                });
            });

        // Subtle sweeping gold progress beam on top bar while worker runs
        if busy {
            let r = top_bar_resp.response.rect;
            let bar_w = (r.width() * 0.24).max(120.0);
            let frac = ((now_sec * 0.85) % 1.0) as f32;
            let x = r.left() - bar_w + (r.width() + bar_w) * frac;
            let seg = egui::Rect::from_min_max(
                Pos2::new(x.max(r.left()), r.bottom() - 2.0),
                Pos2::new((x + bar_w).min(r.right()), r.bottom()),
            );
            ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("top_worker_beam"),
            ))
            .rect_filled(seg, CornerRadius::ZERO, ACCENT_GOLD_BRIGHT);
        }

        // Left Navigation Rail (compact cleanly on narrower windows)
        let rail_width = if ctx.screen_rect().width() < 920.0 {
            196.0
        } else {
            224.0
        };
        egui::SidePanel::left("sidebar")
            .exact_width(rail_width)
            .frame(
                egui::Frame::NONE
                    .fill(BG_RAIL)
                    .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                    .inner_margin(Margin::symmetric(12, 14)),
            )
            .show(ctx, |ui| {
                section_overline(ui, "Workspace");
                ui.add_space(8.0);

                let nav_items: [(NavTab, IconKind, &str, Option<String>); 6] = [
                    (NavTab::Home, IconKind::Home, "Overview", None),
                    (NavTab::Roadmap, IconKind::Roadmap, "Setup Roadmap", Some("6".into())),
                    (NavTab::Presets, IconKind::Presets, "Presets", Some("3".into())),
                    (
                        NavTab::Optimizations,
                        IconKind::Sliders,
                        "All Optimizations",
                        Some(format!("{}", self.catalog.len())),
                    ),
                    (
                        NavTab::CttTools,
                        IconKind::Terminal,
                        "CTT WinUtil",
                        Some(format!("{}", self.ctt_tweaks.len())),
                    ),
                    (
                        NavTab::Safety,
                        IconKind::Shield,
                        "Safety & Logs",
                        Some(format!("{}", self.snapshots.len())),
                    ),
                ];

                for (tab, icon, label, badge) in nav_items {
                    let selected = self.active_tab == tab;
                    if sidebar_nav_item(ui, icon, label, badge.as_deref(), selected).clicked()
                        && self.active_tab != tab
                    {
                        self.active_tab = tab;
                        self.last_tab_switch = now_sec;
                    }
                    ui.add_space(4.0);
                }

                // Bottom Telemetry Anchored Panel (vertical() resets bottom_up layout to top_down)
                ui.with_layout(egui::Layout::bottom_up(Align::LEFT), |ui| {
                    let (mem_pct, mem_used, mem_total) = live_memory_usage();
                    inset_frame().show(ui, |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(ui.available_width());
                            section_overline(ui, "System Status");
                            ui.add_space(5.0);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&self.caps.os_display)
                                        .size(11.5)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                )
                                .wrap(),
                            );
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new(format!(
                                    "RAM {mem_used:.1}/{mem_total:.1} GB ({mem_pct}%)"
                                ))
                                .size(11.0)
                                .monospace()
                                .color(ACCENT_CYAN),
                            );
                            ui.add_space(4.0);
                            progress_bar(ui, mem_pct as f32 / 100.0, ACCENT_CYAN, 4.0);
                            ui.add_space(7.0);
                            if self.state.dry_run_mode {
                                pill_badge_outlined(
                                    ui,
                                    "Simulation Only",
                                    AMBER_BG,
                                    AMBER_BORDER,
                                    AMBER_WARN,
                                );
                            } else {
                                pill_badge_outlined(
                                    ui,
                                    &format!("{active_reapply_count} Active Tweaks"),
                                    ACCENT_CYAN_BG,
                                    BORDER_STRONG,
                                    ACCENT_CYAN,
                                );
                            }
                        });
                    });
                });
            });

        // Bottom Status / Reboot Strip
        if !self.state.pending_restart_ids.is_empty() || self.banner_message.is_some() {
            egui::TopBottomPanel::bottom("bottom_banner")
                .frame(
                    egui::Frame::NONE
                        .fill(BG_RAIL)
                        .stroke(Stroke::new(1.0_f32, BORDER_HAIRLINE))
                        .inner_margin(Margin::symmetric(18, 8)),
                )
                .show(ctx, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if !self.state.pending_restart_ids.is_empty() {
                            pill_badge_outlined(
                                ui,
                                &format!(
                                    "Restart Recommended ({} pending)",
                                    self.state.pending_restart_ids.len()
                                ),
                                AMBER_BG,
                                AMBER_BORDER,
                                Color32::from_rgb(252, 211, 77),
                            );
                        }
                        if let Some((msg, is_err)) = &self.banner_message {
                            let fg = if *is_err {
                                Color32::from_rgb(252, 165, 165)
                            } else {
                                Color32::from_rgb(134, 239, 172)
                            };
                            ui.add(egui::Label::new(RichText::new(msg).size(12.0).color(fg)).wrap());
                        }
                    });
                });
        }

        // Main Workspace Area with Smooth Tab Entrance Glide
        let transition_t = ((now_sec - self.last_tab_switch) as f32 / 0.18).clamp(0.0, 1.0);
        let ease = ease_out_expo(transition_t);
        let top_glide = (1.0 - ease) * 10.0;

        egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(BG_CANVAS)
                    .inner_margin(Margin::symmetric(22, 18)),
            )
            .show(ctx, |ui| {
                let bound_w = ui.available_width().max(260.0);
                ui.set_max_width(bound_w);
                if top_glide > 0.25 {
                    ui.add_space(top_glide);
                }
                match self.active_tab {
                    NavTab::Home => self.render_home(ctx, ui),
                    NavTab::Roadmap => self.render_roadmap(ctx, ui),
                    NavTab::Presets => self.render_presets(ctx, ui),
                    NavTab::Optimizations => self.render_optimizations(ctx, ui),
                    NavTab::CttTools => self.render_ctt_tools(ctx, ui),
                    NavTab::Safety => self.render_safety(ctx, ui),
                }
            });

        if trigger_reapply {
            self.start_reapply(ctx);
        }

        // Confirmation / Warning Modal
        if let Some(modal) = self.pending_modal.take() {
            let mut keep_open = true;
            let mut confirmed = false;
            egui::Window::new("Review Before Applying")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .frame(
                    egui::Frame::window(&ctx.style())
                        .fill(BG_CARD)
                        .stroke(Stroke::new(1.0_f32, BORDER_STRONG))
                        .corner_radius(CornerRadius::same(12))
                        .inner_margin(Margin::same(20)),
                )
                .show(ctx, |ui| {
                    ui.set_max_width(420.0);
                    ui.label(
                        RichText::new(&modal.opt.name)
                            .size(17.0)
                            .strong()
                            .color(TEXT_PRIMARY),
                    );
                    ui.add_space(8.0);
                    if modal.needs_advanced_warning {
                        egui::Frame::NONE
                            .fill(AMBER_BG)
                            .stroke(Stroke::new(1.0_f32, AMBER_BORDER))
                            .corner_radius(CornerRadius::same(8))
                            .inner_margin(Margin::same(10))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new("Advanced System Notice: This modifies core Windows services, cooling/power limits, or security policies. A rollback snapshot is saved automatically.")
                                        .size(12.5)
                                        .color(Color32::from_rgb(252, 211, 77)),
                                );
                            });
                        ui.add_space(8.0);
                    }
                    if modal.needs_acknowledgement {
                        ui.label(
                            RichText::new(&modal.opt.acknowledgement_description)
                                .size(12.5)
                                .color(TEXT_SECONDARY),
                        );
                        ui.add_space(10.0);
                    }
                    ui.horizontal(|ui| {
                        if action_button(
                            ui,
                            Some(IconKind::Check),
                            "Confirm & Apply",
                            ButtonVariant::Primary,
                            true,
                        )
                        .clicked()
                        {
                            confirmed = true;
                            keep_open = false;
                        }
                        if action_button(ui, None, "Cancel", ButtonVariant::Secondary, true).clicked()
                        {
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

fn sidebar_nav_item(
    ui: &mut egui::Ui,
    icon: IconKind,
    label: &str,
    badge: Option<&str>,
    selected: bool,
) -> egui::Response {
    let desired = Vec2::new(ui.available_width(), 38.0);
    let (rect, response) = ui.allocate_exact_size(desired, Sense::click());

    if ui.is_rect_visible(rect) {
        let sel_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("sel"), selected, 0.16);
        let hov_t = ui
            .ctx()
            .animate_bool_with_time(response.id.with("hov"), response.hovered(), 0.13);

        let rest_bg = lerp_color(Color32::TRANSPARENT, BG_HOVER, hov_t);
        let bg = lerp_color(rest_bg, ACCENT_GOLD_BG, sel_t);
        let border_a = (sel_t * 255.0).round() as u8;
        let border = Color32::from_rgba_unmultiplied(
            ACCENT_GOLD_BORDER.r(),
            ACCENT_GOLD_BORDER.g(),
            ACCENT_GOLD_BORDER.b(),
            border_a,
        );

        ui.painter().rect_filled(rect, CornerRadius::same(8), bg);
        if border_a > 4 {
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(8),
                Stroke::new(1.0_f32, border),
                egui::StrokeKind::Inside,
            );
        }

        // Animated left accent indicator bar
        if sel_t > 0.05 {
            let bar_h = (rect.height() - 16.0) * sel_t;
            let bar = egui::Rect::from_center_size(
                Pos2::new(rect.left() + 3.5, rect.center().y),
                Vec2::new(3.0, bar_h.max(4.0)),
            );
            ui.painter().rect_filled(bar, CornerRadius::same(2), ACCENT_GOLD);
        }

        let fg = lerp_color(
            lerp_color(TEXT_SECONDARY, TEXT_PRIMARY, hov_t),
            TEXT_PRIMARY,
            sel_t,
        );
        let icon_color = lerp_color(
            lerp_color(TEXT_MUTED, TEXT_PRIMARY, hov_t),
            ACCENT_GOLD_BRIGHT,
            sel_t,
        );

        draw_icon(
            ui.painter(),
            Pos2::new(rect.left() + 18.0 + 1.5 * hov_t, rect.center().y),
            14.5,
            icon,
            icon_color,
        );

        ui.painter().text(
            Pos2::new(rect.left() + 34.0 + 1.5 * hov_t, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::new(13.0, egui::FontFamily::Proportional),
            fg,
        );

        if let Some(b) = badge {
            ui.painter().text(
                Pos2::new(rect.right() - 10.0, rect.center().y),
                egui::Align2::RIGHT_CENTER,
                b,
                egui::FontId::new(11.0, egui::FontFamily::Monospace),
                lerp_color(TEXT_MUTED, ACCENT_GOLD_BRIGHT, sel_t),
            );
        }
    }

    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    response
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
