use crate::model::AppState;
use chrono::Utc;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use winreg::enums::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegHive {
    Hkcu,
    Hklm,
    Hkcr,
    Hku,
}

impl RegHive {
    pub fn predef(self) -> winreg::HKEY {
        match self {
            RegHive::Hkcu => HKEY_CURRENT_USER,
            RegHive::Hklm => HKEY_LOCAL_MACHINE,
            RegHive::Hkcr => HKEY_CLASSES_ROOT,
            RegHive::Hku => HKEY_USERS,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RegValueData {
    Absent,
    Dword(u32),
    Qword(u64),
    String(String),
    ExpandString(String),
    Binary(Vec<u8>),
    MultiString(Vec<String>),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ActionSnapshot {
    Registry {
        hive: RegHive,
        path: String,
        name: String,
        previous: RegValueData,
        key_existed: bool,
    },
    Service {
        name: String,
        previous_start: Option<u32>,
    },
    ScheduledTask {
        path: String,
        previously_enabled: Option<bool>,
    },
    PowerPlan {
        previous_guid: Option<String>,
        created_guid: Option<String>,
    },
    BcdEdit {
        key: String,
        previous_value: Option<String>,
    },
    Hibernation {
        previously_enabled: Option<bool>,
    },
    HostsFile {
        marker: String,
        previous_content: Option<String>,
    },
    RevertCommand {
        program: String,
        args: Vec<String>,
    },
    Note {
        detail: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationSnapshot {
    pub optimization_id: String,
    pub optimization_name: String,
    pub applied_at: String,
    pub actions: Vec<ActionSnapshot>,
}

pub struct SnapshotStore {
    base_dir: PathBuf,
}

impl SnapshotStore {
    pub fn with_dir(base_dir: PathBuf) -> Self {
        let _ = fs::create_dir_all(base_dir.join("snapshots"));
        let _ = fs::create_dir_all(base_dir.join("backups"));
        Self { base_dir }
    }

    pub fn new() -> Self {
        let base_dir = ProjectDirs::from("gg", "hone-rs", "HoneRS")
            .map(|p| p.data_local_dir().to_path_buf())
            .unwrap_or_else(|| {
                let appdata = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
                PathBuf::from(appdata).join("HoneRS")
            });
        Self::with_dir(base_dir)
    }

    pub fn data_dir(&self) -> &PathBuf {
        &self.base_dir
    }

    pub fn load_state(&self) -> AppState {
        let path = self.base_dir.join("state.json");
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save_state(&self, state: &AppState) -> Result<(), String> {
        let path = self.base_dir.join("state.json");
        let data = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())
    }

    pub fn save_snapshot(&self, snap: &OptimizationSnapshot) -> Result<(), String> {
        let path = self
            .base_dir
            .join("snapshots")
            .join(format!("{}.json", snap.optimization_id));
        let data = serde_json::to_string_pretty(snap).map_err(|e| e.to_string())?;
        fs::write(path, data).map_err(|e| e.to_string())
    }

    pub fn load_snapshot(&self, opt_id: &str) -> Option<OptimizationSnapshot> {
        let path = self
            .base_dir
            .join("snapshots")
            .join(format!("{opt_id}.json"));
        fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn remove_snapshot(&self, opt_id: &str) {
        let path = self
            .base_dir
            .join("snapshots")
            .join(format!("{opt_id}.json"));
        let _ = fs::remove_file(path);
    }

    pub fn list_snapshots(&self) -> Vec<OptimizationSnapshot> {
        let mut out = Vec::new();
        if let Ok(rd) = fs::read_dir(self.base_dir.join("snapshots")) {
            for entry in rd.flatten() {
                if entry.path().extension().and_then(|e| e.to_str()) == Some("json") {
                    if let Ok(txt) = fs::read_to_string(entry.path()) {
                        if let Ok(snap) = serde_json::from_str::<OptimizationSnapshot>(&txt) {
                            out.push(snap);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| b.applied_at.cmp(&a.applied_at));
        out
    }

    pub fn export_full_backup(&self, state: &AppState) -> Result<PathBuf, String> {
        #[derive(Serialize)]
        struct FullBackup<'a> {
            exported_at: String,
            state: &'a AppState,
            snapshots: Vec<OptimizationSnapshot>,
        }
        let ts = Utc::now().format("%Y%m%d_%H%M%S").to_string();
        let path = self.base_dir.join("backups").join(format!("hone_backup_{ts}.json"));
        let bundle = FullBackup {
            exported_at: Utc::now().to_rfc3339(),
            state,
            snapshots: self.list_snapshots(),
        };
        let json = serde_json::to_string_pretty(&bundle).map_err(|e| e.to_string())?;
        fs::write(&path, json).map_err(|e| e.to_string())?;
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::UserPreset;

    #[test]
    fn snapshot_store_state_snapshot_and_backup_roundtrip() {
        let tmp = std::env::temp_dir().join(format!("hone_rs_snap_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        let store = SnapshotStore::with_dir(tmp.clone());

        let mut state = store.load_state();
        assert!(state.applied_ids.is_empty());
        state.applied_ids.insert("wjk2yias".into());
        state.dry_run_mode = true;
        state.saved_presets.push(UserPreset {
            name: "Gaming".into(),
            optimization_ids: vec!["wjk2yias".into()],
            created_at: "2026-12-05T00:00:00Z".into(),
        });
        store.save_state(&state).unwrap();

        let reloaded = store.load_state();
        assert!(reloaded.applied_ids.contains("wjk2yias"));
        assert!(reloaded.dry_run_mode);
        assert_eq!(reloaded.saved_presets.len(), 1);

        let snap = OptimizationSnapshot {
            optimization_id: "wjk2yias".into(),
            optimization_name: "Set Visual Effects For performance".into(),
            applied_at: "2026-12-05T00:00:00Z".into(),
            actions: vec![ActionSnapshot::Registry {
                hive: RegHive::Hkcu,
                path: r"Software\Test".into(),
                name: "Val".into(),
                previous: RegValueData::Dword(1),
                key_existed: true,
            }],
        };
        store.save_snapshot(&snap).unwrap();
        assert!(store.load_snapshot("wjk2yias").is_some());
        assert_eq!(store.list_snapshots().len(), 1);

        let backup_path = store.export_full_backup(&reloaded).unwrap();
        assert!(backup_path.exists());

        store.remove_snapshot("wjk2yias");
        assert!(store.load_snapshot("wjk2yias").is_none());
        assert!(store.list_snapshots().is_empty());

        let _ = fs::remove_dir_all(&tmp);
    }
}
