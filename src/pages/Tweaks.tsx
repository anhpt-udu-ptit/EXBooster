import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  Check,
  CheckSquare,
  Cpu,
  HardDrive,
  Lock,
  MemoryStick,
  Monitor,
  MousePointerClick,
  Network,
  Sparkles,
  Trash2,
  X,
} from "lucide-react";
import { motion } from "motion/react";
import { useTranslation } from "react-i18next";
import BackgroundScanner from "../components/BackgroundScanner";
import ConfirmModal from "../components/ConfirmModal";
import NetworkTools from "../components/NetworkTools";
import TweakCard from "../components/TweakCard";
import { tauriInvoke } from "../lib/tauri";
import {
  Action,
  DeepScanReport,
  DnsPingResult,
  DnsProvider,
  HardwareProfile,
  IndexDrive,
  Pillar,
  Settings,
  Tier,
  TweakView,
} from "../types";

const PILLARS: { id: Pillar; icon: typeof Cpu }[] = [
  { id: "cpuPower", icon: Cpu },
  { id: "ramStorage", icon: MemoryStick },
  { id: "gpuDisplay", icon: Monitor },
  { id: "debloat", icon: Sparkles },
  { id: "inputLatency", icon: MousePointerClick },
  { id: "network", icon: Network },
];

type TierFilter = "all" | Tier;

interface TweaksProps {
  profile: HardwareProfile | null;
  settings: Settings;
  onSettingsChanged: (s: Settings) => void;
  onSnapshotsChanged: () => void;
  initialTweaks?: TweakView[];
  initialDeepScan?: DeepScanReport | null;
  refreshNonce?: number;
}

export default function Tweaks({
  profile,
  settings,
  onSettingsChanged,
  onSnapshotsChanged,
  initialTweaks,
  initialDeepScan = null,
  refreshNonce = 0,
}: TweaksProps) {
  const { t } = useTranslation();
  const [pillar, setPillar] = useState<Pillar>("cpuPower");
  const [tierFilter, setTierFilter] = useState<TierFilter>("all");
  const [tweaks, setTweaks] = useState<TweakView[]>(() => initialTweaks ?? []);
  const [drives, setDrives] = useState<IndexDrive[]>([]);
  const [dnsPings, setDnsPings] = useState<DnsPingResult[]>([]);
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [pendingExpert, setPendingExpert] = useState<TweakView | null>(null);
  const [selectedIds, setSelectedIds] = useState<Set<string>>(() => new Set());

  useEffect(() => {
    if (initialTweaks && initialTweaks.length > 0) {
      setTweaks(initialTweaks);
    }
  }, [initialTweaks, refreshNonce]);

  const loadTweaks = useCallback(async () => {
    try {
      const list = await tauriInvoke<TweakView[]>("list_tweaks");
      setTweaks(list);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  }, []);

  const loadExtras = useCallback(async () => {
    if (pillar === "ramStorage") {
      try {
        setDrives(await tauriInvoke<IndexDrive[]>("list_index_drives"));
      } catch (e) {
        setErr(e instanceof Error ? e.message : String(e));
      }
    }
  }, [pillar]);

  useEffect(() => {
    if (!initialTweaks || initialTweaks.length === 0) {
      void loadTweaks();
    }
  }, [initialTweaks, loadTweaks]);

  useEffect(() => {
    void loadExtras();
  }, [loadExtras, refreshNonce]);

  const doApply = async (id: string) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      await tauriInvoke("apply_tweak", { id });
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
      await tauriInvoke("revert_tweak", { id });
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
      const res = await tauriInvoke<string>("run_action", { action });
      setMsg(`${t("tweaksPage.actionOk")}: ${res}`);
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
      await tauriInvoke("set_index_excluded", {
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
      await tauriInvoke("save_settings", { settings: next });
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
      setDnsPings(await tauriInvoke<DnsPingResult[]>("measure_dns"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const hasAmdGpu = profile?.gpus.some((g) => g.vendor === "Amd") ?? false;
  const pillarTweaks = tweaks.filter((tw) => tw.pillar === pillar);
  const safeCount = pillarTweaks.filter((tw) => tw.tier === "safe").length;
  const expertCount = pillarTweaks.filter((tw) => tw.tier === "expert").length;
  const visibleTweaks = pillarTweaks.filter(
    (tw) => tierFilter === "all" || tw.tier === tierFilter
  );

  const toggleSelected = (id: string) => {
    setSelectedIds((prev) => {
      const next = new Set(prev);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });
  };

  const handleAutoSelectSafeTab = () => {
    const next = new Set(selectedIds);
    for (const tw of pillarTweaks) {
      if (
        tw.smart &&
        tw.tier === "safe" &&
        tw.unsupported === null &&
        tw.applied !== true
      ) {
        next.add(tw.id);
      }
    }
    setSelectedIds(next);
  };

  const handleAutoSelectSafeAll = () => {
    const next = new Set<string>();
    for (const tw of tweaks) {
      if (
        tw.smart &&
        tw.tier === "safe" &&
        tw.unsupported === null &&
        tw.applied !== true
      ) {
        next.add(tw.id);
      }
    }
    setSelectedIds(next);
  };

  const handleApplyBatch = async () => {
    const ids = Array.from(selectedIds).filter((id) => {
      const tw = tweaks.find((x) => x.id === id);
      if (!tw || tw.unsupported !== null || tw.applied === true) return false;
      if (tw.tier === "expert" && !settings.expertUnlocked) return false;
      return true;
    });
    if (ids.length === 0) return;
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      const rep = await tauriInvoke<{ applied: string[]; failed: [string, string][] }>(
        "apply_tweaks_batch",
        { ids }
      );
      await loadTweaks();
      onSnapshotsChanged();
      setSelectedIds(new Set());
      setMsg(
        t("batch.appliedCount", {
          count: rep.applied.length,
        })
      );
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3 border-b border-[var(--border-subtle)] pb-3">
        <div
          role="tablist"
          aria-label={t("nav.tweaks")}
          className="flex flex-wrap gap-1.5"
        >
          {PILLARS.map(({ id, icon: Icon }) => {
            const active = pillar === id;
            return (
              <button
                key={id}
                type="button"
                role="tab"
                aria-selected={active}
                onClick={() => setPillar(id)}
                className={`relative inline-flex items-center gap-2 rounded-lg px-3 py-2 text-[13px] font-medium transition-colors duration-150 ${
                  active
                    ? "text-[var(--text-primary)]"
                    : "text-[var(--text-secondary)] hover:bg-white/[0.05] hover:text-[var(--text-primary)]"
                }`}
              >
                {active && (
                  <motion.span
                    layoutId="tweaks-pillar-pill"
                    transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
                    className="fluent-card absolute inset-0 -z-10 rounded-lg border-[var(--accent-border)] bg-white/[0.08]"
                  />
                )}
                <Icon
                  className={`h-4 w-4 ${
                    active ? "text-[var(--accent)]" : "text-[var(--text-muted)]"
                  }`}
                />
                <span>{t(`pillar.${id}`)}</span>
              </button>
            );
          })}
        </div>

        <div className="fluent-inset inline-flex items-center rounded-lg p-1 text-xs">
          {(
            [
              { id: "all", label: t("tweaksPage.filterAll"), count: pillarTweaks.length },
              { id: "safe", label: t("tweaksPage.filterSafe"), count: safeCount },
              { id: "expert", label: t("tweaksPage.filterExpert"), count: expertCount },
            ] as const
          ).map((f) => {
            const selected = tierFilter === f.id;
            return (
              <button
                key={f.id}
                type="button"
                onClick={() => setTierFilter(f.id)}
                className={`inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-medium transition-colors ${
                  selected
                    ? "bg-white/[0.11] text-[var(--text-primary)] shadow-[var(--highlight-top)]"
                    : "text-[var(--text-muted)] hover:text-[var(--text-secondary)]"
                }`}
              >
                <span>{f.label}</span>
                <span className="tabular-nums text-[11px] opacity-75">
                  {f.count}
                </span>
              </button>
            );
          })}
        </div>
      </div>

      {!settings.expertUnlocked && (
        <div className="fluent-inset flex items-center gap-2.5 rounded-lg px-4 py-2.5 text-xs text-[var(--text-secondary)]">
          <Lock className="h-4 w-4 shrink-0 text-[var(--expert)]" />
          <span>{t("tweaksPage.expertLocked")}</span>
        </div>
      )}

      {msg && (
        <div className="rounded-lg border border-[var(--safe-border)] bg-[var(--safe-bg)] px-4 py-2.5 text-xs text-[var(--safe-text)]">
          {msg}
        </div>
      )}
      {err && (
        <div className="rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] px-4 py-2.5 font-mono text-xs text-[var(--danger-text)]">
          {err}
        </div>
      )}

      {pillar === "ramStorage" && (
        <div className="flex flex-wrap gap-2.5">
          <button
            type="button"
            disabled={busy}
            onClick={() => handleAction("trimNow")}
            className="fluent-btn-secondary px-3.5 py-2 text-xs"
          >
            <HardDrive className="h-4 w-4 text-[var(--accent)]" />
            <span>{t("tweaksPage.trimNow")}</span>
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => handleAction("purgeStandby")}
            className="fluent-btn-secondary px-3.5 py-2 text-xs"
          >
            <Trash2 className="h-4 w-4 text-[var(--accent)]" />
            <span>{t("tweaksPage.purgeStandby")}</span>
          </button>
        </div>
      )}

      {pillar === "gpuDisplay" && hasAmdGpu && (
        <div>
          <button
            type="button"
            disabled={busy}
            onClick={() => handleAction("amdResetShaderCache")}
            className="fluent-btn-secondary px-3.5 py-2 text-xs"
          >
            <Trash2 className="h-4 w-4 text-[var(--expert)]" />
            <span>{t("tweaksPage.amdResetShader")}</span>
          </button>
        </div>
      )}

      {pillar === "network" && (
        <>
          <NetworkTools
            settings={settings}
            onSettingsChanged={onSettingsChanged}
            onSnapshotsChanged={onSnapshotsChanged}
          />
          <div className="fluent-card space-y-3 rounded-xl p-4">
            <div className="flex flex-wrap items-center justify-between gap-3">
              <div>
                <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                  {t("tweaksPage.dnsTitle")}
                </h3>
                <p className="text-xs text-[var(--text-muted)]">
                  {t("tweaksPage.dnsProvider")}
                </p>
              </div>
              <div className="flex flex-wrap items-center gap-2">
                <div className="fluent-inset inline-flex rounded-lg p-1">
                  {(
                    ["cloudflare", "google", "quad9", "nextDns"] as DnsProvider[]
                  ).map((p) => (
                    <button
                      key={p}
                      type="button"
                      onClick={() => handleDnsProvider(p)}
                      className={`rounded-md px-3 py-1 text-xs font-medium transition-colors ${
                        settings.dnsProvider === p
                          ? "bg-[var(--accent)] text-[var(--accent-on)] font-semibold"
                          : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                      }`}
                    >
                      {p}
                    </button>
                  ))}
                </div>
                <button
                  type="button"
                  disabled={busy}
                  onClick={handleMeasureDns}
                  className="fluent-btn-secondary border-[var(--accent-border)] bg-[var(--accent-subtle)] px-3 py-1.5 text-xs text-[var(--accent)]"
                >
                  <Activity className="h-3.5 w-3.5" />
                  <span>{t("tweaksPage.dnsMeasure")}</span>
                </button>
              </div>
            </div>

            {dnsPings.length > 0 && (
              <div className="flex flex-wrap gap-2.5 text-xs">
                {dnsPings.map((r) => (
                  <div
                    key={r.provider}
                    className="fluent-inset tabular-nums rounded-md px-3 py-1.5 text-[var(--text-secondary)]"
                  >
                    <span className="font-semibold text-[var(--accent)]">
                      {r.provider}:{" "}
                    </span>
                    {r.ms !== null ? `${r.ms} ms` : t("tweaksPage.unreachable")}
                  </div>
                ))}
              </div>
            )}
          </div>
        </>
      )}

      <div className="fluent-inset flex flex-wrap items-center justify-between gap-2 rounded-xl px-3 py-2 text-xs">
        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={handleAutoSelectSafeTab}
            className="fluent-btn-secondary px-2.5 py-1 text-xs"
          >
            <CheckSquare className="h-3.5 w-3.5 text-[var(--safe-text)]" />
            <span>{t("batch.autoSelectSafe")}</span>
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={handleAutoSelectSafeAll}
            className="fluent-btn-secondary px-2.5 py-1 text-xs"
          >
            <Sparkles className="h-3.5 w-3.5 text-[var(--accent)]" />
            <span>{t("batch.allSafe")}</span>
          </button>
          {selectedIds.size > 0 && (
            <button
              type="button"
              disabled={busy}
              onClick={() => setSelectedIds(new Set())}
              className="fluent-btn-secondary px-2.5 py-1 text-xs"
            >
              <X className="h-3.5 w-3.5" />
              <span>{t("batch.clear")}</span>
            </button>
          )}
        </div>

        {selectedIds.size > 0 && (
          <button
            type="button"
            disabled={busy}
            onClick={() => void handleApplyBatch()}
            className="fluent-btn-primary tabular-nums px-3 py-1 text-xs"
          >
            <Check className="h-3.5 w-3.5" />
            <span>
              {t("batch.apply")} ({selectedIds.size})
            </span>
          </button>
        )}
      </div>

      {visibleTweaks.length === 0 ? (
        <div className="fluent-card rounded-xl p-6 text-center text-sm text-[var(--text-muted)]">
          {t("tweaksPage.emptyFilter")}
        </div>
      ) : (
        <div key={`${pillar}-${tierFilter}`} className="space-y-3">
          {visibleTweaks.map((tw, idx) => (
            <motion.div
              key={tw.id}
              initial={{ opacity: 0, y: 4 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{
                duration: 0.18,
                delay: Math.min(idx * 0.025, 0.15),
                ease: [0.16, 1, 0.3, 1],
              }}
            >
              <TweakCard
                tweak={tw}
                expertUnlocked={settings.expertUnlocked}
                busy={busy}
                selectable
                selected={selectedIds.has(tw.id)}
                onToggleSelect={() => toggleSelected(tw.id)}
                onApply={handleApplyClick}
                onRevert={handleRevert}
              />
            </motion.div>
          ))}
        </div>
      )}

      {pillar === "ramStorage" && drives.length > 0 && (
        <section className="fluent-card space-y-3 rounded-xl p-4">
          <div>
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              {t("tweaksPage.indexingTitle")}
            </h3>
            <p className="text-xs text-[var(--text-muted)]">
              {t("tweaksPage.indexingDesc")}
            </p>
          </div>
          <div className="space-y-2">
            {drives.map((d) => (
              <div
                key={d.letter}
                className="fluent-inset flex items-center justify-between rounded-lg px-3.5 py-2.5 text-sm"
              >
                <span className="flex items-center gap-2">
                  <strong className="font-mono text-[var(--accent)]">
                    {d.letter}:
                  </strong>
                  <span className="text-[var(--text-secondary)]">
                    {d.label}
                  </span>
                </span>
                <div className="flex items-center gap-3">
                  <span
                    className={`text-xs font-medium ${
                      d.excluded
                        ? "text-[var(--safe-text)]"
                        : "text-[var(--text-muted)]"
                    }`}
                  >
                    {d.excluded
                      ? t("tweaksPage.excluded")
                      : t("tweaksPage.indexed")}
                  </span>
                  <button
                    type="button"
                    role="switch"
                    aria-checked={d.excluded}
                    aria-label={`${d.letter}: ${d.label}`}
                    data-checked={d.excluded ? "true" : "false"}
                    disabled={busy}
                    onClick={() => handleDriveToggle(d)}
                    className="fluent-switch"
                  >
                    <span className="fluent-switch-thumb" />
                  </button>
                </div>
              </div>
            ))}
          </div>
        </section>
      )}

      {pillar === "debloat" && (
        <BackgroundScanner
          settings={settings}
          onSettingsChanged={onSettingsChanged}
          onSnapshotsChanged={onSnapshotsChanged}
          initialReport={initialDeepScan}
          refreshNonce={refreshNonce}
        />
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
