use super::executor::OpAction;
use crate::snapshot::RegHive;

pub fn actions(id: &str) -> Option<Vec<OpAction>> {
    use OpAction::*;
    use RegHive::*;

    let list = match id {
        // Disable Windows Power Throttling
        "pwr_throt01" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", name: "PowerThrottlingOff", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power", name: "EnergyEstimationEnabled", value: 0 },
        ],
        // Disable Thermal Throttling & Enable Active Cooling
        "thm_throt01" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling", name: "PowerThrottlingOff", value: 1 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power\PowerSettings\54533251-82be-4824-96c1-47b60b740d00\94D3A615-A899-4AC5-AE2B-E4D8F634367F", name: "Attributes", value: 2 },
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0000", name: "PP_ThermalAutoThrottlingEnable", value: 0 },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "SYSCOOLPOL", "1"],
                revert_args: vec!["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "SYSCOOLPOL", "1"],
            },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETDCVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "SYSCOOLPOL", "1"],
                revert_args: vec!["/SETDCVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "SYSCOOLPOL", "0"],
            },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETACTIVE", "SCHEME_CURRENT"],
                revert_args: vec!["/SETACTIVE", "SCHEME_CURRENT"],
            },
        ],
        // Disable CPU Core Parking
        "cpu_park01" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power\PowerSettings\54533251-82be-4824-96c1-47b60b740d00\0cc5b647-c1df-4637-891a-dec35c318583", name: "Attributes", value: 0 },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "CPMINCORES", "100"],
                revert_args: vec!["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "CPMINCORES", "10"],
            },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETDCVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "CPMINCORES", "100"],
                revert_args: vec!["/SETDCVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "CPMINCORES", "5"],
            },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETACTIVE", "SCHEME_CURRENT"],
                revert_args: vec!["/SETACTIVE", "SCHEME_CURRENT"],
            },
        ],
        // Set Processor Performance Boost to Aggressive
        "cpu_boost01" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Power\PowerSettings\54533251-82be-4824-96c1-47b60b740d00\be337238-0d82-4146-a960-4f3749d470c7", name: "Attributes", value: 2 },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "PERFBOOSTMODE", "2"],
                revert_args: vec!["/SETACVALUEINDEX", "SCHEME_CURRENT", "SUB_PROCESSOR", "PERFBOOSTMODE", "2"],
            },
            CommandPair {
                program: "powercfg",
                apply_args: vec!["/SETACTIVE", "SCHEME_CURRENT"],
                revert_args: vec!["/SETACTIVE", "SCHEME_CURRENT"],
            },
        ],
        // Disable Multiplane Overlay (MPO)
        "gpu_mpo001" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\Dwm", name: "OverlayTestMode", value: 5 },
        ],
        // Disable Windows Memory Compression
        "mem_comp01" => vec![
            PowerShellPair {
                apply_script: r#"if (Get-Command Disable-MMAgent -ErrorAction SilentlyContinue) { Disable-MMAgent -MemoryCompression -ErrorAction SilentlyContinue }"#,
                revert_script: r#"if (Get-Command Enable-MMAgent -ErrorAction SilentlyContinue) { Enable-MMAgent -MemoryCompression -ErrorAction SilentlyContinue }"#,
                note: "Windows Memory Compression",
            },
        ],
        // Optimize Timer Resolution & Disable Dynamic Tick
        "tmr_res001" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel", name: "GlobalTimerResolutionRequests", value: 1 },
            BcdEditSet { key: "useplatformtick", value: "Yes" },
            BcdEditSet { key: "disabledynamictick", value: "Yes" },
        ],
        // Disable Fast Startup
        "fst_strt01" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Control\Session Manager\Power", name: "HiberbootEnabled", value: 0 },
        ],
        // Disable Network Adapter Power Saving (EEE)
        "net_pwr001" => vec![
            PowerShellPair {
                apply_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d+$' } | ForEach-Object { $p = $_.PSPath; Set-ItemProperty -Path $p -Name 'PnPCapabilities' -Value 24 -Type DWord -ErrorAction SilentlyContinue; foreach ($k in @('*EEE','EEELinkAdvertisement','EnableGreenEthernet','PowerSavingMode','GigaLite')) { if ((Get-ItemProperty $p -Name $k -ErrorAction SilentlyContinue) -ne $null) { Set-ItemProperty -Path $p -Name $k -Value '0' -ErrorAction SilentlyContinue } } }"#,
                revert_script: r#"Get-ChildItem 'HKLM:\SYSTEM\CurrentControlSet\Control\Class\{4d36e972-e325-11ce-bfc1-08002be10318}' -ErrorAction SilentlyContinue | Where-Object { $_.PSChildName -match '^\d+$' } | ForEach-Object { Set-ItemProperty -Path $_.PSPath -Name 'PnPCapabilities' -Value 0 -Type DWord -ErrorAction SilentlyContinue }"#,
                note: "Network Adapter EEE & Power Saving",
            },
        ],
        _ => return None,
    };
    Some(list)
}
