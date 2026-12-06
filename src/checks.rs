use crate::model::SystemCapabilities;
use std::ffi::c_void;
use std::os::windows::process::CommandExt;
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

pub const CREATE_NO_WINDOW: u32 = 0x08000000;

#[link(name = "kernel32")]
extern "system" {
    fn GetCurrentProcess() -> *mut c_void;
    fn CloseHandle(h_object: *mut c_void) -> i32;
    fn AttachConsole(dw_process_id: u32) -> i32;
    fn GlobalMemoryStatusEx(lp_buffer: *mut MemoryStatusEx) -> i32;
}

#[repr(C)]
struct MemoryStatusEx {
    dw_length: u32,
    dw_memory_load: u32,
    ull_total_phys: u64,
    ull_avail_phys: u64,
    ull_total_page_file: u64,
    ull_avail_page_file: u64,
    ull_total_virtual: u64,
    ull_avail_virtual: u64,
    ull_avail_extended_virtual: u64,
}

pub fn live_memory_usage() -> (u32, f32, f32) {
    let mut mem = MemoryStatusEx {
        dw_length: std::mem::size_of::<MemoryStatusEx>() as u32,
        dw_memory_load: 0,
        ull_total_phys: 0,
        ull_avail_phys: 0,
        ull_total_page_file: 0,
        ull_avail_page_file: 0,
        ull_total_virtual: 0,
        ull_avail_virtual: 0,
        ull_avail_extended_virtual: 0,
    };
    let ok = unsafe { GlobalMemoryStatusEx(&mut mem) };
    if ok == 0 || mem.ull_total_phys == 0 {
        return (0, 0.0, 0.0);
    }
    let total_gb = mem.ull_total_phys as f32 / (1024.0 * 1024.0 * 1024.0);
    let avail_gb = mem.ull_avail_phys as f32 / (1024.0 * 1024.0 * 1024.0);
    let used_gb = (total_gb - avail_gb).max(0.0);
    (mem.dw_memory_load, used_gb, total_gb)
}

#[link(name = "advapi32")]
extern "system" {
    fn OpenProcessToken(
        process_handle: *mut c_void,
        desired_access: u32,
        token_handle: *mut *mut c_void,
    ) -> i32;
    fn GetTokenInformation(
        token_handle: *mut c_void,
        token_information_class: u32,
        token_information: *mut c_void,
        token_information_length: u32,
        return_length: *mut u32,
    ) -> i32;
}

#[link(name = "shell32")]
extern "system" {
    fn ShellExecuteW(
        hwnd: *mut c_void,
        lp_operation: *const u16,
        lp_file: *const u16,
        lp_parameters: *const u16,
        lp_directory: *const u16,
        n_show_cmd: i32,
    ) -> isize;
}

pub fn is_elevated() -> bool {
    const TOKEN_QUERY: u32 = 0x0008;
    const TOKEN_ELEVATION: u32 = 20;

    #[repr(C)]
    struct TokenElevation {
        token_is_elevated: u32,
    }

    unsafe {
        let mut token: *mut c_void = std::ptr::null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elevation = TokenElevation {
            token_is_elevated: 0,
        };
        let mut ret_len: u32 = 0;
        let ok = GetTokenInformation(
            token,
            TOKEN_ELEVATION,
            &mut elevation as *mut _ as *mut c_void,
            std::mem::size_of::<TokenElevation>() as u32,
            &mut ret_len,
        );
        CloseHandle(token);
        ok != 0 && elevation.token_is_elevated != 0
    }
}

pub fn attach_parent_console() {
    const ATTACH_PARENT_PROCESS: u32 = 0xFFFF_FFFF;
    unsafe {
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

pub fn relaunch_as_admin() -> Result<(), String> {
    relaunch_as_admin_with_args(&[])
}

pub fn relaunch_as_admin_with_args(extra_args: &[String]) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let exe_w: Vec<u16> = exe.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect();
    let op_w: Vec<u16> = "runas".encode_utf16().chain(Some(0)).collect();

    let joined_args = format_windows_args(extra_args);
    let args_w: Vec<u16> = joined_args.encode_utf16().chain(Some(0)).collect();
    let params_ptr = if joined_args.is_empty() {
        std::ptr::null()
    } else {
        args_w.as_ptr()
    };

    let res = unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op_w.as_ptr(),
            exe_w.as_ptr(),
            params_ptr,
            std::ptr::null(),
            1,
        )
    };
    if res > 32 {
        std::process::exit(0);
    } else {
        Err(format!("UAC elevation cancelled or failed (code {})", res))
    }
}

fn format_windows_args(args: &[String]) -> String {
    args.iter()
        .map(|a| {
            if a.contains(' ') || a.contains('"') || a.is_empty() {
                format!("\"{}\"", a.replace('"', "\\\""))
            } else {
                a.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn detect_capabilities() -> SystemCapabilities {
    let is_admin = is_elevated();
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

    let (windows_build, os_display) = match hklm.open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion") {
        Ok(cv) => {
            let build_str: String = cv.get_value("CurrentBuildNumber").unwrap_or_default();
            let build: u32 = build_str.trim().parse().unwrap_or(0);
            let product: String = cv.get_value("ProductName").unwrap_or_else(|_| "Windows".into());
            let ver: String = cv.get_value("DisplayVersion").unwrap_or_default();
            let normalized_product = if build >= 22000 && product.contains("Windows 10") {
                product.replace("Windows 10", "Windows 11")
            } else {
                product
            };
            let display = if ver.is_empty() {
                format!("{normalized_product} (Build {build})")
            } else {
                format!("{normalized_product} {ver} (Build {build})")
            };
            (build, display)
        }
        Err(_) => (0, "Windows (Unknown Build)".into()),
    };

    let is_win11 = windows_build >= 22000;
    let is_win10_or_less = windows_build > 0 && windows_build < 22000;

    let mut gpu_names = Vec::new();
    let mut has_nvidia = false;
    let mut has_amd = false;
    let mut has_intel_gpu = false;

    if let Ok(disp_class) = hklm.open_subkey(r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}") {
        for sub_name in disp_class.enum_keys().flatten() {
            if sub_name.chars().all(|c| c.is_ascii_digit()) {
                if let Ok(sub) = disp_class.open_subkey(&sub_name) {
                    let desc: String = sub.get_value("DriverDesc").unwrap_or_default();
                    let prov: String = sub.get_value("ProviderName").unwrap_or_default();
                    let combined = format!("{desc} {prov}").to_lowercase();
                    if !desc.trim().is_empty() && !gpu_names.contains(&desc) {
                        gpu_names.push(desc.clone());
                    }
                    if combined.contains("nvidia") {
                        has_nvidia = true;
                    }
                    if combined.contains("amd") || combined.contains("radeon") || combined.contains("ati technologies") {
                        has_amd = true;
                    }
                    if combined.contains("intel") {
                        has_intel_gpu = true;
                    }
                }
            }
        }
    }

    let has_hdd = Command::new("powershell")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "if (Get-Command Get-PhysicalDisk -ErrorAction SilentlyContinue) { (Get-PhysicalDisk -ErrorAction SilentlyContinue | Where-Object { $_.MediaType -eq 'HDD' }).Count -gt 0 } else { (Get-WmiObject Win32_DiskDrive -ErrorAction SilentlyContinue | Where-Object { $_.MediaType -match 'Fixed hard disk' -and $_.Model -notmatch 'SSD|NVMe' }).Count -gt 0 }",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().eq_ignore_ascii_case("True"))
        .unwrap_or(false);

    let cpu_name: String = hklm
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .ok()
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString").ok())
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_else(|| "Unknown Processor".into());

    let (_, _, ram_total_gb) = live_memory_usage();

    SystemCapabilities {
        is_admin,
        windows_build,
        is_win11,
        is_win10_or_less,
        has_nvidia,
        has_amd,
        has_intel_gpu,
        has_hdd,
        gpu_names,
        os_display,
        cpu_name,
        ram_total_gb,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_capabilities_reads_live_windows_info() {
        let _ = is_elevated();
        let caps = detect_capabilities();
        assert!(caps.windows_build > 10000, "Expected valid Windows build, got {}", caps.windows_build);
        assert!(!caps.os_display.is_empty());
        assert!(!caps.cpu_name.is_empty());
        assert!(caps.ram_total_gb > 0.5);
        assert_ne!(caps.is_win11, caps.is_win10_or_less);
        let (pct, used, total) = live_memory_usage();
        assert!(pct <= 100 && total > 0.5 && used <= total + 0.1);
    }
}
