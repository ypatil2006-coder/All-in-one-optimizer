use super::executor::OpAction;
use crate::snapshot::RegHive;

pub fn actions(id: &str) -> Option<Vec<OpAction>> {
    use OpAction::*;
    use RegHive::*;

    let list = match id {
        // Set Visual Effects For performance
        "wjk2yias" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects", name: "VisualFXSetting", value: 2 },
            RegString { hive: Hkcu, path: r"Control Panel\Desktop\WindowMetrics", name: "MinAnimate", value: "0" },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "TaskbarAnimations", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "ListviewAlphaSelect", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\DWM", name: "EnableAeroPeek", value: 0 },
        ],
        // Optimize Context Menu
        "3t0h7gxy" => vec![
            RegString { hive: Hkcr, path: r"*\shell\TakeOwnership", name: "", value: "Take Ownership" },
            RegString { hive: Hkcr, path: r"*\shell\TakeOwnership", name: "NoWorkingDirectory", value: "" },
            RegString { hive: Hkcr, path: r"*\shell\TakeOwnership\command", name: "", value: r#"cmd.exe /c takeown /f "%1" && icacls "%1" /grant administrators:F"# },
            RegString { hive: Hkcr, path: r"Directory\shell\TakeOwnership", name: "", value: "Take Ownership" },
            RegString { hive: Hkcr, path: r"Directory\shell\TakeOwnership", name: "NoWorkingDirectory", value: "" },
            RegString { hive: Hkcr, path: r"Directory\shell\TakeOwnership\command", name: "", value: r#"cmd.exe /c takeown /f "%1" /r /d y && icacls "%1" /grant administrators:F /t"# },
        ],
        // Disable Fax And Print
        "HpV3uIvW" => vec![
            ServiceStart { name: "Spooler", start: 4, stop_now: true },
            ServiceStart { name: "Fax", start: 4, stop_now: true },
        ],
        // Disable "- Shortcut" suffix when creating shortcuts
        "A1y48HXQ" => vec![
            RegBinary { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer", name: "link", value: &[0, 0, 0, 0] },
        ],
        // Disable Action Center
        "cgcg315u" => vec![
            RegDword { hive: Hkcu, path: r"Software\Policies\Microsoft\Windows\Explorer", name: "DisableNotificationCenter", value: 1 },
        ],
        // Disable Boot Logo
        "vbz0p0ii" => vec![
            BcdEditSet { key: "quietboot", value: "Yes" },
        ],
        // Disable Boot Menu Timeout
        "DQ1beeJb" => vec![
            BcdEditSet { key: "timeout", value: "0" },
        ],
        // Disable Browser Updates
        "vxlrldeq" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Google\Update", name: "AutoUpdateCheckPeriodMinutes", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Google\Update", name: "UpdateDefault", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\EdgeUpdate", name: "AutoUpdateCheckPeriodMinutes", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\EdgeUpdate", name: "UpdateDefault", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Mozilla\Firefox", name: "DisableAppUpdate", value: 1 },
        ],
        // Disable Ease Of Access Settings
        "eeonbkv7" => vec![
            RegString { hive: Hkcu, path: r"Control Panel\Accessibility\StickyKeys", name: "Flags", value: "506" },
            RegString { hive: Hkcu, path: r"Control Panel\Accessibility\Keyboard Response", name: "Flags", value: "122" },
            RegString { hive: Hkcu, path: r"Control Panel\Accessibility\ToggleKeys", name: "Flags", value: "58" },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Narrator\NoRoam", name: "WinEnterLaunchEnabled", value: 0 },
        ],
        // Disable HomeGroup
        "VAipoxBx" => vec![
            ServiceStart { name: "HomeGroupListener", start: 4, stop_now: true },
            ServiceStart { name: "HomeGroupProvider", start: 4, stop_now: true },
        ],
        // Disable Live Tiles
        "bhixaibk" => vec![
            RegDword { hive: Hkcu, path: r"Software\Policies\Microsoft\Windows\CurrentVersion\PushNotifications", name: "NoTileApplicationNotification", value: 1 },
        ],
        // Disable Lock Power Option
        "gx5vkld5" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\FlyoutMenuSettings", name: "ShowLockOption", value: 0 },
        ],
        // Disable Lock Screen
        "uxMCjeFx" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\Personalization", name: "NoLockScreen", value: 1 },
        ],
        // Disable Lock Screen Blur
        "nrflzg6z" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\System", name: "DisableAcrylicBackgroundOnLogon", value: 1 },
        ],
        // Disable My People
        "up9wiW80" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced\People", name: "PeopleBand", value: 0 },
        ],
        // Disable Notifications
        "r01odzd9" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\PushNotifications", name: "ToastEnabled", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Policies\Microsoft\Windows\Explorer", name: "DisableNotificationCenter", value: 1 },
        ],
        // Disable Sticky Keys
        "4CK4ySOv" => vec![
            RegString { hive: Hkcu, path: r"Control Panel\Accessibility\StickyKeys", name: "Flags", value: "506" },
            RegString { hive: Hkcu, path: r"Control Panel\Accessibility\ToggleKeys", name: "Flags", value: "58" },
            RegString { hive: Hkcu, path: r"Control Panel\Accessibility\Keyboard Response", name: "Flags", value: "122" },
        ],
        // Disable Storage Sense
        "co7irvci" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\StorageSense\Parameters\StoragePolicy", name: "01", value: 0 },
        ],
        // Disable Touch Settings
        "kHfXNuV9" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Wisp\Touch", name: "TouchGate", value: 0 },
            ServiceStart { name: "TabletInputService", start: 4, stop_now: true },
        ],
        // Disable Transparency
        "smwe5jff" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", name: "EnableTransparency", value: 0 },
        ],
        // Disable Windows Focus Assist
        "1uqq6b4x" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\CloudStore\Store\Cache\DefaultAccount\$$windows.data.notifications.quiethourssettings\Current", name: "QuietHoursProfile", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\QuietHours", name: "Enable", value: 0 },
        ],
        // Disable Windows Insider
        "eW9ePZyc" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Policies\Microsoft\Windows\PreviewBuilds", name: "AllowBuildPreview", value: 0 },
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\WindowsSelfHost\Applicability", name: "EnablePreviewBuilds", value: 0 },
        ],
        // Disable Windows Mobility Center
        "hac9fl1v" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Policies\MobilityCenter", name: "NoMobilityCenter", value: 1 },
        ],
        // Enable Classic Right Click Menu On Windows 11
        "tRKUtRGu" => vec![
            RegString { hive: Hkcu, path: r"Software\Classes\CLSID\{86ca1aa0-34aa-4e8b-a509-50c905bae2a2}\InprocServer32", name: "", value: "" },
        ],
        // Enable Explorer Compact Mode
        "e2BzuKOD" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "UseCompactMode", value: 1 },
        ],
        // Enable Old NVIDIA Sharpening
        "r4mf7nte" => vec![
            RegDword { hive: Hklm, path: r"SYSTEM\CurrentControlSet\Services\nvlddmkm\FTS", name: "EnableGR535", value: 0 },
        ],
        // Enable Old Volume Flyout
        "ddfmnd4x" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\MTCUVC", name: "EnableMtcUvc", value: 0 },
        ],
        // Increase Taskbar Transparency
        "ijn0qyv9" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\Advanced", name: "UseOLEDTaskbarTransparency", value: 1 },
        ],
        // Optimize JPEG Wallpaper Quality
        "bAK0k9Cd" => vec![
            RegDword { hive: Hkcu, path: r"Control Panel\Desktop", name: "JPEGImportQuality", value: 100 },
        ],
        // Restore Legacy Boot Menu
        "9s7QXRMh" => vec![
            BcdEditSet { key: "bootmenupolicy", value: "Legacy" },
        ],
        // Show All Taskbar Tray Icons
        "4lbijo1s" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer", name: "EnableAutoTray", value: 0 },
        ],
        // Show PC Boot Information
        "eSdLihZR" => vec![
            RegDword { hive: Hklm, path: r"SOFTWARE\Microsoft\Windows\CurrentVersion\Policies\System", name: "VerboseStatus", value: 1 },
        ],
        // Use Windows 10 classic Alt-Tab menu
        "mi3edaf9" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Explorer", name: "AltTabSettings", value: 1 },
        ],
        // Lock Theme & Icons
        "X3M8P5kQ" => vec![
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Themes", name: "ThemeChangesMousePointers", value: 0 },
            RegDword { hive: Hkcu, path: r"Software\Microsoft\Windows\CurrentVersion\Themes", name: "ThemeChangesDesktopIcons", value: 0 },
        ],
        _ => return None,
    };
    Some(list)
}
