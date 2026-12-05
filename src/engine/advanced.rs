use super::executor::OpAction;
use crate::snapshot::RegHive;

pub fn actions(id: &str) -> Option<Vec<OpAction>> {
    use OpAction::*;
    use RegHive::*;

    let list = match id {
        // Install Process Explorer Task Manager
        "prgc3ohm" => vec![
            PowerShellPair {
                apply_script: r#"if (-not (Get-Command winget -ErrorAction SilentlyContinue)) { throw 'winget is not installed on this Windows version (install Process Explorer manually on Windows 7).' }; winget install --id Microsoft.Sysinternals.ProcessExplorer --accept-package-agreements --accept-source-agreements --silent; $p = (Get-Command procexp64.exe -ErrorAction SilentlyContinue).Source; if ($p) { New-Item 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe' -Force | Out-Null; Set-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe' -Name 'Debugger' -Value $p }"#,
                revert_script: r#"Remove-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\taskmgr.exe' -Name 'Debugger' -ErrorAction SilentlyContinue"#,
                note: "Process Explorer Task Manager replacement",
            },
        ],
        // Install Enhanced Registry Editor
        "irsws4c4" => vec![
            PowerShellPair {
                apply_script: r#"if (-not (Get-Command winget -ErrorAction SilentlyContinue)) { throw 'winget is not installed on this Windows version.' }; winget install --id Torchsoft.RegistryWorkshop --accept-package-agreements --accept-source-agreements --silent"#,
                revert_script: r#"if (Get-Command winget -ErrorAction SilentlyContinue) { winget uninstall --id Torchsoft.RegistryWorkshop --silent }"#,
                note: "Enhanced Registry Editor installation",
            },
        ],
        // Disable Windows Defender
        "a6xuekjx" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows Defender", name: "DisableAntiSpyware", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection", name: "DisableRealtimeMonitoring", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection", name: "DisableBehaviorMonitoring", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows Defender\Real-Time Protection", name: "DisableOnAccessProtection", value: 1 },
        ],
        // Disable Windows Smartscreen
        "6r5xk7sb" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "EnableSmartScreen", value: 0 },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer", name: "SmartScreenEnabled", value: "Off" },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Edge", name: "SmartScreenEnabled", value: 0 },
        ],
        // Disable VPN Support
        "012p0r0x" => vec![
            ServiceStart { name: "RasMan", start: 4, stop_now: true },
            ServiceStart { name: "SstpSvc", start: 4, stop_now: true },
            ServiceStart { name: "IKEEXT", start: 4, stop_now: true },
            ServiceStart { name: "PolicyAgent", start: 4, stop_now: true },
        ],
        // Disable Mitigations
        "GVENRCnG" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "FeatureSettingsOverride", value: 3 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "FeatureSettingsOverrideMask", value: 3 },
            BcdEditSet { key: "nx", value: "AlwaysOff" },
        ],
        // Enable Modern Windows Memory Management
        "segh0003" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\SegmentHeap", name: "Enabled", value: 1 },
        ],
        // Disable Fullscreen Optimization
        "xvbucgf2" => vec![
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_FSEBehaviorMode", value: 2 },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_HonorUserFSEBehaviorMode", value: 1 },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_DXGIHonorFSEWindowsCompatible", value: 1 },
        ],
        // Disable Large Send Offloads
        "HDnWSARJ" => vec![PowerShellPair {
            apply_script: r#"if (Get-Command Disable-NetAdapterLso -ErrorAction SilentlyContinue) { Disable-NetAdapterLso -Name '*' -ErrorAction SilentlyContinue } else { Get-NetAdapter -ErrorAction SilentlyContinue | Out-Null }"#,
            revert_script: r#"if (Get-Command Enable-NetAdapterLso -ErrorAction SilentlyContinue) { Enable-NetAdapterLso -Name '*' -ErrorAction SilentlyContinue }"#,
            note: "Network Adapter Large Send Offload (LSO)",
        }],
        // Disable User Account Control (UAC)
        "0m4cgflh" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", name: "ConsentPromptBehaviorAdmin", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", name: "PromptOnSecureDesktop", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", name: "EnableLUA", value: 0 },
        ],
        // Disable User Choice Protection Driver (UCPD)
        "uuBdJmZg" => vec![
            ServiceStart { name: "UCPD", start: 4, stop_now: false },
            ScheduledTaskState { path: r"\Microsoft\Windows\AppxDeploymentClient\UCPD velocity", enabled: false },
        ],
        // Disable Windows Boot Interface
        "2NCoz42m" => vec![
            BcdEditSet { key: "bootux", value: "Disabled" },
        ],
        // Disable Driver Updates and Razer Auto-Install
        "1crDlNK8" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\WindowsUpdate", name: "ExcludeWUDriversInQualityUpdate", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\DriverSearching", name: "SearchOrderConfig", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\DeviceInstall\Settings", name: "DisableSendGenericDriverNotFoundToWER", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\DeviceInstall\Restrictions", name: "DenyUnspecified", value: 0 },
        ],
        // Enable DLSS Indicator
        "VbOudb5I" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\Global\NGXCore", name: "ShowDlssIndicator", value: 1024 },
        ],
        _ => return None,
    };
    Some(list)
}
