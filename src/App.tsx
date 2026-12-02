import { useCallback, useEffect, useRef, useState } from "react";
import { AnimatePresence, MotionConfig, motion } from "motion/react";
import Layout from "./components/Layout";
import SplashLoader from "./components/SplashLoader";
import {
  AppearanceSettings,
  loadAppearance,
  saveAppearance,
} from "./lib/appearance";
import { tauriInvoke } from "./lib/tauri";
import Cleaner from "./pages/Cleaner";
import GameMode from "./pages/GameMode";
import Home from "./pages/Home";
import Monitor from "./pages/Monitor";
import Restore from "./pages/Restore";
import Settings from "./pages/Settings";
import Tweaks from "./pages/Tweaks";
import {
  DeepScanReport,
  HardwareProfile,
  PageId,
  Session,
  Settings as SettingsType,
  TweakView,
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

const MIN_SPLASH_MS = 900;

export default function App() {
  const [page, setPage] = useState<PageId>("home");
  const [profile, setProfile] = useState<HardwareProfile | null>(null);
  const [hwLoading, setHwLoading] = useState(true);
  const [hwError, setHwError] = useState<string | null>(null);
  const [snapshotCount, setSnapshotCount] = useState(0);
  const [isElevated, setIsElevated] = useState(true);
  const [settings, setSettings] = useState<SettingsType>(DEFAULT_SETTINGS);
  const [appearance, setAppearance] = useState<AppearanceSettings>(() =>
    loadAppearance()
  );

  const [bootScanning, setBootScanning] = useState(true);
  const [scanMode, setScanMode] = useState<"boot" | "refresh">("boot");
  const [scanProgress, setScanProgress] = useState(12);
  const [scanStep, setScanStep] = useState("loader.stepHardware");
  const [preloadedTweaks, setPreloadedTweaks] = useState<TweakView[]>([]);
  const [preloadedScan, setPreloadedScan] = useState<DeepScanReport | null>(
    null
  );
  const [refreshNonce, setRefreshNonce] = useState(0);
  const scanInFlightRef = useRef(false);
  const mountedRef = useRef(true);

  const handleAppearanceChange = useCallback(
    (next: AppearanceSettings): boolean => {
      const ok = saveAppearance(next);
      if (ok) {
        setAppearance(next);
      }
      return ok;
    },
    []
  );

  const refreshSnapshots = useCallback(async () => {
    try {
      const snaps = await tauriInvoke<Session[]>("list_snapshots");
      if (mountedRef.current) {
        setSnapshotCount(snaps.length);
      }
    } catch {
      // ignore background count refresh errors
    }
  }, []);

  const runFullScan = useCallback(async (mode: "boot" | "refresh") => {
    if (scanInFlightRef.current) return;
    scanInFlightRef.current = true;
    const startedAt = Date.now();

    setScanMode(mode);
    setBootScanning(true);
    setHwLoading(true);
    setScanProgress(12);
    setScanStep("loader.stepHardware");

    try {
      const [hwRes, snapsRes, elevRes, cfgRes] = await Promise.allSettled([
        tauriInvoke<HardwareProfile>("get_hardware_profile"),
        tauriInvoke<Session[]>("list_snapshots"),
        tauriInvoke<boolean>("is_elevated"),
        tauriInvoke<SettingsType>("get_settings"),
      ]);
      if (!mountedRef.current) return;

      if (hwRes.status === "fulfilled") {
        setProfile(hwRes.value);
        setHwError(null);
      } else {
        setHwError(
          hwRes.reason instanceof Error
            ? hwRes.reason.message
            : String(hwRes.reason)
        );
      }
      if (snapsRes.status === "fulfilled") {
        setSnapshotCount(snapsRes.value.length);
      }
      if (elevRes.status === "fulfilled") {
        setIsElevated(elevRes.value);
      }
      if (cfgRes.status === "fulfilled") {
        setSettings(cfgRes.value);
      }
      setHwLoading(false);

      setScanProgress(48);
      setScanStep("loader.stepTweaks");
      const tweaksRes = await Promise.allSettled([
        tauriInvoke<TweakView[]>("list_tweaks"),
      ]);
      if (!mountedRef.current) return;
      if (tweaksRes[0].status === "fulfilled") {
        setPreloadedTweaks(tweaksRes[0].value);
      }

      setScanProgress(78);
      setScanStep("loader.stepBackground");
      const bgRes = await Promise.allSettled([
        tauriInvoke<DeepScanReport>("deep_scan_background"),
      ]);
      if (!mountedRef.current) return;
      if (bgRes[0].status === "fulfilled") {
        setPreloadedScan(bgRes[0].value);
      }

      setScanProgress(100);
      setScanStep("loader.stepReady");

      const elapsed = Date.now() - startedAt;
      if (elapsed < MIN_SPLASH_MS) {
        await new Promise((r) => window.setTimeout(r, MIN_SPLASH_MS - elapsed));
      }
      if (!mountedRef.current) return;
      setRefreshNonce((n) => n + 1);
    } finally {
      scanInFlightRef.current = false;
      if (mountedRef.current) {
        setHwLoading(false);
        setBootScanning(false);
      }
    }
  }, []);

  useEffect(() => {
    mountedRef.current = true;
    void runFullScan("boot");
    return () => {
      mountedRef.current = false;
    };
  }, [runFullScan]);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      const isRefreshKey =
        e.key === "F5" || ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "r");
      if (!isRefreshKey) return;
      e.preventDefault();
      void runFullScan("refresh");
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [runFullScan]);

  return (
    <MotionConfig reducedMotion="user">
      <Layout
        page={page}
        onSelectPage={setPage}
        snapshotCount={snapshotCount}
        isElevated={isElevated}
        appearance={appearance}
        onRefresh={() => void runFullScan("refresh")}
        refreshing={bootScanning}
        loadingOverlay={
          <AnimatePresence>
            {bootScanning && (
              <SplashLoader
                mode={scanMode}
                progress={scanProgress}
                stepKey={scanStep}
              />
            )}
          </AnimatePresence>
        }
      >
        <AnimatePresence mode="wait">
          <motion.div
            key={`${page}-${refreshNonce}`}
            initial={{ opacity: 0, y: 6 }}
            animate={{ opacity: 1, y: 0 }}
            exit={{ opacity: 0, y: -4 }}
            transition={{ duration: 0.2, ease: [0.16, 1, 0.3, 1] }}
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
                initialTweaks={preloadedTweaks}
                initialDeepScan={preloadedScan}
                refreshNonce={refreshNonce}
              />
            )}
            {page === "gamemode" && (
              <GameMode settings={settings} onSettingsChanged={setSettings} />
            )}
            {page === "cleaner" && <Cleaner />}
            {page === "monitor" && <Monitor />}
            {page === "restore" && <Restore onChanged={refreshSnapshots} />}
            {page === "settings" && (
              <Settings
                settings={settings}
                onChanged={setSettings}
                appearance={appearance}
                onAppearanceChange={handleAppearanceChange}
              />
            )}
          </motion.div>
        </AnimatePresence>
      </Layout>
    </MotionConfig>
  );
}
