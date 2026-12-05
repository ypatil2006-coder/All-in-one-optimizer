#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::ffi::c_void;
use std::fs;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use winreg::enums::*;
use winreg::RegKey;

const CREATE_NO_WINDOW: u32 = 0x08000000;
const PAYLOAD_EXE: &[u8] = include_bytes!("../../target/release/hone-rs.exe");
const UNINSTALL_REG_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Hone-RS";

#[link(name = "user32")]
extern "system" {
    fn MessageBoxW(
        hwnd: *mut c_void,
        lp_text: *const u16,
        lp_caption: *const u16,
        u_type: u32,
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

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

fn msg_box(title: &str, text: &str, flags: u32) -> i32 {
    let t = to_wide(text);
    let c = to_wide(title);
    unsafe { MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), flags) }
}

fn default_install_dir() -> PathBuf {
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(local_app).join("Programs").join("Hone-RS")
}

fn default_desktop_dir() -> PathBuf {
    let profile = std::env::var("USERPROFILE").unwrap_or_else(|_| ".".into());
    PathBuf::from(profile).join("Desktop")
}

fn default_start_menu_dir() -> PathBuf {
    let appdata = std::env::var("APPDATA").unwrap_or_else(|_| ".".into());
    PathBuf::from(appdata)
        .join("Microsoft")
        .join("Windows")
        .join("Start Menu")
        .join("Programs")
}

fn create_shortcut(lnk_path: &Path, target_exe: &Path, work_dir: &Path) -> Result<(), String> {
    if let Some(parent) = lnk_path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell; \
         $sc = $ws.CreateShortcut('{}'); \
         $sc.TargetPath = '{}'; \
         $sc.WorkingDirectory = '{}'; \
         $sc.Description = 'Hone-RS Windows PC Optimizer'; \
         $sc.Save()",
        lnk_path.to_string_lossy().replace('\'', "''"),
        target_exe.to_string_lossy().replace('\'', "''"),
        work_dir.to_string_lossy().replace('\'', "''"),
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("Failed creating shortcut: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

pub fn install_to(
    install_dir: &Path,
    desktop_dir: &Path,
    start_menu_dir: &Path,
    register_uninstall: bool,
) -> Result<PathBuf, String> {
    fs::create_dir_all(install_dir).map_err(|e| format!("Create install dir failed: {e}"))?;
    let exe_path = install_dir.join("hone-rs.exe");
    fs::write(&exe_path, PAYLOAD_EXE).map_err(|e| format!("Failed writing hone-rs.exe (close Hone-RS if currently open): {e}"))?;

    let uninstaller_path = install_dir.join("hone-rs-setup.exe");
    if let Ok(cur_exe) = std::env::current_exe() {
        if cur_exe != uninstaller_path {
            let _ = fs::copy(&cur_exe, &uninstaller_path);
        }
    }

    let desktop_lnk = desktop_dir.join("Hone-RS.lnk");
    create_shortcut(&desktop_lnk, &exe_path, install_dir)?;

    let start_lnk = start_menu_dir.join("Hone-RS.lnk");
    let _ = create_shortcut(&start_lnk, &exe_path, install_dir);

    if register_uninstall {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let (key, _) = hkcu
            .create_subkey(UNINSTALL_REG_PATH)
            .map_err(|e| format!("Registry uninstall entry failed: {e}"))?;
        let _ = key.set_value("DisplayName", &"Hone-RS (Windows PC Optimizer)");
        let _ = key.set_value("DisplayVersion", &"0.1.0");
        let _ = key.set_value("Publisher", &"ypatil2006-coder");
        let _ = key.set_value("InstallLocation", &install_dir.to_string_lossy().to_string());
        let _ = key.set_value("DisplayIcon", &exe_path.to_string_lossy().to_string());
        let _ = key.set_value(
            "UninstallString",
            &format!("\"{}\" --uninstall", uninstaller_path.to_string_lossy()),
        );
        let _ = key.set_value("NoModify", &1u32);
        let _ = key.set_value("NoRepair", &1u32);
    }

    Ok(exe_path)
}

pub fn uninstall_from(
    install_dir: &Path,
    desktop_dir: &Path,
    start_menu_dir: &Path,
    remove_reg: bool,
) {
    let _ = fs::remove_file(desktop_dir.join("Hone-RS.lnk"));
    let _ = fs::remove_file(start_menu_dir.join("Hone-RS.lnk"));
    let _ = fs::remove_file(install_dir.join("hone-rs.exe"));
    if remove_reg {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        let _ = hkcu.delete_subkey_all(UNINSTALL_REG_PATH);
    }
    let dir_str = install_dir.to_string_lossy().to_string();
    let _ = Command::new("cmd")
        .args(["/C", &format!("ping 127.0.0.1 -n 3 > nul & rmdir /S /Q \"{dir_str}\"")])
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
}

fn launch_installed_app(exe_path: &Path) {
    let exe_w = to_wide(&exe_path.to_string_lossy());
    let op_w = to_wide("open");
    let dir_w = to_wide(&exe_path.parent().unwrap_or(Path::new(".")).to_string_lossy());
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            op_w.as_ptr(),
            exe_w.as_ptr(),
            std::ptr::null(),
            dir_w.as_ptr(),
            1,
        );
    }
}

fn main() {
    const MB_OK: u32 = 0x0;
    const MB_YESNO: u32 = 0x4;
    const MB_ICONINFO: u32 = 0x40;
    const MB_ICONERROR: u32 = 0x10;
    const MB_ICONQUESTION: u32 = 0x20;
    const IDYES: i32 = 6;

    let args: Vec<String> = std::env::args().skip(1).collect();
    let silent = args.iter().any(|a| a == "--silent" || a == "/S");
    let uninstall = args.iter().any(|a| a == "--uninstall");

    let install_dir = default_install_dir();
    let desktop_dir = default_desktop_dir();
    let start_menu_dir = default_start_menu_dir();

    if uninstall {
        if !silent {
            let ans = msg_box(
                "Hone-RS Uninstaller",
                "Remove Hone-RS and its Desktop / Start Menu shortcuts?",
                MB_YESNO | MB_ICONQUESTION,
            );
            if ans != IDYES {
                return;
            }
        }
        uninstall_from(&install_dir, &desktop_dir, &start_menu_dir, true);
        if !silent {
            msg_box("Hone-RS Uninstaller", "Hone-RS has been uninstalled.", MB_OK | MB_ICONINFO);
        }
        return;
    }

    if !silent {
        let prompt = format!(
            "Install Hone-RS (Windows PC Optimizer) and add it to your Desktop?\n\n\
            Install location:\n{}\n\n\
            This will create a Desktop shortcut (Hone-RS.lnk), Start Menu entry, and launch Hone-RS as Administrator.",
            install_dir.display()
        );
        if msg_box("Hone-RS Setup", &prompt, MB_YESNO | MB_ICONQUESTION) != IDYES {
            return;
        }
    }

    match install_to(&install_dir, &desktop_dir, &start_menu_dir, true) {
        Ok(exe_path) => {
            launch_installed_app(&exe_path);
            if !silent {
                msg_box(
                    "Hone-RS Setup",
                    "Hone-RS has been installed to your Desktop and launched!",
                    MB_OK | MB_ICONINFO,
                );
            }
        }
        Err(err) => {
            if !silent {
                msg_box("Hone-RS Setup Error", &err, MB_OK | MB_ICONERROR);
            }
            std::process::exit(1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn installer_creates_exe_and_shortcuts_in_temp_sandbox() {
        let base = std::env::temp_dir().join(format!("hone_rs_setup_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let inst = base.join("Programs");
        let desk = base.join("Desktop");
        let start = base.join("StartMenu");
        fs::create_dir_all(&desk).unwrap();
        fs::create_dir_all(&start).unwrap();

        let exe_path = install_to(&inst, &desk, &start, false).unwrap();
        assert!(exe_path.exists());
        assert!(fs::metadata(&exe_path).unwrap().len() > 1_000_000);
        assert!(desk.join("Hone-RS.lnk").exists());
        assert!(start.join("Hone-RS.lnk").exists());

        let _ = fs::remove_file(desk.join("Hone-RS.lnk"));
        let _ = fs::remove_file(start.join("Hone-RS.lnk"));
        let _ = fs::remove_dir_all(&base);
    }
}
