import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Activity, HardDrive, Lock, Shield, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import TweakCard from "../components/TweakCard";
import {
  Action,
  DnsPingResult,
  DnsProvider,
  HardwareProfile,
  IndexDrive,
  Pillar,
  Settings,
  StartupEntry,
  TweakView,
} from "../types";

const PILLARS: Pillar[] = [
  "cpuPower",
  "ramStorage",
  "gpuDisplay",
  "debloat",
  "inputLatency",
  "network",
];

interface TweaksProps {
  profile: HardwareProfile | null;
  settings: Settings;
  onSettingsChanged: (s: Settings) => void;
  onSnapshotsChanged: () => void;
}

export default function Tweaks({
  profile,
  settings,
  onSettingsChanged,
  onSnapshotsChanged,
}: TweaksProps) {
  const { t } = useTranslation();
  const [pillar, setPillar] = useState<Pillar>("cpuPower");
  const [tweaks, setTweaks] = useState<TweakView[]>([]);
  const [startup, setStartup] = useState<StartupEntry[]>([]);
  const [drives, setDrives] = useState<IndexDrive[]>([]);
  const [dnsPings, setDnsPings] = useState<DnsPingResult[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [pendingExpert, setPendingExpert] = useState<TweakView | null>(null);

  const loadTweaks = useCallback(async () => {
    try {
      const list = await invoke<TweakView[]>("list_tweaks");
      setTweaks(list);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  }, []);

  const loadExtras = useCallback(async () => {
    if (pillar === "debloat") {
      try {
        setStartup(await invoke<StartupEntry[]>("list_startup"));
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
      }
    } else if (pillar === "ramStorage") {
      try {
        setDrives(await invoke<IndexDrive[]>("list_index_drives"));
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
      }
    }
  }, [pillar]);

  useEffect(() => {
    void loadTweaks();
  }, [loadTweaks]);

  useEffect(() => {
    void loadExtras();
  }, [loadExtras]);

  const doApply = async (id: string) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      await invoke("apply_tweak", { id });
      await loadTweaks();
      onSnapshotsChanged();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleApplyClick = (tw: TweakView) => {
    if (tw.tier === "expert") {
      setPendingExpert(tw);
    } else {
      void doApply(tw.id);
    }
  };

  const handleRevert = async (id: string) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      await invoke("revert_tweak", { id });
      await loadTweaks();
      onSnapshotsChanged();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleAction = async (action: Action) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      const res = await invoke<string>("run_action", { action });
      setMsg(`${t("tweaksPage.actionOk")}: ${res}`);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleStartupToggle = async (entry: StartupEntry) => {
    setBusy(true);
    setErr(null);
    try {
      await invoke("set_startup", { id: entry.id, enabled: !entry.enabled });
      await loadExtras();
      onSnapshotsChanged();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleDriveToggle = async (d: IndexDrive) => {
    setBusy(true);
    setErr(null);
    try {
      await invoke("set_index_excluded", {
        letter: d.letter,
        excluded: !d.excluded,
      });
      await loadExtras();
      onSnapshotsChanged();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleDnsProvider = async (provider: DnsProvider) => {
    const next = { ...settings, dnsProvider: provider };
    try {
      await invoke("save_settings", { settings: next });
      onSettingsChanged(next);
      await loadTweaks();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const handleMeasureDns = async () => {
    setBusy(true);
    setErr(null);
    try {
      setDnsPings(await invoke<DnsPingResult[]>("measure_dns"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const hasAmdGpu = profile?.gpus.some((g) => g.vendor === "Amd") ?? false;
  const visibleTweaks = tweaks.filter((tw) => tw.pillar === pillar);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap gap-2 border-b border-slate-800 pb-3">
        {PILLARS.map((p) => (
          <button
            key={p}
            type="button"
            onClick={() => setPillar(p)}
            className={`rounded-lg px-3.5 py-2 text-sm font-medium transition ${
              pillar === p
                ? "bg-cyan-400 text-slate-950"
                : "bg-slate-900 text-slate-300 hover:bg-slate-800"
            }`}
          >
            {t(`pillar.${p}`)}
          </button>
        ))}
      </div>

      {!settings.expertUnlocked && (
        <div className="flex items-center gap-2 rounded-lg border border-slate-800 bg-slate-900/60 px-4 py-2.5 text-xs text-slate-400">
          <Lock className="h-3.5 w-3.5 text-amber-400" />
          <span>{t("tweaksPage.expertLocked")}</span>
        </div>
      )}

      {msg && (
        <div className="rounded-lg border border-emerald-800 bg-emerald-950/60 p-3 text-xs text-emerald-200">
          {msg}
        </div>
      )}
      {err && (
        <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
          {err}
        </div>
      )}

      {pillar === "ramStorage" && (
        <div className="flex flex-wrap gap-3">
          <button
            type="button"
            disabled={busy}
            onClick={() => handleAction("trimNow")}
            className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-900 px-4 py-2 text-xs font-medium text-slate-200 hover:border-cyan-500 disabled:opacity-50"
          >
            <HardDrive className="h-4 w-4 text-cyan-400" />
            {t("tweaksPage.trimNow")}
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => handleAction("purgeStandby")}
            className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-900 px-4 py-2 text-xs font-medium text-slate-200 hover:border-cyan-500 disabled:opacity-50"
          >
            <Trash2 className="h-4 w-4 text-cyan-400" />
            {t("tweaksPage.purgeStandby")}
          </button>
        </div>
      )}

      {pillar === "gpuDisplay" && hasAmdGpu && (
        <div>
          <button
            type="button"
            disabled={busy}
            onClick={() => handleAction("amdResetShaderCache")}
            className="inline-flex items-center gap-2 rounded-lg border border-slate-700 bg-slate-900 px-4 py-2 text-xs font-medium text-slate-200 hover:border-cyan-500 disabled:opacity-50"
          >
            <Trash2 className="h-4 w-4 text-amber-400" />
            {t("tweaksPage.amdResetShader")}
          </button>
        </div>
      )}

      {pillar === "network" && (
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-3">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div>
              <h3 className="text-sm font-semibold text-slate-100">
                {t("tweaksPage.dnsTitle")}
              </h3>
              <p className="text-xs text-slate-400">
                {t("tweaksPage.dnsProvider")}
              </p>
            </div>
            <div className="flex items-center gap-2">
              {(["cloudflare", "google", "nextDns"] as DnsProvider[]).map(
                (p) => (
                  <button
                    key={p}
                    type="button"
                    onClick={() => handleDnsProvider(p)}
                    className={`rounded-lg px-3 py-1.5 text-xs font-medium ${
                      settings.dnsProvider === p
                        ? "bg-cyan-400 text-slate-950"
                        : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                    }`}
                  >
                    {p}
                  </button>
                )
              )}
              <button
                type="button"
                disabled={busy}
                onClick={handleMeasureDns}
                className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-950/50 px-3 py-1.5 text-xs font-medium text-cyan-300 hover:bg-cyan-900/60"
              >
                <Activity className="h-3.5 w-3.5" />
                {t("tweaksPage.dnsMeasure")}
              </button>
            </div>
          </div>
          {dnsPings.length > 0 && (
            <div className="flex flex-wrap gap-3 text-xs">
              {dnsPings.map((r) => (
                <div
                  key={r.provider}
                  className="rounded-md bg-slate-950 px-3 py-1.5 text-slate-300"
                >
                  <span className="font-semibold text-cyan-300">
                    {r.provider}:{" "}
                  </span>
                  {r.ms !== null ? `${r.ms} ms` : t("tweaksPage.unreachable")}
                </div>
              ))}
            </div>
          )}
        </div>
      )}

      <div className="space-y-3">
        {visibleTweaks.map((tw) => (
          <TweakCard
            key={tw.id}
            tweak={tw}
            expertUnlocked={settings.expertUnlocked}
            busy={busy}
            onApply={handleApplyClick}
            onRevert={handleRevert}
          />
        ))}
      </div>

      {pillar === "ramStorage" && drives.length > 0 && (
        <section className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-3">
          <div>
            <h3 className="text-sm font-semibold text-slate-100">
              {t("tweaksPage.indexingTitle")}
            </h3>
            <p className="text-xs text-slate-400">
              {t("tweaksPage.indexingDesc")}
            </p>
          </div>
          <div className="space-y-2">
            {drives.map((d) => (
              <div
                key={d.letter}
                className="flex items-center justify-between rounded-lg border border-slate-800 bg-slate-950/60 px-3 py-2 text-sm"
              >
                <span>
                  <strong className="text-cyan-300">{d.letter}:</strong>{" "}
                  <span className="text-slate-400">{d.label}</span>
                </span>
                <button
                  type="button"
                  disabled={busy}
                  onClick={() => handleDriveToggle(d)}
                  className={`rounded-md px-3 py-1 text-xs font-medium ${
                    d.excluded
                      ? "bg-emerald-950 text-emerald-300 ring-1 ring-emerald-700"
                      : "bg-slate-800 text-slate-300 hover:bg-slate-700"
                  }`}
                >
                  {d.excluded
                    ? t("tweaksPage.excluded")
                    : t("tweaksPage.indexed")}
                </button>
              </div>
            ))}
          </div>
        </section>
      )}

      {pillar === "debloat" && startup.length > 0 && (
        <section className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-3">
          <div>
            <h3 className="text-sm font-semibold text-slate-100">
              {t("tweaksPage.startupTitle")}
            </h3>
            <p className="text-xs text-slate-400">
              {t("tweaksPage.startupDesc")}
            </p>
          </div>
          <div className="max-h-80 space-y-2 overflow-y-auto pr-1">
            {startup.map((s) => (
              <div
                key={s.id}
                className="flex items-center justify-between gap-3 rounded-lg border border-slate-800 bg-slate-950/60 px-3 py-2 text-xs"
              >
                <div className="min-w-0">
                  <div className="flex items-center gap-2 font-medium text-slate-100">
                    <span className="truncate">{s.name}</span>
                    {s.protected && (
                      <span className="inline-flex items-center gap-1 rounded bg-emerald-950 px-1.5 py-0.5 text-[10px] text-emerald-300">
                        <Shield className="h-3 w-3" />
                        {t("common.protected")}
                      </span>
                    )}
                  </div>
                  <p className="truncate font-mono text-[11px] text-slate-500">
                    {s.command}
                  </p>
                </div>
                <button
                  type="button"
                  disabled={busy || s.protected}
                  onClick={() => handleStartupToggle(s)}
                  className={`shrink-0 rounded-md px-3 py-1 font-medium disabled:cursor-not-allowed disabled:opacity-50 ${
                    s.enabled
                      ? "bg-cyan-400/20 text-cyan-300 ring-1 ring-cyan-500/40"
                      : "bg-slate-800 text-slate-400"
                  }`}
                >
                  {s.enabled ? t("common.enabled") : t("common.disabled")}
                </button>
              </div>
            ))}
          </div>
        </section>
      )}

      <ConfirmModal
        open={pendingExpert !== null}
        danger
        title={t("tweaksPage.expertConfirmTitle")}
        body={t("tweaksPage.expertConfirmBody")}
        onConfirm={() => {
          const target = pendingExpert;
          setPendingExpert(null);
          if (target) void doApply(target.id);
        }}
        onCancel={() => setPendingExpert(null)}
      />
    </div>
  );
}
