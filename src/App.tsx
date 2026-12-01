import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import Layout from "./components/Layout";
import Cleaner from "./pages/Cleaner";
import GameMode from "./pages/GameMode";
import Home from "./pages/Home";
import Monitor from "./pages/Monitor";
import Restore from "./pages/Restore";
import Settings from "./pages/Settings";
import Tweaks from "./pages/Tweaks";
import {
  HardwareProfile,
  PageId,
  Session,
  Settings as SettingsType,
} from "./types";

const DEFAULT_SETTINGS: SettingsType = {
  expertUnlocked: false,
  runInBackground: true,
  gameModeEnabled: true,
  gameExes: [],
  suspendExes: [],
  dnsProvider: "cloudflare",
  standbyThresholdMb: 1024,
  timerResolution100ns: 5000,
};

export default function App() {
  const [page, setPage] = useState<PageId>("home");
  const [profile, setProfile] = useState<HardwareProfile | null>(null);
  const [hwLoading, setHwLoading] = useState(true);
  const [hwError, setHwError] = useState<string | null>(null);
  const [snapshotCount, setSnapshotCount] = useState(0);
  const [isElevated, setIsElevated] = useState(true);
  const [settings, setSettings] = useState<SettingsType>(DEFAULT_SETTINGS);

  const refreshSnapshots = useCallback(async () => {
    try {
      const snaps = await invoke<Session[]>("list_snapshots");
      setSnapshotCount(snaps.length);
    } catch {
      // ignore background count refresh errors
    }
  }, []);

  useEffect(() => {
    let active = true;
    Promise.all([
      invoke<HardwareProfile>("get_hardware_profile"),
      invoke<Session[]>("list_snapshots"),
      invoke<boolean>("is_elevated"),
      invoke<SettingsType>("get_settings"),
    ])
      .then(([hw, snaps, elevated, cfg]) => {
        if (!active) return;
        setProfile(hw);
        setSnapshotCount(snaps.length);
        setIsElevated(elevated);
        setSettings(cfg);
        setHwError(null);
      })
      .catch((err) => {
        if (!active) return;
        setHwError(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        if (active) setHwLoading(false);
      });

    return () => {
      active = false;
    };
  }, []);

  return (
    <Layout
      page={page}
      onSelectPage={setPage}
      snapshotCount={snapshotCount}
      isElevated={isElevated}
    >
      {page === "home" && (
        <Home
          profile={profile}
          hwLoading={hwLoading}
          hwError={hwError}
          onChanged={refreshSnapshots}
        />
      )}
      {page === "tweaks" && (
        <Tweaks
          profile={profile}
          settings={settings}
          onSettingsChanged={setSettings}
          onSnapshotsChanged={refreshSnapshots}
        />
      )}
      {page === "gamemode" && (
        <GameMode settings={settings} onSettingsChanged={setSettings} />
      )}
      {page === "cleaner" && <Cleaner />}
      {page === "monitor" && <Monitor />}
      {page === "restore" && <Restore onChanged={refreshSnapshots} />}
      {page === "settings" && (
        <Settings settings={settings} onChanged={setSettings} />
      )}
    </Layout>
  );
}
