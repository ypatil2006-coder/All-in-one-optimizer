use crate::checks::CREATE_NO_WINDOW;
use crate::engine::ctt::snapshot_id_for_ctt;
use crate::model::{AppState, OptimizationDef, SystemCapabilities};
use crate::snapshot::SnapshotStore;
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuidePhaseKey {
    SafetyBackup,
    DriversSetup,
    EssentialTweaks,
    GoodToHave,
    PowerUser,
    NicheExtreme,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuideRiskLevel {
    Safe,
    Low,
    Moderate,
    High,
}

impl GuideRiskLevel {
    pub fn label(self) -> &'static str {
        match self {
            GuideRiskLevel::Safe => "Safe Baseline",
            GuideRiskLevel::Low => "Low Risk",
            GuideRiskLevel::Moderate => "Moderate Tradeoff",
            GuideRiskLevel::High => "Niche / High Risk",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GuideQuickAction {
    ExportBaselineBackup,
    CreateRestorePoint,
    OpenWindowsUpdate,
    OpenDeviceManager,
    OpenSystemProtection,
    OpenUrl(&'static str),
}

impl GuideQuickAction {
    pub fn auto_completes_step(&self) -> bool {
        matches!(
            self,
            GuideQuickAction::ExportBaselineBackup | GuideQuickAction::CreateRestorePoint
        )
    }

    pub fn runs_in_background(&self) -> bool {
        matches!(self, GuideQuickAction::CreateRestorePoint)
    }
}

#[derive(Debug, Clone)]
pub struct GuideChecklistItem {
    pub id: String,
    pub title: String,
    pub detail: String,
    pub quick_action: Option<GuideQuickAction>,
    pub ctt_tweak_id: Option<&'static str>,
}

#[derive(Debug, Clone, Copy)]
pub struct GuideTweakEntry {
    pub id: &'static str,
    pub tier_label: &'static str,
    pub note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct GuidePhaseDef {
    pub step_number: usize,
    pub key: GuidePhaseKey,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub why_this_order: &'static str,
    pub risk: GuideRiskLevel,
    pub allow_batch_apply: bool,
    pub tweak_entries: &'static [GuideTweakEntry],
}

const PHASE3_ESSENTIAL: &[GuideTweakEntry] = &[
    GuideTweakEntry { id: "pwr_throt01", tier_label: "Core Power & CPU", note: "Prevents Windows from throttling foreground game threads." },
    GuideTweakEntry { id: "k6ad89bg", tier_label: "Core Power & CPU", note: "Switches Windows to High/Ultimate Performance power plan." },
    GuideTweakEntry { id: "5Q8oOtIH", tier_label: "Core Gaming Latency", note: "Applies proven MMCSS, GPU priority, and input latency defaults." },
    GuideTweakEntry { id: "3WwEZo0M", tier_label: "Core Gaming Latency", note: "Tunes NTFS/storage and memory paging defaults safely." },
    GuideTweakEntry { id: "wjk2yias", tier_label: "Clean Desktop & Input", note: "Reduces unnecessary Windows animations without breaking UI." },
    GuideTweakEntry { id: "4CK4ySOv", tier_label: "Clean Desktop & Input", note: "Stops accidental Shift-spam Sticky Keys popups mid-game." },
    GuideTweakEntry { id: "fst_strt01", tier_label: "Clean Desktop & Input", note: "Ensures clean kernel/driver reloads on shutdown instead of stale hibernate state." },
    GuideTweakEntry { id: "tKM21cdI", tier_label: "Background Bloat & Network", note: "Removes Game Bar overlay overhead unless you rely on Xbox invites." },
    GuideTweakEntry { id: "vuhb28o8", tier_label: "Background Bloat & Network", note: "Stops Chrome/Edge/Brave from keeping background processes alive while gaming." },
    GuideTweakEntry { id: "7cOugH6F", tier_label: "Background Bloat & Network", note: "Reduces Explorer background clutter and indexing overhead." },
    GuideTweakEntry { id: "ENLA3R1v", tier_label: "Background Bloat & Network", note: "Disables Windows telemetry/ad IDs safely without breaking updates." },
    GuideTweakEntry { id: "net_pwr001", tier_label: "Background Bloat & Network", note: "Stops Energy-Efficient Ethernet from sleeping your NIC during matches." },
];

const PHASE4_GOOD_TO_HAVE: &[GuideTweakEntry] = &[
    GuideTweakEntry { id: "NuWCOu4K", tier_label: "GPU Vendor Tuning", note: "Applies NVIDIA driver/power-management gaming defaults." },
    GuideTweakEntry { id: "ehOxENN4", tier_label: "GPU Vendor Tuning", note: "Optimizes AMD Radeon registry/power settings." },
    GuideTweakEntry { id: "9fg3h5sr", tier_label: "GPU Vendor Tuning", note: "Tunes Radeon Control Panel low-latency & shader defaults." },
    GuideTweakEntry { id: "QDMUbWag", tier_label: "GPU Vendor Tuning", note: "Optimizes integrated Intel GPU power/latency behavior." },
    GuideTweakEntry { id: "r4mf7nte", tier_label: "GPU Vendor Tuning", note: "Restores classic NVIDIA Image Sharpening toggle." },
    GuideTweakEntry { id: "bET8y0aD", tier_label: "Competitive Frame Pacing", note: "Reduces DWM presentation queue latency on Windows 11." },
    GuideTweakEntry { id: "cpu_park01", tier_label: "Competitive Frame Pacing", note: "Keeps CPU cores unparked to avoid micro-stutter on frametime spikes." },
    GuideTweakEntry { id: "cpu_boost01", tier_label: "Competitive Frame Pacing", note: "Uses aggressive CPU boost ramping (check laptop thermals if mobile)." },
    GuideTweakEntry { id: "gpu_mpo001", tier_label: "Competitive Frame Pacing", note: "Disables Multiplane Overlay to fix alt-tab flicker/stutter on some GPUs." },
    GuideTweakEntry { id: "YAnVLycP", tier_label: "Competitive Frame Pacing", note: "Disables pointer acceleration for 1:1 mouse movement." },
    GuideTweakEntry { id: "XLSEdxVW", tier_label: "Network & Services", note: "Applies low-latency TCP/network stack tuning." },
    GuideTweakEntry { id: "istk0001", tier_label: "Network & Services", note: "Disables dynamic interrupt steering for steadier frame delivery." },
    GuideTweakEntry { id: "PE9bgwi0", tier_label: "Network & Services", note: "Sets non-essential background services (print/telemetry/diag) to Manual/Disabled." },
    GuideTweakEntry { id: "z90xk5at", tier_label: "Quality of Life", note: "Removes Cortana/Search web clutter, widgets, and taskbar noise." },
    GuideTweakEntry { id: "tRKUtRGu", tier_label: "Quality of Life", note: "Restores the fast classic right-click context menu on Windows 11." },
    GuideTweakEntry { id: "3t0h7gxy", tier_label: "Quality of Life", note: "Trims slow third-party shell handlers from context menus." },
    GuideTweakEntry { id: "e2BzuKOD", tier_label: "Quality of Life", note: "Enables tighter spacing in Windows 11 File Explorer." },
    GuideTweakEntry { id: "co7irvci", tier_label: "Quality of Life", note: "Prevents Storage Sense from running automated disk sweeps mid-session." },
    GuideTweakEntry { id: "bAK0k9Cd", tier_label: "Quality of Life", note: "Stops Windows from compressing desktop wallpapers to 85% JPEG quality." },
    GuideTweakEntry { id: "X3M8P5kQ", tier_label: "Quality of Life", note: "Prevents Windows updates from resetting desktop icon layouts and themes." },
    GuideTweakEntry { id: "4lbijo1s", tier_label: "Quality of Life", note: "Shows all tray icons instead of hiding background apps behind the chevron." },
    GuideTweakEntry { id: "mi3edaf9", tier_label: "Quality of Life", note: "Restores lightweight classic Alt-Tab switcher on Windows 11." },
];

const PHASE5_POWER_USER: &[GuideTweakEntry] = &[
    GuideTweakEntry { id: "oPu4x2Ef", tier_label: "Interrupt & Hardware Latency", note: "Enables Message Signaled Interrupts (MSI mode) on supported PCIe GPUs/NICs." },
    GuideTweakEntry { id: "RqbxUufM", tier_label: "Interrupt & Hardware Latency", note: "Spreads GPU/NIC/USB interrupt affinities off Core 0 where beneficial." },
    GuideTweakEntry { id: "thm_throt01", tier_label: "Interrupt & Hardware Latency", note: "Forces active cooling; avoid on thin laptops running on battery." },
    GuideTweakEntry { id: "tmr_res001", tier_label: "Interrupt & Hardware Latency", note: "Disables dynamic tick & tunes timer resolution (increases idle power draw)." },
    GuideTweakEntry { id: "mem_comp01", tier_label: "Memory & I/O Tuning", note: "Disables RAM compression; best on systems with 16 GB+ RAM." },
    GuideTweakEntry { id: "A9kR7mQe", tier_label: "Memory & I/O Tuning", note: "Increases NIC receive/transmit ring buffers (adds small RAM per adapter)." },
    GuideTweakEntry { id: "xvbucgf2", tier_label: "Memory & I/O Tuning", note: "Disables Fullscreen Optimizations globally (some DX12 games prefer FSO on)." },
    GuideTweakEntry { id: "lZkyBm0w", tier_label: "Memory & I/O Tuning", note: "Disables SysMain/Superfetch (auto-skipped on SSD-only systems)." },
    GuideTweakEntry { id: "9C0X9LiC", tier_label: "Aggressive Debloat", note: "Curbs Windows background apps and store maintenance tasks." },
    GuideTweakEntry { id: "Ug4IxWMf", tier_label: "Aggressive Debloat", note: "Removes hiberfil.sys and disables Hibernation (saves several GB of SSD space)." },
    GuideTweakEntry { id: "DM9dsxiF", tier_label: "Aggressive Debloat", note: "Disables Xbox services & identity provider (breaks Xbox/Game Pass PC login)." },
    GuideTweakEntry { id: "uycq83fy", tier_label: "Aggressive Debloat", note: "Disables OneDrive auto-sync and background client." },
    GuideTweakEntry { id: "uax9Y8Ty", tier_label: "Aggressive Debloat", note: "Hardens NVIDIA privacy flags and telemetry tasks." },
    GuideTweakEntry { id: "u4P9s6Lm", tier_label: "Aggressive Debloat", note: "Disables NVIDIA telemetry container services." },
    GuideTweakEntry { id: "OVmpBwHD", tier_label: "Aggressive Debloat", note: "Tightens SMB network sharing settings (skip if you use local NAS shares)." },
    GuideTweakEntry { id: "D6Q1F8uZ", tier_label: "Aggressive Debloat", note: "Disables NTFS disk quotas (safe for single-user gaming PCs)." },
];

const PHASE6_NICHE_EXTREME: &[GuideTweakEntry] = &[
    // Tier 1: Specialized Tuning
    GuideTweakEntry { id: "segh0003", tier_label: "Tier 1: Specialized Tuning", note: "Experimental Windows memory management tweaks; benchmark before keeping." },
    GuideTweakEntry { id: "HDnWSARJ", tier_label: "Tier 1: Specialized Tuning", note: "Disables NIC Large Send Offload; useful only if experiencing packet stalls." },
    GuideTweakEntry { id: "9iomolwm", tier_label: "Tier 1: Specialized Tuning", note: "Disables browser GPU acceleration so games keep 100% VRAM/GPU." },
    GuideTweakEntry { id: "ctfmon26", tier_label: "Tier 1: Specialized Tuning", note: "Reduces text input framework overhead (may affect IME/emoji picker)." },
    GuideTweakEntry { id: "VbOudb5I", tier_label: "Tier 1: Specialized Tuning", note: "Enables on-screen NVIDIA DLSS debug watermark for testing." },
    GuideTweakEntry { id: "U2T5B8pX", tier_label: "Tier 1: Specialized Tuning", note: "Bypasses Windows 11 TPM/CPU upgrade checks." },
    GuideTweakEntry { id: "prgc3ohm", tier_label: "Tier 1: Specialized Tuning", note: "Replaces Task Manager default with Sysinternals Process Explorer." },
    GuideTweakEntry { id: "irsws4c4", tier_label: "Tier 1: Specialized Tuning", note: "Installs enhanced Registry Editor replacement." },
    GuideTweakEntry { id: "ha5sft34", tier_label: "Tier 1: Specialized Tuning", note: "Restores legacy Windows 7 Photo Viewer file associations." },
    // Tier 2: Update & Privacy Locks (only AFTER Phase 2 drivers)
    GuideTweakEntry { id: "gdid2026", tier_label: "Tier 2: Update & Privacy Locks", note: "Reduces OS device-ID tracking (experimental)." },
    GuideTweakEntry { id: "kX2f7A9M", tier_label: "Tier 2: Update & Privacy Locks", note: "Redirects Windows search web links to your default browser." },
    GuideTweakEntry { id: "eea0p7xz", tier_label: "Tier 2: Update & Privacy Locks", note: "Unlocks EU DMA Windows privacy behavior." },
    GuideTweakEntry { id: "vxlrldeq", tier_label: "Tier 2: Update & Privacy Locks", note: "Blocks automatic browser background updaters." },
    GuideTweakEntry { id: "eW9ePZyc", tier_label: "Tier 2: Update & Privacy Locks", note: "Disables Windows Insider telemetry/enrollment hooks." },
    GuideTweakEntry { id: "1crDlNK8", tier_label: "Tier 2: Update & Privacy Locks", note: "Stops Windows from auto-installing drivers & Razer Synapse; only use AFTER Phase 2." },
    GuideTweakEntry { id: "iMXahycT", tier_label: "Tier 2: Update & Privacy Locks", note: "Pauses/disables automatic Windows Updates; only use AFTER Phase 2 updates & drivers." },
    // Tier 3: Security & OS Stripping (highest impact)
    GuideTweakEntry { id: "boywrotd", tier_label: "Tier 3: Security & OS Stripping", note: "Disables VBS & Hyper-V for max FPS (breaks WSL2, Docker, and HVCI)." },
    GuideTweakEntry { id: "GVENRCnG", tier_label: "Tier 3: Security & OS Stripping", note: "Disables CPU Spectre/Meltdown mitigations; benchmark-only security tradeoff." },
    GuideTweakEntry { id: "uuBdJmZg", tier_label: "Tier 3: Security & OS Stripping", note: "Disables User Choice Protection Driver (UCPD)." },
    GuideTweakEntry { id: "P5L3Q8wN", tier_label: "Tier 3: Security & OS Stripping", note: "Disables local account security questions." },
    GuideTweakEntry { id: "V5L3S8kH", tier_label: "Tier 3: Security & OS Stripping", note: "Applies strict Windows security hardening (can block legacy tools)." },
    GuideTweakEntry { id: "0m4cgflh", tier_label: "Tier 3: Security & OS Stripping", note: "Disables UAC prompts completely; major security reduction." },
    GuideTweakEntry { id: "6r5xk7sb", tier_label: "Tier 3: Security & OS Stripping", note: "Disables Windows SmartScreen download warnings; major security reduction." },
    GuideTweakEntry { id: "a6xuekjx", tier_label: "Tier 3: Security & OS Stripping", note: "Disables Windows Defender real-time protection; dedicated offline/bench rigs only." },
    GuideTweakEntry { id: "012p0r0x", tier_label: "Tier 3: Security & OS Stripping", note: "Disables Windows built-in VPN services." },
    // Tier 4: Niche Shell & Boot Removals (most niche)
    GuideTweakEntry { id: "r01odzd9", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Silences all Windows toast notifications." },
    GuideTweakEntry { id: "cgcg315u", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Action Center / Notification panel." },
    GuideTweakEntry { id: "1uqq6b4x", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Windows Focus Assist." },
    GuideTweakEntry { id: "nrflzg6z", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Removes lock screen acrylic blur." },
    GuideTweakEntry { id: "uxMCjeFx", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Skips the Windows Lock Screen completely." },
    GuideTweakEntry { id: "gx5vkld5", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Removes the Lock option from Start power menu." },
    GuideTweakEntry { id: "bhixaibk", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Start Menu live tiles." },
    GuideTweakEntry { id: "up9wiW80", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables legacy My People taskbar feature." },
    GuideTweakEntry { id: "smwe5jff", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables desktop/shell transparency effects." },
    GuideTweakEntry { id: "ijn0qyv9", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Increases taskbar transparency level." },
    GuideTweakEntry { id: "ddfmnd4x", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Restores legacy Windows 10/7 volume slider flyout." },
    GuideTweakEntry { id: "A1y48HXQ", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Stops appending '- Shortcut' to newly created shortcuts." },
    GuideTweakEntry { id: "HpV3uIvW", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Print Spooler and Fax services (skip if you print)." },
    GuideTweakEntry { id: "eeonbkv7", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Ease of Access accessibility shortcuts/panels." },
    GuideTweakEntry { id: "VAipoxBx", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables legacy HomeGroup services." },
    GuideTweakEntry { id: "kHfXNuV9", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Windows touch/pen ink services (desktop-only)." },
    GuideTweakEntry { id: "hac9fl1v", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Windows Mobility Center (laptop quick-settings)." },
    GuideTweakEntry { id: "9s7QXRMh", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Restores F8 legacy boot menu." },
    GuideTweakEntry { id: "8pIEhLlF", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Reduces dual-boot menu timeout." },
    GuideTweakEntry { id: "DQ1beeJb", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Zeroes boot menu timeout (incompatible with Reduce Boot Menu Timeout)." },
    GuideTweakEntry { id: "eSdLihZR", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Shows verbose driver/startup messages during boot." },
    GuideTweakEntry { id: "vbz0p0ii", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables the Windows boot splash logo." },
    GuideTweakEntry { id: "2NCoz42m", tier_label: "Tier 4: Niche Shell & Boot Removals", note: "Disables Windows Boot UX completely (requires Disable Boot Logo first)." },
];

pub const GUIDE_PHASES: [GuidePhaseDef; 6] = [
    GuidePhaseDef {
        step_number: 1,
        key: GuidePhaseKey::SafetyBackup,
        title: "Safety First & Restore Point",
        subtitle: "Create a rollback safety net before changing any Windows settings",
        why_this_order: "On a fresh Windows install, record a clean baseline JSON backup and System Restore Point first so you can return to stock in one click.",
        risk: GuideRiskLevel::Safe,
        allow_batch_apply: false,
        tweak_entries: &[],
    },
    GuidePhaseDef {
        step_number: 2,
        key: GuidePhaseKey::DriversSetup,
        title: "Windows Updates & Core Drivers",
        subtitle: "Install OS updates, chipset, GPU, audio/LAN drivers, and game runtimes first",
        why_this_order: "Never optimize or block Windows/Driver updates before drivers are installed—stale or missing chipset/GPU drivers cause far more stutter than any registry tweak.",
        risk: GuideRiskLevel::Safe,
        allow_batch_apply: false,
        tweak_entries: &[],
    },
    GuidePhaseDef {
        step_number: 3,
        key: GuidePhaseKey::EssentialTweaks,
        title: "Essential Tweaks (Do First)",
        subtitle: "High-impact, zero-breakage gaming & responsiveness baseline",
        why_this_order: "Fixes Windows power throttling, Game Bar, background browser/telemetry load, and NIC sleep without altering core security or breaking Windows features.",
        risk: GuideRiskLevel::Safe,
        allow_batch_apply: true,
        tweak_entries: PHASE3_ESSENTIAL,
    },
    GuidePhaseDef {
        step_number: 4,
        key: GuidePhaseKey::GoodToHave,
        title: "Good-to-Have & Competitive Tweaks",
        subtitle: "GPU vendor tuning, frame-pacing latency, mouse 1:1, and desktop QoL",
        why_this_order: "Builds on the safe baseline with hardware-specific GPU profiles, unparked CPU cores, MPO fix, and clean Windows 11/10 usability tweaks.",
        risk: GuideRiskLevel::Low,
        allow_batch_apply: true,
        tweak_entries: PHASE4_GOOD_TO_HAVE,
    },
    GuidePhaseDef {
        step_number: 5,
        key: GuidePhaseKey::PowerUser,
        title: "Power User & Hardware Tuning",
        subtitle: "Interrupt affinities, MSI mode, timer resolution, and heavier debloat",
        why_this_order: "Targets competitive latency and SSD/RAM cleanup with clear tradeoffs (battery draw, Xbox/OneDrive removal, or fullscreen optimizations).",
        risk: GuideRiskLevel::Moderate,
        allow_batch_apply: false,
        tweak_entries: PHASE5_POWER_USER,
    },
    GuidePhaseDef {
        step_number: 6,
        key: GuidePhaseKey::NicheExtreme,
        title: "Niche, Experimental & High-Risk",
        subtitle: "Ordered from specialized tuning to update locks, security stripping, and shell removals",
        why_this_order: "Only inspect these after Phases 1–5 are stable. Items get progressively more niche and invasive down the page—toggle individually after reading each note.",
        risk: GuideRiskLevel::High,
        allow_batch_apply: false,
        tweak_entries: PHASE6_NICHE_EXTREME,
    },
];

pub fn clamp_guide_phase(index: usize) -> usize {
    index.min(GUIDE_PHASES.len() - 1)
}

pub fn checklist_for_phase(key: GuidePhaseKey, caps: &SystemCapabilities) -> Vec<GuideChecklistItem> {
    match key {
        GuidePhaseKey::SafetyBackup => vec![
            GuideChecklistItem {
                id: "safety_admin_check".into(),
                title: "Confirm Administrator privileges".into(),
                detail: if caps.is_admin {
                    "Running elevated as Administrator — HKLM, services, and power plans are unlocked.".into()
                } else {
                    "Currently Standard User — click 'Restart as Admin' in the top bar before applying system tweaks.".into()
                },
                quick_action: None,
                ctt_tweak_id: None,
            },
            GuideChecklistItem {
                id: "safety_backup_json".into(),
                title: "Export Baseline Backup JSON".into(),
                detail: "Saves your pre-tweak Hone-RS state snapshot to disk before making any changes.".into(),
                quick_action: Some(GuideQuickAction::ExportBaselineBackup),
                ctt_tweak_id: None,
            },
            GuideChecklistItem {
                id: "safety_restore_point".into(),
                title: "Create a Windows System Restore Point".into(),
                detail: "Enables System Protection on the OS drive and records a pre-optimization Windows restore point.".into(),
                quick_action: Some(GuideQuickAction::CreateRestorePoint),
                ctt_tweak_id: None,
            },
            GuideChecklistItem {
                id: "safety_system_protection".into(),
                title: "Verify System Protection is enabled on C:\\".into(),
                detail: "If restore point creation reports System Protection disabled, enable it on your OS drive first.".into(),
                quick_action: Some(GuideQuickAction::OpenSystemProtection),
                ctt_tweak_id: None,
            },
        ],
        GuidePhaseKey::DriversSetup => {
            let mut items = vec![
                GuideChecklistItem {
                    id: "driver_win_update".into(),
                    title: "Finish initial Windows Updates & reboot".into(),
                    detail: "Let Windows pull cumulative OS patches, DirectX, and baseline INF files before locking anything down.".into(),
                    quick_action: Some(GuideQuickAction::OpenWindowsUpdate),
                    ctt_tweak_id: None,
                },
                GuideChecklistItem {
                    id: "driver_chipset".into(),
                    title: "Install Motherboard Chipset Drivers (AMD / Intel)".into(),
                    detail: "Install latest chipset drivers from your motherboard or CPU vendor before GPU/audio tuning.".into(),
                    quick_action: Some(GuideQuickAction::OpenDeviceManager),
                    ctt_tweak_id: None,
                },
            ];

            if caps.has_nvidia {
                items.push(GuideChecklistItem {
                    id: "driver_gpu_nvidia".into(),
                    title: "Install NVIDIA GeForce Game Ready Driver".into(),
                    detail: "Detected NVIDIA GPU. Use clean install (or DDU in Safe Mode if switching GPU brands).".into(),
                    quick_action: Some(GuideQuickAction::OpenUrl("https://www.nvidia.com/Download/index.aspx")),
                    ctt_tweak_id: None,
                });
            }
            if caps.has_amd {
                items.push(GuideChecklistItem {
                    id: "driver_gpu_amd".into(),
                    title: "Install AMD Software: Adrenalin Driver".into(),
                    detail: "Detected AMD GPU. Install the latest WHQL Adrenalin release for your Radeon hardware.".into(),
                    quick_action: Some(GuideQuickAction::OpenUrl("https://www.amd.com/en/support")),
                    ctt_tweak_id: None,
                });
            }
            if caps.has_intel_gpu {
                items.push(GuideChecklistItem {
                    id: "driver_gpu_intel".into(),
                    title: "Install Intel Graphics / Arc Driver".into(),
                    detail: "Detected Intel GPU. Keep iGPU/Arc drivers current alongside any discrete GPU.".into(),
                    quick_action: Some(GuideQuickAction::OpenUrl("https://www.intel.com/content/www/us/en/download-center/home.html")),
                    ctt_tweak_id: None,
                });
            }
            if !caps.has_nvidia && !caps.has_amd && !caps.has_intel_gpu {
                items.push(GuideChecklistItem {
                    id: "driver_gpu_generic".into(),
                    title: "Install Dedicated GPU Driver".into(),
                    detail: "No vendor flag matched automatically—check Device Manager -> Display adapters and install your GPU driver.".into(),
                    quick_action: Some(GuideQuickAction::OpenDeviceManager),
                    ctt_tweak_id: None,
                });
            }

            items.push(GuideChecklistItem {
                id: "driver_lan_audio".into(),
                title: "Verify LAN/Wi-Fi & Audio Drivers in Device Manager".into(),
                detail: "Confirm zero yellow warning icons under Network adapters and Sound controllers.".into(),
                quick_action: Some(GuideQuickAction::OpenDeviceManager),
                ctt_tweak_id: None,
            });
            items.push(GuideChecklistItem {
                id: "driver_runtimes".into(),
                title: "Install Visual C++ Redistributables (2015–2022) & Runtimes".into(),
                detail: "Prevents missing-DLL launch errors in games and anti-cheat clients.".into(),
                quick_action: Some(GuideQuickAction::OpenUrl("https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist")),
                ctt_tweak_id: None,
            });
            items
        }
        GuidePhaseKey::EssentialTweaks => vec![
            GuideChecklistItem {
                id: "essential_ctt_telemetry".into(),
                title: "[CTT] Disable Windows Telemetry".into(),
                detail: "Optional Chris Titus Tech WinUtil baseline telemetry reduction with rollback snapshot.".into(),
                quick_action: None,
                ctt_tweak_id: Some("WPFTweaksTelemetry"),
            },
            GuideChecklistItem {
                id: "essential_ctt_consumer".into(),
                title: "[CTT] Disable Consumer Features (Auto-Installed Bloat Apps)".into(),
                detail: "Prevents Windows from silently installing promoted Store apps on fresh accounts.".into(),
                quick_action: None,
                ctt_tweak_id: Some("WPFTweaksConsumerFeatures"),
            },
            GuideChecklistItem {
                id: "essential_ctt_wpbt".into(),
                title: "[CTT] Disable WPBT (Vendor Bloat Injection)".into(),
                detail: "Stops motherboard firmware from auto-injecting vendor bloat installers at boot.".into(),
                quick_action: None,
                ctt_tweak_id: Some("WPFTweaksWPBT"),
            },
        ],
        _ => Vec::new(),
    }
}

pub fn drivers_phase_completed(caps: &SystemCapabilities, completed_steps: &HashSet<String>) -> bool {
    let items = checklist_for_phase(GuidePhaseKey::DriversSetup, caps);
    !items.is_empty() && items.iter().all(|item| completed_steps.contains(&item.id))
}

pub fn should_warn_before_update_lock(
    opt_id: &str,
    caps: &SystemCapabilities,
    completed_steps: &HashSet<String>,
) -> Option<&'static str> {
    if matches!(opt_id, "iMXahycT" | "1crDlNK8") && !drivers_phase_completed(caps, completed_steps) {
        Some("Phase 2 (Windows Updates & Core Drivers) is not marked complete yet. Complete driver installation before locking Windows/Driver updates.")
    } else {
        None
    }
}

pub fn phase_completion(
    phase: &GuidePhaseDef,
    catalog: &[OptimizationDef],
    caps: &SystemCapabilities,
    applied_ids: &HashSet<String>,
    completed_steps: &HashSet<String>,
) -> (usize, usize) {
    let checklist = checklist_for_phase(phase.key, caps);
    let mut done = 0usize;
    let mut total = 0usize;

    for item in &checklist {
        total += 1;
        let is_done = if let Some(cid) = item.ctt_tweak_id {
            completed_steps.contains(&item.id) || applied_ids.contains(&snapshot_id_for_ctt(cid))
        } else {
            completed_steps.contains(&item.id)
        };
        if is_done {
            done += 1;
        }
    }

    for entry in phase.tweak_entries {
        if let Some(opt) = catalog.iter().find(|o| o.id == entry.id) {
            if caps.supports_optimization(opt) {
                total += 1;
                if applied_ids.contains(entry.id) {
                    done += 1;
                }
            }
        }
    }

    (done, total)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickActionCommand {
    pub program: &'static str,
    pub args: Vec<&'static str>,
    pub description: &'static str,
}

pub fn quick_action_command(action: &GuideQuickAction) -> Option<QuickActionCommand> {
    match action {
        GuideQuickAction::OpenWindowsUpdate => Some(QuickActionCommand {
            program: "explorer.exe",
            args: vec!["ms-settings:windowsupdate"],
            description: "Open Windows Update settings",
        }),
        GuideQuickAction::OpenDeviceManager => Some(QuickActionCommand {
            program: "mmc.exe",
            args: vec!["devmgmt.msc"],
            description: "Open Device Manager",
        }),
        GuideQuickAction::OpenSystemProtection => Some(QuickActionCommand {
            program: "SystemPropertiesProtection.exe",
            args: Vec::new(),
            description: "Open System Protection settings",
        }),
        GuideQuickAction::OpenUrl(url) if url.starts_with("https://") => Some(QuickActionCommand {
            program: "explorer.exe",
            args: vec![url],
            description: "Open official driver download page",
        }),
        GuideQuickAction::CreateRestorePoint => Some(QuickActionCommand {
            program: "powershell.exe",
            args: vec![
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "$ErrorActionPreference = 'Stop'; Enable-ComputerRestore -Drive \"$env:SystemDrive\\\"; Checkpoint-Computer -Description 'Hone-RS Pre-Optimization' -RestorePointType 'MODIFY_SETTINGS'",
            ],
            description: "Create Windows System Restore Point",
        }),
        GuideQuickAction::ExportBaselineBackup | GuideQuickAction::OpenUrl(_) => None,
    }
}

pub fn execute_quick_action(
    action: &GuideQuickAction,
    store: &SnapshotStore,
    state: &AppState,
    dry_run: bool,
) -> Result<String, String> {
    if matches!(action, GuideQuickAction::ExportBaselineBackup) {
        if dry_run {
            return Ok(format!(
                "DRY-RUN: Would export baseline backup JSON under {}",
                store.data_dir().display()
            ));
        }
        let path = store.export_full_backup(state)?;
        return Ok(format!("Exported baseline backup to {}", path.display()));
    }

    let cmd = quick_action_command(action)
        .ok_or_else(|| "Unsupported or unsafe quick action URL.".to_string())?;

    if dry_run {
        return Ok(format!(
            "DRY-RUN: Would run {} {}",
            cmd.program,
            cmd.args.join(" ")
        ));
    }

    if matches!(action, GuideQuickAction::CreateRestorePoint) {
        let out = Command::new(cmd.program)
            .args(&cmd.args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("Failed to launch {}: {}", cmd.program, e))?;
        if !out.status.success() {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if stderr.is_empty() {
                "Restore point creation failed (ensure System Protection is enabled on C:\\ and run as Admin).".into()
            } else {
                format!("Restore point creation failed: {stderr}")
            });
        }
        return Ok("Created Windows System Restore Point ('Hone-RS Pre-Optimization').".into());
    }

    Command::new(cmd.program)
        .args(&cmd.args)
        .spawn()
        .map_err(|e| format!("Failed to launch {}: {}", cmd.program, e))?;
    Ok(format!("Launched {}", cmd.description))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ctt::load_ctt_tweaks;
    use crate::model::load_catalog;
    use std::collections::HashMap;

    #[test]
    fn guide_covers_all_98_optimizations_in_dependency_order() {
        let catalog = load_catalog();
        let ctt = load_ctt_tweaks();
        let cat_map: HashMap<&str, &OptimizationDef> =
            catalog.iter().map(|o| (o.id.as_str(), o)).collect();
        let ctt_ids: HashSet<&str> = ctt.iter().map(|t| t.id.as_str()).collect();

        let mut seen = HashMap::new();
        let mut flat_pos = 0usize;
        for phase in &GUIDE_PHASES {
            for entry in phase.tweak_entries {
                assert!(cat_map.contains_key(entry.id), "Unknown ID {}", entry.id);
                assert!(seen.insert(entry.id, flat_pos).is_none(), "Duplicate ID {}", entry.id);
                flat_pos += 1;
            }
            for item in checklist_for_phase(phase.key, &SystemCapabilities::default()) {
                if let Some(cid) = item.ctt_tweak_id {
                    assert!(ctt_ids.contains(cid), "Unknown CTT ID {}", cid);
                }
            }
        }
        assert_eq!(seen.len(), catalog.len(), "Every native optimization must belong to a guide phase");

        for (id, pos) in &seen {
            for dep in &cat_map[id].depends_on {
                let dep_pos = seen.get(dep.as_str()).expect("Dependency must exist in guide");
                assert!(dep_pos < pos, "Dependency {} must appear before {}", dep, id);
            }
        }
        assert!(!GUIDE_PHASES[5].allow_batch_apply);
    }

    #[test]
    fn driver_checklist_adapts_to_gpus_and_warns_before_update_locks() {
        let dual_gpu = SystemCapabilities {
            has_nvidia: true,
            has_intel_gpu: true,
            ..Default::default()
        };
        let items = checklist_for_phase(GuidePhaseKey::DriversSetup, &dual_gpu);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert!(ids.contains(&"driver_gpu_nvidia"));
        assert!(ids.contains(&"driver_gpu_intel"));
        assert!(!ids.contains(&"driver_gpu_amd"));

        let mut done = HashSet::new();
        assert!(!drivers_phase_completed(&dual_gpu, &done));
        assert!(should_warn_before_update_lock("iMXahycT", &dual_gpu, &done).is_some());
        assert!(should_warn_before_update_lock("1crDlNK8", &dual_gpu, &done).is_some());
        assert!(should_warn_before_update_lock("5Q8oOtIH", &dual_gpu, &done).is_none());

        for item in &items {
            done.insert(item.id.clone());
        }
        assert!(drivers_phase_completed(&dual_gpu, &done));
        assert!(should_warn_before_update_lock("iMXahycT", &dual_gpu, &done).is_none());
        assert_eq!(clamp_guide_phase(99), GUIDE_PHASES.len() - 1);
    }

    #[test]
    fn quick_actions_resolve_safe_commands_and_respect_dry_run() {
        assert_eq!(
            quick_action_command(&GuideQuickAction::OpenWindowsUpdate)
                .unwrap()
                .program,
            "explorer.exe"
        );
        assert_eq!(
            quick_action_command(&GuideQuickAction::OpenDeviceManager)
                .unwrap()
                .args,
            vec!["devmgmt.msc"]
        );
        assert_eq!(
            quick_action_command(&GuideQuickAction::OpenSystemProtection)
                .unwrap()
                .program,
            "SystemPropertiesProtection.exe"
        );
        assert!(quick_action_command(&GuideQuickAction::ExportBaselineBackup).is_none());

        let tmp = std::env::temp_dir().join(format!("hone_rs_guide_qa_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());
        let state = AppState::default();

        let dry_msg =
            execute_quick_action(&GuideQuickAction::OpenDeviceManager, &store, &state, true)
                .unwrap();
        assert!(dry_msg.contains("DRY-RUN"));

        let backup_msg =
            execute_quick_action(&GuideQuickAction::ExportBaselineBackup, &store, &state, false)
                .unwrap();
        assert!(backup_msg.contains("Exported baseline backup"));

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn launcher_quick_actions_do_not_auto_complete_steps() {
        assert!(GuideQuickAction::ExportBaselineBackup.auto_completes_step());
        assert!(GuideQuickAction::CreateRestorePoint.auto_completes_step());
        assert!(!GuideQuickAction::OpenWindowsUpdate.auto_completes_step());
        assert!(!GuideQuickAction::OpenDeviceManager.auto_completes_step());
        assert!(!GuideQuickAction::OpenSystemProtection.auto_completes_step());
        assert!(!GuideQuickAction::OpenUrl("https://www.nvidia.com/Download/index.aspx").auto_completes_step());
    }

    #[test]
    fn create_restore_point_uses_stop_error_action_and_single_card_action() {
        let cmd = quick_action_command(&GuideQuickAction::CreateRestorePoint).unwrap();
        let script = cmd.args.last().unwrap();
        assert!(script.contains("$ErrorActionPreference = 'Stop';"));
        assert!(GuideQuickAction::CreateRestorePoint.runs_in_background());
        assert!(!GuideQuickAction::OpenDeviceManager.runs_in_background());

        let phase1 = checklist_for_phase(GuidePhaseKey::SafetyBackup, &SystemCapabilities::default());
        let rp = phase1.iter().find(|i| i.id == "safety_restore_point").unwrap();
        assert!(rp.ctt_tweak_id.is_none());
    }
}
