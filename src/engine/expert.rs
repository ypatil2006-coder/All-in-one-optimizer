use super::executor::OpAction;
use crate::snapshot::RegHive;

pub fn actions(id: &str) -> Option<Vec<OpAction>> {
    use OpAction::*;
    use RegHive::*;

    let list = match id {
        // Reduce Text Input Overhead
        "ctfmon26" => vec![
            ServiceStart { name: "TabletInputService", start: 4, stop_now: true },
            ServiceStart { name: "TextInputManagementService", start: 4, stop_now: true },
            RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Run", name: "ctfmon" },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\CTF", name: "Disable Thread Input Manager", value: 1 },
        ],
        // Maximize Receive and Transmit Buffer
        "A9kR7mQe" => vec![PowerShellPair {
            apply_script: r#"if (Get-Command Get-NetAdapter -ErrorAction SilentlyContinue) { Get-NetAdapter -Physical -ErrorAction SilentlyContinue | ForEach-Object { $n = $_.Name; Get-NetAdapterAdvancedProperty -Name $n -ErrorAction SilentlyContinue | Where-Object { $_.RegistryKeyword -in @('*ReceiveBuffers','*TransmitBuffers') -and $_.ValidDisplayValues } | ForEach-Object { $max = ($_.ValidDisplayValues | Measure-Object -Maximum).Maximum; if ($max) { Set-NetAdapterAdvancedProperty -Name $n -RegistryKeyword $_.RegistryKeyword -RegistryValue $max -ErrorAction SilentlyContinue } } } }"#,
            revert_script: r#"if (Get-Command Get-NetAdapter -ErrorAction SilentlyContinue) { Get-NetAdapter -Physical -ErrorAction SilentlyContinue | ForEach-Object { $n = $_.Name; Reset-NetAdapterAdvancedProperty -Name $n -DisplayName '*Receive Buffers','*Transmit Buffers' -ErrorAction SilentlyContinue } }"#,
            note: "NIC Receive/Transmit Buffers",
        }],
        // Disable VBS & Hyper-V
        "boywrotd" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\DeviceGuard", name: "EnableVirtualizationBasedSecurity", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", name: "Enabled", value: 0 },
            BcdEditSet { key: "hypervisorlaunchtype", value: "Off" },
        ],
        // Disable NVIDIA Telemetry Components
        "u4P9s6Lm" => vec![
            ServiceStart { name: "NvTelemetryContainer", start: 4, stop_now: true },
            ScheduledTaskState { path: r"\NvTmRep_CrashReport1_{B2FE1952-0186-46C3-BAEC-A80AA35AC5B8}", enabled: false },
            ScheduledTaskState { path: r"\NvTmRep_CrashReport2_{B2FE1952-0186-46C3-BAEC-A80AA35AC5B8}", enabled: false },
            ScheduledTaskState { path: r"\NvTmRep_CrashReport3_{B2FE1952-0186-46C3-BAEC-A80AA35AC5B8}", enabled: false },
            ScheduledTaskState { path: r"\NvTmRep_CrashReport4_{B2FE1952-0186-46C3-BAEC-A80AA35AC5B8}", enabled: false },
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\NvControlPanel2\Client", name: "OptInOrOutPreference", value: 0 },
        ],
        // Enable Classic Windows Photo Viewer
        "ha5sft34" => vec![
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations", name: ".jpg", value: "PhotoViewer.FileAssoc.Tiff" },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations", name: ".jpeg", value: "PhotoViewer.FileAssoc.Tiff" },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations", name: ".png", value: "PhotoViewer.FileAssoc.Tiff" },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations", name: ".bmp", value: "PhotoViewer.FileAssoc.Tiff" },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows Photo Viewer\Capabilities\FileAssociations", name: ".gif", value: "PhotoViewer.FileAssoc.Tiff" },
        ],
        // Disable Browser Hardware Acceleration
        "9iomolwm" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Google\Chrome", name: "HardwareAccelerationModeEnabled", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Edge", name: "HardwareAccelerationModeEnabled", value: 0 },
        ],
        // Disable OneDrive
        "uycq83fy" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\OneDrive", name: "DisableFileSyncNGSC", value: 1 },
            RegDeleteVal { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Run", name: "OneDrive" },
            CommandPair {
                program: "taskkill",
                apply_args: vec!["/F", "/IM", "OneDrive.exe"],
                revert_args: vec!["/C", "echo", "OneDrive re-enabled via policy"],
            },
        ],
        // Disable Superfetch (Sysmain)
        "lZkyBm0w" => vec![
            ServiceStart { name: "SysMain", start: 4, stop_now: true },
        ],
        // Disable Windows Automatic Updates
        "iMXahycT" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", name: "NoAutoUpdate", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate\AU", name: "AUOptions", value: 2 },
        ],
        // Disable Xbox
        "DM9dsxiF" => vec![
            ServiceStart { name: "XblAuthManager", start: 4, stop_now: true },
            ServiceStart { name: "XblGameSave", start: 4, stop_now: true },
            ServiceStart { name: "XboxNetApiSvc", start: 4, stop_now: true },
            ServiceStart { name: "XboxGipSvc", start: 4, stop_now: true },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_Enabled", value: 0 },
        ],
        // Reduce Boot Menu Timeout
        "8pIEhLlF" => vec![
            BcdEditSet { key: "timeout", value: "2" },
        ],
        // Disable Windows Security Questions
        "P5L3Q8wN" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "NoLocalPasswordResetQuestions", value: 1 },
        ],
        // Bypass Windows 11 Checks
        "U2T5B8pX" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\Setup\LabConfig", name: "BypassTPMCheck", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\Setup\LabConfig", name: "BypassSecureBootCheck", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\Setup\LabConfig", name: "BypassRAMCheck", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\Setup\LabConfig", name: "BypassCPUCheck", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\Setup\LabConfig", name: "BypassStorageCheck", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\Setup\MoSetup", name: "AllowUpgradesWithUnsupportedTPMOrCPU", value: 1 },
        ],
        // Harden Windows Security
        "V5L3S8kH" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Lsa", name: "RestrictAnonymous", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Lsa", name: "RestrictAnonymousSAM", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Lsa", name: "LmCompatibilityLevel", value: 5 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Lsa", name: "NoLMHash", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "SMB1", value: 0 },
        ],
        // Reduce Device Tracking
        "gdid2026" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "EnableCdp", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "PublishUserActivities", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "UploadUserActivities", value: 0 },
            ServiceStart { name: "CDPSvc", start: 4, stop_now: true },
            HostsBlock {
                marker: "DEVICE_TRACKING",
                domains: &[
                    "v10.events.data.microsoft.com",
                    "v20.events.data.microsoft.com",
                    "settings-win.data.microsoft.com",
                ],
            },
        ],
        // Redirect Web Searches to Default Browser
        "kX2f7A9M" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "BingSearchEnabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Policies\Microsoft\Windows\Explorer", name: "DisableSearchBoxSuggestions", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\Windows Search", name: "DisableWebSearch", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\Windows Search", name: "ConnectedSearchUseWeb", value: 0 },
        ],
        // Unlock EU Privacy Mode
        "eea0p7xz" => vec![
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Control Panel\DeviceRegion", name: "DeviceRegion", value: "FR" },
            RegString { hive: Hkcu, path: r"Control Panel\International\Geo", name: "Name", value: "FR" },
            RegString { hive: Hkcu, path: r"Control Panel\International\Geo", name: "Nation", value: "84" },
        ],
        _ => return None,
    };
    Some(list)
}
