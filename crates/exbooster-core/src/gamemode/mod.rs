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

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GameModeState {
    pub game: String,
    pub pid: u32,
    pub original_power: String,
    pub suspended: Vec<u32>,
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

fn is_suspend_exe(name: &str, settings: &Settings) -> bool {
    settings
        .suspend_exes
        .iter()
        .any(|s| s.eq_ignore_ascii_case(name))
}

fn revert_state(os: &dyn OsContext, state: &GameModeState, state_path: &Path) {
    for &pid in &state.suspended {
        let _ = os.resume_process(pid);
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
        revert_state(os, &state, state_path);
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
            revert_state(os, &state, &self.state_path);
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
                revert_state(os, &state, &self.state_path);
                self.active = None;
                return Some(GameEvent::Stopped {
                    game: state.game,
                    pid: state.pid,
                });
            }

            let avail = os.memory_available_mb();
            let cooldown_ok = self
                .last_purge_unix
                .map_or(true, |prev| now_unix.saturating_sub(prev) >= 60);
            if avail < settings.standby_threshold_mb && cooldown_ok {
                let _ = os.run_action(Action::PurgeStandby);
                self.last_purge_unix = Some(now_unix);
                return Some(GameEvent::PurgedStandby { avail_mb: avail });
            }
            return None;
        }

        let game_proc: &ProcInfo = procs.iter().find(|p| is_game_exe(&p.name, settings))?;
        let original_power = os.power_active().unwrap_or_default();

        let suspend_pids: Vec<u32> = procs
            .iter()
            .filter(|p| {
                p.pid != game_proc.pid
                    && p.pid != self_pid
                    && !p.name.eq_ignore_ascii_case("exbooster.exe")
                    && !is_game_exe(&p.name, settings)
                    && is_suspend_exe(&p.name, settings)
            })
            .map(|p| p.pid)
            .collect();

        let state = GameModeState {
            game: game_proc.name.clone(),
            pid: game_proc.pid,
            original_power,
            suspended: suspend_pids.clone(),
        };
        // Persist before mutating the OS so crash recovery can always revert.
        let _ = serde_json::to_vec_pretty(&state).and_then(|b| {
            let _ = write_atomic(&self.state_path, &b);
            Ok(())
        });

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

        let mut settings = Settings::default();
        settings.suspend_exes = vec!["chrome.exe".into()];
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
        let mut settings = Settings::default();
        settings.suspend_exes = vec!["discord.exe".into()];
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
        let mut settings = Settings::default();
        // Misconfigured suspend_exes contains the game and EXBooster itself!
        settings.suspend_exes = vec![
            "VALORANT-Win64-Shipping.exe".into(),
            "EXBooster.exe".into(),
        ];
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
}
