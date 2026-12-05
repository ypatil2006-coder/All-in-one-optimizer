use super::executor::OpAction;
use crate::snapshot::RegHive;

pub fn actions(id: &str) -> Option<Vec<OpAction>> {
    use OpAction::*;
    use RegHive::*;

    let list = match id {
        // Optimize FPS & Input Lag
        "5Q8oOtIH" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", name: "SystemResponsiveness", value: 10 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "GPU Priority", value: 8 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "Priority", value: 6 },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "Scheduling Category", value: "High" },
            RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "SFIO Priority", value: "High" },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\PriorityControl", name: "Win32PrioritySeparation", value: 0x26 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", name: "HwSchMode", value: 2 },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_Enabled", value: 0 },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_FSEBehaviorMode", value: 2 },
        ],
        // Optimize NVIDIA Performance
        "NuWCOu4K" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PowerMizerEnable", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PowerMizerLevel", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PowerMizerLevelAC", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PerfLevelSrc", value: 0x2222 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\nvlddmkm\Parameters\FTS", name: "EnableRID73779", value: 1 },
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\Global\NVTweak", name: "Gestalt", value: 1 },
        ],
        // Optimize Radeon Control Panel Settings
        "9fg3h5sr" => vec![
            RegDword { hive: Hkcu, path: r"Software\AMD\CN", name: "AutoUpdate", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\AMD\CN", name: "LiveUpdate", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\AMD\CN", name: "EnableWebContent", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\AMD\CN", name: "CollectUsageData", value: 0 },
        ],
        // Optimize AMD GPU Settings
        "ehOxENN4" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "EnableUlps", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "EnableUlps_NA", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PP_ThermalAutoThrottlingEnable", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "StutterMode", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "KMD_DeLagEnabled", value: 1 },
        ],
        // Optimize Integrated Intel GPU
        "QDMUbWag" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Intel\GMM", name: "DedicatedSegmentSize", value: 512 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PowerAcPolicy", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PowerDcPolicy", value: 0 },
        ],
        // Optimize Device Affinities
        "RqbxUufM" => vec![PowerShellPair {
            apply_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq 'Affinity Policy' } | ForEach-Object { $p = $_.PSPath; if ((Get-ItemProperty $p -Name 'DevicePolicy' -ErrorAction SilentlyContinue).DevicePolicy -ne 5) { Set-ItemProperty -Path $p -Name 'DevicePolicy' -Value 5 -Type DWord -ErrorAction SilentlyContinue } }"#,
            revert_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq 'Affinity Policy' } | ForEach-Object { Remove-ItemProperty -Path $_.PSPath -Name 'DevicePolicy' -ErrorAction SilentlyContinue }"#,
            note: "PCI Device Affinity Policy",
        }],
        // Optimize Message Signal Interrupts
        "oPu4x2Ef" => vec![PowerShellPair {
            apply_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq 'MessageSignaledInterruptProperties' } | ForEach-Object { Set-ItemProperty -Path $_.PSPath -Name 'MSISupported' -Value 1 -Type DWord -ErrorAction SilentlyContinue }"#,
            revert_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Enum\PCI' -Recurse -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -eq 'MessageSignaledInterruptProperties' } | ForEach-Object { Set-ItemProperty -Path $_.PSPath -Name 'MSISupported' -Value 0 -Type DWord -ErrorAction SilentlyContinue }"#,
            note: "PCIe MSI Mode",
        }],
        // Optimize Storage & Memory
        "3WwEZo0M" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "LargeSystemCache", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "DisablePagingExecutive", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "ClearPageFileAtShutdown", value: 0 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\FileSystem", name: "NtfsDisableLastAccessUpdate", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\FileSystem", name: "NtfsMemoryUsage", value: 2 },
            CommandPair {
                program: "fsutil",
                apply_args: vec!["behavior", "set", "disablelastaccess", "1"],
                revert_args: vec!["behavior", "set", "disablelastaccess", "0"],
            },
        ],
        // Optimize Network Performance
        "XLSEdxVW" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", name: "NetworkThrottlingIndex", value: 0xFFFF_FFFF },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "DefaultTTL", value: 64 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "TcpMaxDataRetransmissions", value: 5 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\ServiceProvider", name: "DnsPriority", value: 6 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\ServiceProvider", name: "HostsPriority", value: 5 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\ServiceProvider", name: "LocalPriority", value: 4 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\ServiceProvider", name: "NetbtPriority", value: 7 },
            CommandPair {
                program: "netsh",
                apply_args: vec!["int", "tcp", "set", "global", "ecncapability=disabled", "timestamps=disabled", "rss=enabled"],
                revert_args: vec!["int", "tcp", "set", "global", "ecncapability=default", "timestamps=default", "rss=enabled"],
            },
        ],
        // Reduce Windows Background Activity
        "9C0X9LiC" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", name: "GlobalUserDisabled", value: 1 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Search", name: "BackgroundAppGlobalToggle", value: 0 },
            ServiceStart { name: "DiagTrack", start: 4, stop_now: true },
            ServiceStart { name: "dmwappushservice", start: 4, stop_now: true },
            ScheduledTaskState { path: r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser", enabled: false },
            ScheduledTaskState { path: r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator", enabled: false },
        ],
        // Optimize Browser Background
        "vuhb28o8" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Google\Chrome", name: "BackgroundModeEnabled", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Google\Chrome", name: "MetricsReportingEnabled", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Edge", name: "BackgroundModeEnabled", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Edge", name: "StartupBoostEnabled", value: 0 },
        ],
        // Enhance NVIDIA Privacy
        "uax9Y8Ty" => vec![
            ServiceStart { name: "NvTelemetryContainer", start: 4, stop_now: true },
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\NvControlPanel2\Client", name: "OptInOrOutPreference", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\Global\FTS", name: "EnableRID44231", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\Global\FTS", name: "EnableRID64640", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\NVIDIA Corporation\Global\FTS", name: "EnableRID66610", value: 0 },
        ],
        // Disable Hibernation
        "Ug4IxWMf" => vec![
            Hibernation { enabled: false },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", name: "HiberbootEnabled", value: 0 },
        ],
        // Optimize Windows Explorer
        "7cOugH6F" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "LaunchTo", value: 1 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "HideFileExt", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowSyncProviderNotifications", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowRecent", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ShowFrequent", value: 0 },
        ],
        _ => return None,
    };
    Some(list)
}
