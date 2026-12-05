use super::executor::OpAction;
use crate::snapshot::RegHive;

const LINEAR_MOUSE_X: &[u8] = &[
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x15, 0x6e, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x40, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x29, 0xdc, 0x03, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x00, 0x28, 0x00, 0x00, 0x00, 0x00, 0x00,
];

const LINEAR_MOUSE_Y: &[u8] = &[
    0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
    0xfd, 0x11, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0x24, 0x04, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xfc, 0x12, 0x00, 0x00, 0x00, 0x00, 0x00,
    0x00, 0xc0, 0xbb, 0x01, 0x00, 0x00, 0x00, 0x00,
];

pub fn actions(id: &str) -> Option<Vec<OpAction>> {
    use OpAction::*;
    use RegHive::*;

    let list = match id {
        // Disable Windows GameBar
        "tKM21cdI" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\GameDVR", name: "AppCaptureEnabled", value: 0 },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_Enabled", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", name: "AllowGameDVR", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\GameBar", name: "AllowAutoGameMode", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\GameBar", name: "UseNexusForGameBarEnabled", value: 0 },
        ],
        // Reduce Ads & Tracking
        "ENLA3R1v" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\DataCollection", name: "AllowTelemetry", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\AdvertisingInfo", name: "Enabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Privacy", name: "TailoredExperiencesWithDiagnosticDataEnabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-338388Enabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-338389Enabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SubscribedContent-353698Enabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager", name: "SystemPaneSuggestionsEnabled", value: 0 },
        ],
        // Enable Maximum Performance Power Mode
        "k6ad89bg" => vec![PowerPlanMaxPerformance],
        // Optimize Graphics Presentation Latency
        "bET8y0aD" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", name: "HwSchMode", value: 2 },
            RegString { hive: Hkcu, path: r"Software\Microsoft\DirectX\UserGpuPreferences", name: "DirectXUserGlobalSettings", value: "VRROptimizeEnable=1;SwapEffectUpgradeEnable=1;" },
        ],
        // Disable Dynamic Interrupt Steering
        "istk0001" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel", name: "InterruptSteeringDisabled", value: 1 },
        ],
        // Clean Taskbar, Start Menu and Search
        "z90xk5at" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "SearchboxTaskbarMode", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "BingSearchEnabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Policies\Microsoft\Windows\Explorer", name: "DisableSearchBoxSuggestions", value: 1 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "TaskbarDa", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "TaskbarMn", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowTaskViewButton", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "Start_IrisRecommendations", value: 0 },
        ],
        // Optimize Mouse
        "YAnVLycP" => vec![
            RegString { hive: Hkcu, path: r"Control Panel\Mouse", name: "MouseSpeed", value: "0" },
            RegString { hive: Hkcu, path: r"Control Panel\Mouse", name: "MouseThreshold1", value: "0" },
            RegString { hive: Hkcu, path: r"Control Panel\Mouse", name: "MouseThreshold2", value: "0" },
            RegBinary { hive: Hkcu, path: r"Control Panel\Mouse", name: "SmoothMouseXCurve", value: LINEAR_MOUSE_X },
            RegBinary { hive: Hkcu, path: r"Control Panel\Mouse", name: "SmoothMouseYCurve", value: LINEAR_MOUSE_Y },
        ],
        // Disable Windows Services
        "PE9bgwi0" => vec![
            ServiceStart { name: "WSearch", start: 4, stop_now: true },
            ServiceStart { name: "MapsBroker", start: 4, stop_now: true },
            ServiceStart { name: "RemoteRegistry", start: 4, stop_now: true },
            ServiceStart { name: "WerSvc", start: 4, stop_now: true },
            ServiceStart { name: "RetailDemo", start: 4, stop_now: true },
            ServiceStart { name: "wisvc", start: 4, stop_now: true },
        ],
        // Optimize SMB
        "OVmpBwHD" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "SMB1", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "EnableMultichannel", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters", name: "DisableBandwidthThrottling", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanWorkstation\Parameters", name: "EnableLargeMtu", value: 1 },
        ],
        // Disable Disk Quotas
        "D6Q1F8uZ" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows NT\DiskQuota", name: "Enable", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows NT\DiskQuota", name: "Enforce", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows NT\DiskQuota", name: "LogEventOverLimit", value: 0 },
        ],
        _ => return None,
    };
    Some(list)
}
