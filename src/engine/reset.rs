use super::executor::{apply_actions, OpAction, TweakResult};
use crate::model::{OptimizationDef, Section, SystemCapabilities};
use crate::snapshot::{RegHive, SnapshotStore};

pub const WINDOWS_RESET_ID: &str = "windows_stock_reset";

pub fn reset_def() -> OptimizationDef {
    OptimizationDef {
        id: WINDOWS_RESET_ID.into(),
        name: "Reset Windows to Stock Defaults".into(),
        description: "Restores modified Windows power, scheduler, MMCSS, Game DVR, VBS, IFEO, GPU, service, scheduled task, and network registry overrides back to Microsoft stock defaults after creating an automatic rollback snapshot.".into(),
        section: Section::Recommended,
        order: 0,
        is_restart: true,
        has_no_revert: false,
        force_revert_skip: false,
        show_acknowledgement: true,
        acknowledgement_description: "This will save a snapshot of your current Windows settings and restore modified power, scheduler, GPU/IFEO, service, and network overrides to Microsoft stock defaults. A reboot is recommended afterward.".into(),
        premium: false,
        categories: vec![],
        tags: vec![],
        checks: vec![],
        depends_on: vec![],
        incompatible_with: vec![],
    }
}

pub fn build_windows_stock_reset_actions() -> Vec<OpAction> {
    build_windows_stock_reset_actions_for_os(&SystemCapabilities {
        windows_build: 19045,
        is_win10_or_less: true,
        ..Default::default()
    })
}

pub fn build_windows_stock_reset_actions_for_os(caps: &SystemCapabilities) -> Vec<OpAction> {
    use OpAction::*;
    use RegHive::*;

    let mut actions = vec![
        // 1. Power & Throttling
        CommandPair {
            program: "powercfg",
            apply_args: vec!["/setactive", "381b4222-f694-41f0-9685-ff5bb260df2e"],
            revert_args: vec!["/list"],
        },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", name: "PowerThrottlingOff" },

        // 2. Kernel, Memory & Driver Search
        RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "DisablePagingExecutive", value: 0 },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "LargeSystemCache" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Memory Management", name: "DpcWatchdogProfileOffset" },
        RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\PriorityControl", name: "Win32PrioritySeparation", value: 2 },
        RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\DriverSearching", name: "SearchOrderConfig", value: 1 },

        // 3. MMCSS Baseline
        RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile", name: "SystemResponsiveness", value: 20 },
        RegString { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "Scheduling Category", value: "High" },
        RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile\Tasks\Games", name: "Priority", value: 6 },

        // 4. GPU Overrides & IFEO Priority Overrides
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", name: "TdrDelay" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\csrss.exe\PerfOptions", name: "CpuPriorityClass" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\csrss.exe\PerfOptions", name: "IoPriority" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\BstkSVC.exe\PerfOptions", name: "CpuPriorityClass" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\HD-Player.exe\PerfOptions", name: "CpuPriorityClass" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\HD-Player.exe\PerfOptions", name: "IoPriority" },

        // 5. Services & Tracked Scheduled Tasks
        ServiceStart { name: "SysMain", start: 2, stop_now: false },
        CommandPair {
            program: "sc",
            apply_args: vec!["start", "SysMain"],
            revert_args: vec!["stop", "SysMain"],
        },
        ScheduledTaskState { path: r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticDataCollector", enabled: true },
        ScheduledTaskState { path: r"\Microsoft\Windows\DiskDiagnostic\Microsoft-Windows-DiskDiagnosticResolver", enabled: true },
        ScheduledTaskState { path: r"\Microsoft\Windows\Application Experience\Microsoft Compatibility Appraiser", enabled: true },
        ScheduledTaskState { path: r"\Microsoft\Windows\Customer Experience Improvement Program\Consolidator", enabled: true },

        // 6. Network Overrides (Windows 7, 10 & 11 compatible)
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "Tcp1323Opts" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "TcpTimedWaitDelay" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "MultihopSets" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "DisableTaskOffload" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "SackOpts" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "EnableTCPA" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "EnableDca" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters", name: "IPEnableRouter" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\AFD\Parameters", name: "DisableRawSecurity" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\AFD\Parameters", name: "DynamicSendBufferDisable" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\AFD\Parameters", name: "NonBlockingSendSpecialBuffering" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\AFD\Parameters", name: "IgnorePushBitOnReceives" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\AFD\Parameters", name: "DoNotHoldNicBuffers" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\MSMQ\Parameters", name: "TCPNoDelay" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\Psched", name: "NonBestEffortLimit" },
        RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\Psched", name: "TimerResolution" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "IRPStackSize" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "autodisconnect" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "Size" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "SizReqBuf" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "RequireSecuritySignature" },
        RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\LanmanServer\Parameters", name: "EnableSecuritySignature" },
        PowerShellPair {
            apply_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces' -ErrorAction SilentlyContinue | ForEach-Object { Remove-ItemProperty -Path $_.PSPath -Name 'TCPNoDelay','TcpAckFrequency','TcpDelAckTicks' -ErrorAction SilentlyContinue }; if (Get-Command Enable-NetAdapterRsc -ErrorAction SilentlyContinue) { Enable-NetAdapterRsc -Name '*' -ErrorAction SilentlyContinue }; if (Get-Command Enable-NetAdapterBinding -ErrorAction SilentlyContinue) { Enable-NetAdapterBinding -Name '*' -ComponentID ms_tcpip6 -ErrorAction SilentlyContinue }; if (Get-Command Get-NetAdapter -ErrorAction SilentlyContinue) { Get-NetAdapter -Physical -ErrorAction SilentlyContinue | ForEach-Object { Reset-NetAdapterAdvancedProperty -Name $_.Name -DisplayName '*' -ErrorAction SilentlyContinue } }"#,
            revert_script: r#"Write-Output 'Restore individual NIC settings via snapshot'"#,
            note: "Restore stock TCP interfaces, RSC, IPv6, and NIC advanced properties",
        },
        CommandPair {
            program: "netsh",
            apply_args: vec!["int", "tcp", "set", "global", "autotuninglevel=normal", "ecncapability=default", "timestamps=default"],
            revert_args: vec!["int", "tcp", "show", "global"],
        },
    ];

    // Windows 8/10/11-specific stock defaults (skipped cleanly on Windows 7)
    if !caps.is_win7_or_8() {
        actions.extend([
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", name: "HiberbootEnabled", value: 1 },
            PowerShellPair {
                apply_script: r#"if (Get-Command Enable-MMAgent -ErrorAction SilentlyContinue) { Enable-MMAgent -MemoryCompression -ErrorAction SilentlyContinue }"#,
                revert_script: r#"if (Get-Command Disable-MMAgent -ErrorAction SilentlyContinue) { Disable-MMAgent -MemoryCompression -ErrorAction SilentlyContinue }"#,
                note: "Restore Windows Memory Compression",
            },
            RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\GameDVR", name: "AllowGameDVR" },
            RegDword { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_Enabled", value: 1 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\GameDVR", name: "AppCaptureEnabled", value: 1 },
            RegDeleteVal { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_FSEBehaviorMode" },
            RegDeleteVal { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_HonorUserFSEBehaviorMode" },
            RegDeleteVal { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_DXGIHonorFSEWindowsCompatible" },
            RegDeleteVal { hive: Hkcu, path: r"System\GameConfigStore", name: "GameDVR_EFSEFeatureFlags" },
            RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\AppPrivacy", name: "LetAppsRunInBackground" },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications", name: "GlobalUserDisabled", value: 0 },
            RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\CloudContent", name: "DisableWindowsConsumerFeatures" },
            RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\DeliveryOptimization", name: "DODownloadMode" },
            RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\DeviceGuard", name: "EnableVirtualizationBasedSecurity" },
            RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\DeviceGuard\Scenarios\HypervisorEnforcedCodeIntegrity", name: "Enabled" },
            RegDeleteVal { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", name: "HwSchMode" },
            RegDeleteVal { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\Dwm", name: "OverlayTestMode" },
            ServiceStart { name: "DiagTrack", start: 2, stop_now: false },
            CommandPair {
                program: "sc",
                apply_args: vec!["start", "DiagTrack"],
                revert_args: vec!["stop", "DiagTrack"],
            },
        ]);
    }

    actions
}

pub fn reset_windows_to_stock_defaults(
    caps: &SystemCapabilities,
    store: &SnapshotStore,
    dry_run: bool,
) -> Result<TweakResult, String> {
    let def = reset_def();
    let actions = build_windows_stock_reset_actions_for_os(caps);
    let (snap, res) = apply_actions(&def, &actions, caps, dry_run)?;
    store.save_snapshot(&snap)?;
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_stock_reset_actions_and_dry_run_work() {
        let actions_w10 = build_windows_stock_reset_actions();
        let actions_w7 = build_windows_stock_reset_actions_for_os(&SystemCapabilities {
            windows_build: 7601,
            is_win10_or_less: true,
            ..Default::default()
        });
        assert!(actions_w10.len() > actions_w7.len());
        assert!(actions_w7.len() >= 40);

        let tmp = std::env::temp_dir().join(format!("hone_rs_reset_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());

        let caps = SystemCapabilities {
            is_admin: true,
            windows_build: 19045,
            is_win11: false,
            is_win10_or_less: true,
            has_nvidia: true,
            has_amd: false,
            has_intel_gpu: true,
            has_hdd: false,
            gpu_names: vec![],
            os_display: "Windows 10".into(),
            ..Default::default()
        };

        let res = reset_windows_to_stock_defaults(&caps, &store, true).unwrap();
        assert!(res.dry_run);
        assert!(store.load_snapshot(WINDOWS_RESET_ID).is_some());
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
