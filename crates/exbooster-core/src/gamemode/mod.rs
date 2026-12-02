use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::fsutil::write_atomic;
use crate::os::{Action, OsContext, ProcInfo};
use crate::settings::Settings;
use crate::Result;

pub const BUILTIN_GAMES: &[&str] = &[
    "cs2.exe",
    "dota2.exe",
    "VALORANT-Win64-Shipping.exe",
    "League of Legends.exe",
    "FortniteClient-Win64-Shipping.exe",
    "r5apex.exe",
    "GTA5.exe",
    "TslGame.exe",
    "Overwatch.exe",
    "RocketLeague.exe",
    "cod.exe",
    "eldenring.exe",
    "cyberpunk2077.exe",
];

pub const PROTECTED_SUSPEND_EXES: &[&str] = &[
    "system",
    "idle",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "winlogon.exe",
    "services.exe",
    "lsass.exe",
    "svchost.exe",
    "dwm.exe",
    "explorer.exe",
    "audiodg.exe",
    "spoolsv.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
    "securityhealthsystray.exe",
    "vgc.exe",
    "vgtray.exe",
    "easyanticheat.exe",
    "easyanticheat_eos.exe",
    "beservice.exe",
    "bedaisy.sys",
    "faceitservice.exe",
    "steamservice.exe",
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuspendedProc {
    pub pid: u32,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameModeState {
    pub game: String,
    pub pid: u32,
    pub original_power: String,
    #[serde(default)]
    pub suspended: Vec<u32>,
    #[serde(default)]
    pub suspended_procs: Vec<SuspendedProc>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum GameEvent {
    Started { game: String, pid: u32 },
    Stopped { game: String, pid: u32 },
    PurgedStandby { avail_mb: u64 },
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameStateView {
    pub active: bool,
    pub game: Option<String>,
    pub pid: Option<u32>,
    pub suspended_count: usize,
}

pub fn default_state_path() -> PathBuf {
    std::env::var_os("ProgramData")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(r"C:\ProgramData"))
        .join("EXBooster")
        .join("gamemode.json")
}

fn is_game_exe(name: &str, settings: &Settings) -> bool {
    BUILTIN_GAMES.iter().any(|g| g.eq_ignore_ascii_case(name))
        || settings
            .game_exes
            .iter()
            .any(|g| g.eq_ignore_ascii_case(name))
}

pub fn is_protected_process(name: &str) -> bool {
    PROTECTED_SUSPEND_EXES
        .iter()
        .any(|p| p.eq_ignore_ascii_case(name))
        || crate::tweaks::startup::protected_process_reason(1, name, None).is_some()
}

fn is_suspend_exe(name: &str, settings: &Settings) -> bool {
    !is_protected_process(name)
        && settings
            .suspend_exes
            .iter()
            .any(|s| s.eq_ignore_ascii_case(name))
}

fn revert_state(os: &dyn OsContext, state: &GameModeState, state_path: &Path, verify_names: bool) {
    if !state.suspended_procs.is_empty() {
        if verify_names {
            let running = os.list_processes().unwrap_or_default();
            for sp in &state.suspended_procs {
                if running
                    .iter()
                    .any(|p| p.pid == sp.pid && p.name.eq_ignore_ascii_case(&sp.name))
                {
                    let _ = os.resume_process(sp.pid);
                }
            }
        } else {
            for sp in &state.suspended_procs {
                let _ = os.resume_process(sp.pid);
            }
        }
    } else {
        for &pid in &state.suspended {
            let _ = os.resume_process(pid);
        }
    }
    if !state.original_power.is_empty() {
        let _ = os.power_set_active(&state.original_power);
    }
    let _ = os.set_timer_resolution(None);
    let _ = fs::remove_file(state_path);
}

pub fn recover(os: &dyn OsContext, state_path: &Path) -> Result<()> {
    if !state_path.exists() {
        return Ok(());
    }
    let bytes = fs::read(state_path)?;
    if let Ok(state) = serde_json::from_slice::<GameModeState>(&bytes) {
        revert_state(os, &state, state_path, true);
    } else {
        let _ = fs::remove_file(state_path);
    }
    Ok(())
}

pub struct GameModeEngine {
    state_path: PathBuf,
    active: Option<GameModeState>,
    last_purge_unix: Option<u64>,
}

impl GameModeEngine {
    pub fn new(state_path: PathBuf) -> Self {
        Self {
            state_path,
            active: None,
            last_purge_unix: None,
        }
    }

    pub fn view(&self) -> GameStateView {
        match &self.active {
            Some(s) => GameStateView {
                active: true,
                game: Some(s.game.clone()),
                pid: Some(s.pid),
                suspended_count: s.suspended.len(),
            },
            None => GameStateView::default(),
        }
    }

    pub fn force_stop(&mut self, os: &dyn OsContext) {
        if let Some(state) = self.active.take() {
            revert_state(os, &state, &self.state_path, false);
        }
    }

    pub fn tick(
        &mut self,
        os: &dyn OsContext,
        settings: &Settings,
        now_unix: u64,
    ) -> Option<GameEvent> {
        let procs = os.list_processes().ok()?;
        let self_pid = std::process::id();

        if let Some(state) = self.active.clone() {
            let still_running = procs
                .iter()
                .any(|p| p.pid == state.pid && p.name.eq_ignore_ascii_case(&state.game));
            if !still_running {
                revert_state(os, &state, &self.state_path, false);
                self.active = None;
                return Some(GameEvent::Stopped {
                    game: state.game,
                    pid: state.pid,
                });
            }

            let avail = os.memory_available_mb();
            let cooldown_ok = self
                .last_purge_unix
                .is_none_or(|prev| now_unix.saturating_sub(prev) >= 60);
            if avail < settings.standby_threshold_mb && cooldown_ok {
                let _ = os.run_action(Action::PurgeStandby);
                self.last_purge_unix = Some(now_unix);
                return Some(GameEvent::PurgedStandby { avail_mb: avail });
            }
            return None;
        }

        let game_proc: &ProcInfo = procs.iter().find(|p| is_game_exe(&p.name, settings))?;
        let original_power = os.power_active().unwrap_or_default();

        let suspend_procs: Vec<SuspendedProc> = procs
            .iter()
            .filter(|p| {
                p.pid != game_proc.pid
                    && p.pid != self_pid
                    && !p.name.eq_ignore_ascii_case("exbooster.exe")
                    && !is_game_exe(&p.name, settings)
                    && is_suspend_exe(&p.name, settings)
            })
            .map(|p| SuspendedProc {
                pid: p.pid,
                name: p.name.clone(),
            })
            .collect();
        let suspend_pids: Vec<u32> = suspend_procs.iter().map(|p| p.pid).collect();

        let state = GameModeState {
            game: game_proc.name.clone(),
            pid: game_proc.pid,
            original_power,
            suspended: suspend_pids.clone(),
            suspended_procs: suspend_procs,
        };
        // Persist before mutating the OS; abort activation if state file cannot be saved.
        let Ok(bytes) = serde_json::to_vec_pretty(&state) else {
            return None;
        };
        if write_atomic(&self.state_path, &bytes).is_err() {
            return None;
        }

        if let Ok(schemes) = os.power_schemes() {
            if let Some(gaming) = schemes
                .iter()
                .find(|s| s.name.eq_ignore_ascii_case("EXBooster Gaming"))
            {
                let _ = os.power_set_active(&gaming.guid);
            }
        }
        let _ = os.set_timer_resolution(Some(settings.timer_resolution_100ns));
        for pid in suspend_pids {
            let _ = os.suspend_process(pid);
        }
        // Ignore access-denied errors when a game is protected by Anti-Cheat.
        let _ = os.set_priority_high(game_proc.pid);

        let evt = GameEvent::Started {
            game: game_proc.name.clone(),
            pid: game_proc.pid,
        };
        self.active = Some(state);
        Some(evt)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;
    use crate::hardware::RawHardware;
    use crate::os::mock::MockOsContext;
    use crate::os::OsContext;

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    struct TempFile(PathBuf);
    impl TempFile {
        fn new(name: &str) -> Self {
            let n = COUNTER.fetch_add(1, Ordering::Relaxed);
            let p = std::env::temp_dir().join(format!(
                "exb-gm-test-{}-{}-{}.json",
                std::process::id(),
                name,
                n
            ));
            let _ = fs::remove_file(&p);
            Self(p)
        }
    }
    impl Drop for TempFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn game_start_and_exit_restores_mock_state() {
        let tmp = TempFile::new("cycle");
        let os = MockOsContext::new(RawHardware::default());
        let gaming_guid = os
            .power_duplicate("381b4222-f694-41f0-9685-ff5bb260df2e", "EXBooster Gaming")
            .unwrap();
        let initial_power = os.power_active().unwrap();

        *os.processes.lock().unwrap() = vec![
            ProcInfo {
                pid: 100,
                name: "cs2.exe".into(),
            },
            ProcInfo {
                pid: 200,
                name: "chrome.exe".into(),
            },
        ];

        let settings = Settings {
            suspend_exes: vec!["chrome.exe".into()],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());

        let evt = engine.tick(&os, &settings, 1000);
        assert_eq!(
            evt,
            Some(GameEvent::Started {
                game: "cs2.exe".into(),
                pid: 100
            })
        );
        assert_eq!(os.power_active().unwrap(), gaming_guid);
        assert_eq!(*os.timer_resolution.lock().unwrap(), Some(5000));
        assert!(os.suspended_pids.lock().unwrap().contains(&200));
        assert!(os.high_priority_pids.lock().unwrap().contains(&100));
        assert!(tmp.0.exists());

        // Game exits
        *os.processes.lock().unwrap() = vec![ProcInfo {
            pid: 200,
            name: "chrome.exe".into(),
        }];
        let evt2 = engine.tick(&os, &settings, 1002);
        assert_eq!(
            evt2,
            Some(GameEvent::Stopped {
                game: "cs2.exe".into(),
                pid: 100
            })
        );
        assert_eq!(os.power_active().unwrap(), initial_power);
        assert_eq!(*os.timer_resolution.lock().unwrap(), None);
        assert!(os.suspended_pids.lock().unwrap().is_empty());
        assert!(!tmp.0.exists());
    }

    #[test]
    fn crash_recovery_reverts_persisted_state() {
        let tmp = TempFile::new("recover");
        let os = MockOsContext::new(RawHardware::default());
        let gaming_guid = os
            .power_duplicate("381b4222-f694-41f0-9685-ff5bb260df2e", "EXBooster Gaming")
            .unwrap();
        let initial_power = os.power_active().unwrap();

        *os.processes.lock().unwrap() = vec![
            ProcInfo {
                pid: 101,
                name: "dota2.exe".into(),
            },
            ProcInfo {
                pid: 202,
                name: "discord.exe".into(),
            },
        ];
        let settings = Settings {
            suspend_exes: vec!["discord.exe".into()],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());
        engine.tick(&os, &settings, 1000).unwrap();
        assert_eq!(os.power_active().unwrap(), gaming_guid);
        assert!(os.suspended_pids.lock().unwrap().contains(&202));

        // Simulate restart with fresh recover()
        recover(&os, &tmp.0).unwrap();
        assert_eq!(os.power_active().unwrap(), initial_power);
        assert_eq!(*os.timer_resolution.lock().unwrap(), None);
        assert!(os.suspended_pids.lock().unwrap().is_empty());
        assert!(!tmp.0.exists());
    }

    #[test]
    fn standby_purge_respects_60s_cooldown() {
        let tmp = TempFile::new("cooldown");
        let os = MockOsContext::new(RawHardware::default());
        os.avail_memory_mb.store(500, Ordering::SeqCst);
        *os.processes.lock().unwrap() = vec![ProcInfo {
            pid: 10,
            name: "cs2.exe".into(),
        }];
        let settings = Settings::default();
        let mut engine = GameModeEngine::new(tmp.0.clone());

        assert!(matches!(
            engine.tick(&os, &settings, 100),
            Some(GameEvent::Started { .. })
        ));
        assert!(matches!(
            engine.tick(&os, &settings, 102),
            Some(GameEvent::PurgedStandby { .. })
        ));
        // Within 60s -> no purge
        assert_eq!(engine.tick(&os, &settings, 150), None);
        // After 60s -> purge again
        assert!(matches!(
            engine.tick(&os, &settings, 165),
            Some(GameEvent::PurgedStandby { .. })
        ));
        assert_eq!(os.actions.lock().unwrap().len(), 2);
    }

    #[test]
    fn never_suspends_game_and_ignores_anticheat_priority_error() {
        let tmp = TempFile::new("ac-safe");
        let os = MockOsContext::new(RawHardware::default());
        os.fail_priority_pids.lock().unwrap().insert(55);
        *os.processes.lock().unwrap() = vec![
            ProcInfo {
                pid: 55,
                name: "VALORANT-Win64-Shipping.exe".into(),
            },
            ProcInfo {
                pid: 66,
                name: "EXBooster.exe".into(),
            },
        ];
        // Misconfigured suspend_exes contains the game and EXBooster itself!
        let settings = Settings {
            suspend_exes: vec![
                "VALORANT-Win64-Shipping.exe".into(),
                "EXBooster.exe".into(),
            ],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());

        let evt = engine.tick(&os, &settings, 10);
        assert_eq!(
            evt,
            Some(GameEvent::Started {
                game: "VALORANT-Win64-Shipping.exe".into(),
                pid: 55
            })
        );
        assert!(os.suspended_pids.lock().unwrap().is_empty());
        assert!(!os.high_priority_pids.lock().unwrap().contains(&55));
    }

    #[test]
    fn activate_aborts_if_state_file_cannot_be_written() {
        let tmp = TempFile::new("unwritable-dir");
        // Create a directory at state_path so write_atomic cannot create a file there.
        fs::create_dir_all(&tmp.0).unwrap();
        let os = MockOsContext::new(RawHardware::default());
        let _gaming_guid = os
            .power_duplicate("381b4222-f694-41f0-9685-ff5bb260df2e", "EXBooster Gaming")
            .unwrap();
        let initial_power = os.power_active().unwrap();
        *os.processes.lock().unwrap() = vec![
            ProcInfo {
                pid: 100,
                name: "cs2.exe".into(),
            },
            ProcInfo {
                pid: 200,
                name: "chrome.exe".into(),
            },
        ];
        let settings = Settings {
            suspend_exes: vec!["chrome.exe".into()],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());

        assert_eq!(engine.tick(&os, &settings, 1000), None);
        assert_eq!(os.power_active().unwrap(), initial_power);
        assert_eq!(*os.timer_resolution.lock().unwrap(), None);
        assert!(os.suspended_pids.lock().unwrap().is_empty());
        assert!(!engine.view().active);
        let _ = fs::remove_dir_all(&tmp.0);
    }

    #[test]
    fn protected_processes_are_never_suspended() {
        let tmp = TempFile::new("protected-procs");
        let os = MockOsContext::new(RawHardware::default());
        *os.processes.lock().unwrap() = vec![
            ProcInfo {
                pid: 10,
                name: "cs2.exe".into(),
            },
            ProcInfo {
                pid: 20,
                name: "svchost.exe".into(),
            },
            ProcInfo {
                pid: 21,
                name: "vgc.exe".into(),
            },
            ProcInfo {
                pid: 22,
                name: "MsMpEng.exe".into(),
            },
            ProcInfo {
                pid: 23,
                name: "dwm.exe".into(),
            },
        ];
        let settings = Settings {
            suspend_exes: vec![
                "svchost.exe".into(),
                "vgc.exe".into(),
                "MsMpEng.exe".into(),
                "dwm.exe".into(),
            ],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());
        assert!(matches!(
            engine.tick(&os, &settings, 100),
            Some(GameEvent::Started { .. })
        ));
        assert!(os.suspended_pids.lock().unwrap().is_empty());
    }

    #[test]
    fn recover_skips_reused_pid_with_different_name() {
        let tmp = TempFile::new("reused-pid");
        let os = MockOsContext::new(RawHardware::default());
        let _gaming_guid = os
            .power_duplicate("381b4222-f694-41f0-9685-ff5bb260df2e", "EXBooster Gaming")
            .unwrap();
        let initial_power = os.power_active().unwrap();
        *os.processes.lock().unwrap() = vec![
            ProcInfo {
                pid: 101,
                name: "dota2.exe".into(),
            },
            ProcInfo {
                pid: 202,
                name: "discord.exe".into(),
            },
        ];
        let settings = Settings {
            suspend_exes: vec!["discord.exe".into()],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());
        engine.tick(&os, &settings, 1000).unwrap();
        assert!(os.suspended_pids.lock().unwrap().contains(&202));

        // Simulate reboot / PID reuse where PID 202 now belongs to notepad.exe
        *os.processes.lock().unwrap() = vec![ProcInfo {
            pid: 202,
            name: "notepad.exe".into(),
        }];
        recover(&os, &tmp.0).unwrap();
        assert_eq!(os.power_active().unwrap(), initial_power);
        assert_eq!(*os.timer_resolution.lock().unwrap(), None);
        assert!(os.suspended_pids.lock().unwrap().contains(&202));
        assert!(!tmp.0.exists());
    }

    #[test]
    fn never_suspends_input_hooks_or_system_drivers_when_valorant_launches() {
        let tmp = TempFile::new("val-input");
        let os = MockOsContext::new(RawHardware::default());
        *os.processes.lock().unwrap() = vec![
            ProcInfo { pid: 100, name: "VALORANT-Win64-Shipping.exe".into() },
            ProcInfo { pid: 201, name: "UniKeyNT.exe".into() },
            ProcInfo { pid: 202, name: "GameInputRawInputProxy.exe".into() },
            ProcInfo { pid: 203, name: "FnHotkeyUtility.exe".into() },
            ProcInfo { pid: 204, name: "nvcontainer.exe".into() },
            ProcInfo { pid: 205, name: "WUDFHost.exe".into() },
            ProcInfo { pid: 206, name: "Memory Compression".into() },
            ProcInfo { pid: 207, name: "LsaIso.exe".into() },
            ProcInfo { pid: 300, name: "OneDrive.exe".into() },
        ];
        let settings = Settings {
            suspend_exes: vec![
                "UniKeyNT.exe".into(),
                "GameInputRawInputProxy.exe".into(),
                "FnHotkeyUtility.exe".into(),
                "nvcontainer.exe".into(),
                "WUDFHost.exe".into(),
                "Memory Compression".into(),
                "LsaIso.exe".into(),
                "OneDrive.exe".into(),
            ],
            ..Default::default()
        };
        let mut engine = GameModeEngine::new(tmp.0.clone());
        assert!(matches!(
            engine.tick(&os, &settings, 500),
            Some(GameEvent::Started { .. })
        ));
        let suspended = os.suspended_pids.lock().unwrap();
        assert_eq!(suspended.len(), 1);
        assert!(suspended.contains(&300));
    }
}
