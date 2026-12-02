import { useCallback, useEffect, useMemo, useState } from "react";
import {
  AlertTriangle,
  CheckSquare,
  EyeOff,
  FileWarning,
  Layers,
  Lock,
  Pause,
  Play,
  PlusCircle,
  RefreshCw,
  RotateCcw,
  Search,
  Server,
  Shield,
  ShieldAlert,
  ShieldCheck,
  Terminal,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { tauriInvoke } from "../lib/tauri";
import {
  AutoSelectTargets,
  BackgroundProcessItem,
  DeepScanReport,
  PersistenceItem,
  PersistenceKind,
  RiskLevel,
  Settings,
} from "../types";

interface BackgroundScannerProps {
  settings: Settings;
  onSettingsChanged: (s: Settings) => void;
  onSnapshotsChanged: () => void;
  initialReport?: DeepScanReport | null;
  refreshNonce?: number;
}

type ScannerTab = "processes" | "persistence";
type ProcFilter = "all" | "hidden" | "sessionZero" | "unsigned" | "high" | "protected";
type ProcSort = "default" | "cpu" | "ram" | "gpu" | "network";
type PersistFilter =
  | "all"
  | "high"
  | "registry"
  | "tasks"
  | "services"
  | "uwp"
  | "wmi"
  | "protected";

const REGISTRY_KINDS: PersistenceKind[] = [
  "hkcuRun",
  "hklmRun",
  "hklmRun32",
  "hkcuRunOnce",
  "hklmRunOnce",
  "hklmRunOnce32",
  "hkcuPolicyRun",
  "hklmPolicyRun",
  "userFolder",
  "commonFolder",
];

function RiskBadge({ risk }: { risk: RiskLevel }) {
  const { t } = useTranslation();
  const styles: Record<RiskLevel, string> = {
    protected:
      "border-[var(--safe-border)] bg-[var(--safe-bg)] text-[var(--safe-text)]",
    low: "border-[var(--border-subtle)] bg-white/[0.05] text-[var(--text-secondary)]",
    medium:
      "border-[var(--warning-border)] bg-[var(--warning-bg)] text-[var(--warning-text)]",
    high: "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[var(--danger-text)]",
  };
  return (
    <span
      className={`inline-flex items-center gap-1 rounded-md border px-1.5 py-0.5 text-[10.5px] font-semibold ${styles[risk]}`}
    >
      {risk === "protected" && <Lock className="h-3 w-3 shrink-0" />}
      {risk === "high" && <ShieldAlert className="h-3 w-3 shrink-0" />}
      {risk === "medium" && <AlertTriangle className="h-3 w-3 shrink-0" />}
      <span>{t(`scanner.risk.${risk}`)}</span>
    </span>
  );
}

export default function BackgroundScanner({
  settings,
  onSettingsChanged,
  onSnapshotsChanged,
  initialReport = null,
  refreshNonce = 0,
}: BackgroundScannerProps) {
  const { t } = useTranslation();
  const [report, setReport] = useState<DeepScanReport | null>(
    () => initialReport
  );
  const [loading, setLoading] = useState(false);
  const [busyId, setBusyId] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);
  const [tab, setTab] = useState<ScannerTab>("processes");
  const [procFilter, setProcFilter] = useState<ProcFilter>("all");
  const [procSort, setProcSort] = useState<ProcSort>("default");
  const [persistFilter, setPersistFilter] = useState<PersistFilter>("all");
  const [query, setQuery] = useState("");
  const [suspendedPids, setSuspendedPids] = useState<number[]>([]);
  const [selectedPids, setSelectedPids] = useState<Set<number>>(() => new Set());
  const [selectedPersistIds, setSelectedPersistIds] = useState<Set<string>>(
    () => new Set()
  );
  const [lastProcIdx, setLastProcIdx] = useState<number | null>(null);
  const [lastPersistIdx, setLastPersistIdx] = useState<number | null>(null);

  useEffect(() => {
    if (initialReport) {
      setReport(initialReport);
    }
  }, [initialReport, refreshNonce]);

  const scan = useCallback(async () => {
    setLoading(true);
    setErr(null);
    try {
      const res = await tauriInvoke<DeepScanReport>("deep_scan_background");
      setReport(res);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => {
    if (!initialReport) {
      void scan();
    }
  }, [initialReport, scan]);

  const handleTogglePersistence = async (item: PersistenceItem) => {
    if (item.protected || item.readOnly) return;
    setBusyId(item.id);
    setErr(null);
    setNotice(null);
    try {
      await tauriInvoke("set_persistence_enabled", {
        id: item.id,
        enabled: !item.enabled,
      });
      await scan();
      onSnapshotsChanged();
      setNotice(
        t("scanner.persistenceToggled", {
          name: item.name,
          state: !item.enabled ? t("common.enabled") : t("common.disabled"),
        })
      );
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleSuspendToggle = async (proc: BackgroundProcessItem) => {
    if (proc.protected) return;
    const isSuspended = suspendedPids.includes(proc.pid);
    setBusyId(`pid:${proc.pid}`);
    setErr(null);
    setNotice(null);
    try {
      if (isSuspended) {
        await tauriInvoke("resume_process_safe", { pid: proc.pid });
        setSuspendedPids((prev) => prev.filter((id) => id !== proc.pid));
        setNotice(t("scanner.processResumed", { name: proc.name, pid: proc.pid }));
      } else {
        await tauriInvoke("suspend_process_safe", { pid: proc.pid });
        setSuspendedPids((prev) => [...prev, proc.pid]);
        setNotice(
          t("scanner.processSuspended", { name: proc.name, pid: proc.pid })
        );
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleAddToGameMode = async (exeName: string) => {
    const exists = settings.suspendExes.some(
      (x) => x.toLowerCase() === exeName.toLowerCase()
    );
    if (exists) return;
    setErr(null);
    try {
      const next: Settings = {
        ...settings,
        suspendExes: [...settings.suspendExes, exeName],
      };
      await tauriInvoke("save_settings", { settings: next });
      onSettingsChanged(next);
      setNotice(t("scanner.addedToGameMode", { name: exeName }));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const q = query.trim().toLowerCase();

  const filteredProcesses = useMemo(() => {
    if (!report) return [];
    const list = report.processes.filter((p) => {
      if (q) {
        const hay = `${p.name} ${p.exePath ?? ""} ${p.publisher ?? ""} ${p.triggerSource ?? ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      switch (procFilter) {
        case "hidden":
          return p.visibility === "hiddenTray" || p.visibility === "windowless";
        case "sessionZero":
          return p.visibility === "sessionZero";
        case "unsigned":
          return !p.protected && p.signature === "unsigned";
        case "high":
          return p.risk === "high" || p.risk === "medium";
        case "protected":
          return p.protected;
        default:
          return true;
      }
    });
    if (procSort === "default") return list;
    return [...list].sort((a, b) => {
      switch (procSort) {
        case "cpu":
          return b.cpuPct - a.cpuPct || b.cpuTimeMs - a.cpuTimeMs;
        case "ram":
          return b.memoryMb - a.memoryMb || b.cpuPct - a.cpuPct;
        case "gpu":
          return b.gpuPct - a.gpuPct || b.cpuPct - a.cpuPct;
        case "network":
          return b.netKbps - a.netKbps || b.memoryMb - a.memoryMb;
        default:
          return 0;
      }
    });
  }, [report, q, procFilter, procSort]);

  const filteredPersistence = useMemo(() => {
    if (!report) return [];
    return report.persistence.filter((item) => {
      if (q) {
        const hay = `${item.name} ${item.command} ${item.location} ${item.detail ?? ""}`.toLowerCase();
        if (!hay.includes(q)) return false;
      }
      switch (persistFilter) {
        case "high":
          return item.risk === "high" || item.risk === "medium";
        case "registry":
          return REGISTRY_KINDS.includes(item.kind);
        case "tasks":
          return item.kind === "scheduledTask";
        case "services":
          return item.kind === "nonMsService";
        case "uwp":
          return item.kind === "uwpBackground";
        case "wmi":
          return item.kind === "wmiSubscription";
        case "protected":
          return item.protected;
        default:
          return true;
      }
    });
  }, [report, q, persistFilter]);

  const summary = report?.summary;

  const isExcludedFromAutoSelect = (name: string, pathOrCmd: string) => {
    const low = `${name} ${pathOrCmd}`.toLowerCase();
    return (
      low.includes("discord") ||
      low.includes("riotclient") ||
      low.includes("valorant") ||
      low.includes("vgc") ||
      low.includes("vgk")
    );
  };

  const toggleProcSelect = (pid: number, idx: number, shiftKey: boolean) => {
    setSelectedPids((prev) => {
      const next = new Set(prev);
      if (shiftKey && lastProcIdx !== null) {
        const start = Math.min(lastProcIdx, idx);
        const end = Math.max(lastProcIdx, idx);
        for (let i = start; i <= end; i += 1) {
          const item = filteredProcesses[i];
          if (item && !item.protected) {
            next.add(item.pid);
          }
        }
      } else if (next.has(pid)) {
        next.delete(pid);
      } else {
        next.add(pid);
      }
      return next;
    });
    setLastProcIdx(idx);
  };

  const togglePersistSelect = (
    id: string,
    idx: number,
    shiftKey: boolean
  ) => {
    setSelectedPersistIds((prev) => {
      const next = new Set(prev);
      if (shiftKey && lastPersistIdx !== null) {
        const start = Math.min(lastPersistIdx, idx);
        const end = Math.max(lastPersistIdx, idx);
        for (let i = start; i <= end; i += 1) {
          const item = filteredPersistence[i];
          if (item && !item.protected && !item.readOnly) {
            next.add(item.id);
          }
        }
      } else if (next.has(id)) {
        next.delete(id);
      } else {
        next.add(id);
      }
      return next;
    });
    setLastPersistIdx(idx);
  };

  const handleAutoSelect = async (mode: "auto" | "allSafe" | "bandwidth" | "updaters") => {
    if (!report) return;
    setErr(null);
    if (mode === "allSafe") {
      setSelectedPids(
        new Set(
          report.processes
            .filter(
              (p) =>
                !p.protected &&
                !isExcludedFromAutoSelect(p.name, p.exePath ?? "")
            )
            .map((p) => p.pid)
        )
      );
      setSelectedPersistIds(
        new Set(
          report.persistence
            .filter(
              (item) =>
                item.enabled &&
                !item.protected &&
                !item.readOnly &&
                !isExcludedFromAutoSelect(item.name, item.command)
            )
            .map((item) => item.id)
        )
      );
      return;
    }

    try {
      const targets = await tauriInvoke<AutoSelectTargets>(
        "auto_select_background"
      );
      if (mode === "auto") {
        setSelectedPids(new Set(targets.safePids));
        setSelectedPersistIds(new Set(targets.safePersistenceIds));
      } else if (mode === "bandwidth") {
        setSelectedPids(new Set(targets.bandwidthPids));
      } else {
        setSelectedPids(new Set(targets.updaterPids));
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const handleBatchPauseInGame = async () => {
    if (!report || selectedPids.size === 0) return;
    setBusyId("batch");
    setErr(null);
    try {
      const nextExes = [...settings.suspendExes];
      let added = 0;
      for (const proc of report.processes) {
        if (!selectedPids.has(proc.pid) || proc.protected) continue;
        if (
          !nextExes.some((x) => x.toLowerCase() === proc.name.toLowerCase())
        ) {
          nextExes.push(proc.name);
          added += 1;
        }
      }
      const next: Settings = { ...settings, suspendExes: nextExes };
      await tauriInvoke("save_settings", { settings: next });
      onSettingsChanged(next);
      setNotice(t("batch.pausedInGameCount", { count: added }));
      setSelectedPids(new Set());
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleBatchDisableStartup = async () => {
    if (!report || selectedPersistIds.size === 0) return;
    setBusyId("batch");
    setErr(null);
    try {
      let disabled = 0;
      for (const item of report.persistence) {
        if (
          selectedPersistIds.has(item.id) &&
          item.enabled &&
          !item.protected &&
          !item.readOnly
        ) {
          await tauriInvoke("set_persistence_enabled", {
            id: item.id,
            enabled: false,
          });
          disabled += 1;
        }
      }
      await scan();
      onSnapshotsChanged();
      setNotice(t("batch.disabledCount", { count: disabled }));
      setSelectedPersistIds(new Set());
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const handleBatchRestore = async () => {
    if (!report) return;
    setBusyId("batch");
    setErr(null);
    try {
      let restored = 0;
      for (const pid of Array.from(selectedPids)) {
        if (suspendedPids.includes(pid)) {
          await tauriInvoke("resume_process_safe", { pid });
          setSuspendedPids((prev) => prev.filter((x) => x !== pid));
          restored += 1;
        }
      }
      for (const item of report.persistence) {
        if (
          selectedPersistIds.has(item.id) &&
          !item.enabled &&
          !item.protected &&
          !item.readOnly
        ) {
          await tauriInvoke("set_persistence_enabled", {
            id: item.id,
            enabled: true,
          });
          restored += 1;
        }
      }
      if (selectedPersistIds.size > 0) {
        await scan();
        onSnapshotsChanged();
      }
      setNotice(t("batch.restoredCount", { count: restored }));
      setSelectedPids(new Set());
      setSelectedPersistIds(new Set());
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
    }
  };

  const totalSelected = selectedPids.size + selectedPersistIds.size;

  return (
    <section className="fluent-card space-y-4 rounded-xl p-4">
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <Shield className="h-4 w-4 text-[var(--accent)]" />
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              {t("scanner.title")}
            </h3>
            <span className="rounded-md border border-[var(--border-subtle)] bg-white/[0.05] px-2 py-0.5 text-[10.5px] font-medium text-[var(--text-secondary)]">
              {t("scanner.userModeBadge")}
            </span>
          </div>
          <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
            {t("scanner.subtitle")}
          </p>
        </div>

        <button
          type="button"
          disabled={loading}
          onClick={() => void scan()}
          className="fluent-btn-secondary px-3 py-1.5 text-xs"
        >
          <RefreshCw className={`h-3.5 w-3.5 ${loading ? "animate-spin" : ""}`} />
          <span>{loading ? t("common.working") : t("scanner.rescan")}</span>
        </button>
      </div>

      {summary && (
        <div className="grid grid-cols-2 gap-2.5 sm:grid-cols-4 lg:grid-cols-6">
          <div className="fluent-inset rounded-lg px-3 py-2">
            <div className="text-[11px] text-[var(--text-muted)]">
              {t("scanner.statProcesses")}
            </div>
            <div className="tabular-nums text-base font-semibold text-[var(--text-primary)]">
              {summary.totalProcesses}
            </div>
          </div>
          <div className="fluent-inset rounded-lg px-3 py-2">
            <div className="text-[11px] text-[var(--text-muted)]">
              {t("scanner.statHidden")}
            </div>
            <div className="tabular-nums text-base font-semibold text-[#fcd34d]">
              {summary.hiddenOrWindowless}
            </div>
          </div>
          <div className="fluent-inset rounded-lg px-3 py-2">
            <div className="text-[11px] text-[var(--text-muted)]">
              {t("scanner.statSession0")}
            </div>
            <div className="tabular-nums text-base font-semibold text-[var(--text-primary)]">
              {summary.sessionZeroCount}
            </div>
          </div>
          <div className="fluent-inset rounded-lg px-3 py-2">
            <div className="text-[11px] text-[var(--text-muted)]">
              {t("scanner.statUnsigned")}
            </div>
            <div
              className={`tabular-nums text-base font-semibold ${
                summary.unsignedProcesses > 0
                  ? "text-[#fca5a5]"
                  : "text-[#86efac]"
              }`}
            >
              {summary.unsignedProcesses}
            </div>
          </div>
          <div className="fluent-inset rounded-lg px-3 py-2">
            <div className="text-[11px] text-[var(--text-muted)]">
              {t("scanner.statPersistence")}
            </div>
            <div className="tabular-nums text-base font-semibold text-[var(--text-primary)]">
              {summary.totalPersistence}
            </div>
          </div>
          <div className="fluent-inset rounded-lg px-3 py-2">
            <div className="text-[11px] text-[var(--text-muted)]">
              {t("scanner.statProtected")}
            </div>
            <div className="tabular-nums text-base font-semibold text-[#86efac]">
              {summary.protectedCount}
            </div>
          </div>
        </div>
      )}

      {summary && summary.wmiWarnings > 0 && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] px-3 py-2 text-xs text-[#fca5a5]">
          <FileWarning className="mt-0.5 h-4 w-4 shrink-0" />
          <span>
            {t("scanner.wmiAlert", { count: summary.wmiWarnings })}
          </span>
        </div>
      )}

      {notice && (
        <div className="rounded-lg border border-[var(--safe-border)] bg-[var(--safe-bg)] px-3 py-2 text-xs text-[#86efac]">
          {notice}
        </div>
      )}

      {err && (
        <div className="rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] px-3 py-2 font-mono text-xs text-[#fca5a5]">
          {err}
        </div>
      )}

      <div className="flex flex-wrap items-center justify-between gap-2.5">
        <div className="fluent-inset inline-flex rounded-lg p-1 text-xs">
          <button
            type="button"
            onClick={() => setTab("processes")}
            className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium transition-colors ${
              tab === "processes"
                ? "bg-white/[0.12] text-[var(--text-primary)] shadow-[var(--highlight-top)]"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <Layers className="h-3.5 w-3.5" />
            <span>{t("scanner.tabProcesses")}</span>
            <span className="tabular-nums text-[11px] opacity-80">
              {report?.processes.length ?? 0}
            </span>
          </button>
          <button
            type="button"
            onClick={() => setTab("persistence")}
            className={`inline-flex items-center gap-1.5 rounded-md px-3 py-1.5 font-medium transition-colors ${
              tab === "persistence"
                ? "bg-white/[0.12] text-[var(--text-primary)] shadow-[var(--highlight-top)]"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <Server className="h-3.5 w-3.5" />
            <span>{t("scanner.tabPersistence")}</span>
            <span className="tabular-nums text-[11px] opacity-80">
              {report?.persistence.length ?? 0}
            </span>
          </button>
        </div>

        <div className="relative min-w-[210px] flex-1 sm:max-w-xs">
          <Search className="pointer-events-none absolute left-2.5 top-1/2 h-3.5 w-3.5 -translate-y-1/2 text-[var(--text-muted)]" />
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t("scanner.searchPlaceholder")}
            aria-label={t("scanner.searchPlaceholder")}
            className="fluent-input w-full py-1.5 pl-8 pr-3 text-xs"
          />
        </div>
      </div>

      <div className="flex flex-wrap items-center gap-1.5 text-[11.5px]">
        <button
          type="button"
          onClick={() => void handleAutoSelect("auto")}
          className="fluent-btn-secondary px-2.5 py-1 text-[11.5px]"
        >
          <CheckSquare className="h-3.5 w-3.5 text-[var(--accent)]" />
          <span>{t("batch.autoSelect")}</span>
        </button>
        <button
          type="button"
          onClick={() => void handleAutoSelect("allSafe")}
          className="fluent-btn-secondary px-2.5 py-1 text-[11.5px]"
        >
          <span>{t("batch.allSafe")}</span>
        </button>
        <button
          type="button"
          onClick={() => void handleAutoSelect("bandwidth")}
          className="fluent-btn-secondary px-2.5 py-1 text-[11.5px]"
        >
          <span>{t("batch.bandwidth")}</span>
        </button>
        <button
          type="button"
          onClick={() => void handleAutoSelect("updaters")}
          className="fluent-btn-secondary px-2.5 py-1 text-[11.5px]"
        >
          <span>{t("batch.updaters")}</span>
        </button>
        {totalSelected > 0 && (
          <button
            type="button"
            onClick={() => {
              setSelectedPids(new Set());
              setSelectedPersistIds(new Set());
            }}
            className="fluent-btn-secondary px-2.5 py-1 text-[11.5px]"
          >
            <X className="h-3.5 w-3.5" />
            <span>{t("batch.clear")}</span>
          </button>
        )}
      </div>

      {tab === "processes" && (
        <div className="space-y-3">
          <div className="flex flex-wrap gap-1.5 text-[11.5px]">
            {(
              [
                "all",
                "high",
                "hidden",
                "sessionZero",
                "unsigned",
                "protected",
              ] as ProcFilter[]
            ).map((f) => (
              <button
                key={f}
                type="button"
                onClick={() => setProcFilter(f)}
                className={`rounded-md border px-2.5 py-1 font-medium transition-colors ${
                  procFilter === f
                    ? "border-[var(--accent-border)] bg-white/[0.12] text-[var(--text-primary)]"
                    : "border-[var(--border-subtle)] bg-white/[0.03] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                {t(`scanner.procFilter.${f}`)}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-[11.5px]">
            <span className="mr-1 font-medium text-[var(--text-muted)]">
              {t("scanner.sortLabel")}:
            </span>
            {(["default", "cpu", "ram", "gpu", "network"] as ProcSort[]).map(
              (s) => (
                <button
                  key={s}
                  type="button"
                  onClick={() => setProcSort(s)}
                  className={`rounded-md border px-2.5 py-1 font-medium transition-colors ${
                    procSort === s
                      ? "border-[var(--accent-border)] bg-[var(--accent)] text-[var(--accent-on)] font-semibold"
                      : "border-[var(--border-subtle)] bg-white/[0.03] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  {t(`scanner.sort.${s}`)}
                </button>
              )
            )}
          </div>

          <div className="max-h-[460px] space-y-2 overflow-y-auto pr-1.5">
            {filteredProcesses.length === 0 ? (
              <div className="fluent-inset rounded-lg p-4 text-center text-xs text-[var(--text-muted)]">
                {t("scanner.empty")}
              </div>
            ) : (
              filteredProcesses.map((proc, idx) => {
                const isSuspended = suspendedPids.includes(proc.pid);
                const inGameMode = settings.suspendExes.some(
                  (x) => x.toLowerCase() === proc.name.toLowerCase()
                );
                const isSelected = selectedPids.has(proc.pid);
                return (
                  <div
                    key={`${proc.pid}-${proc.name}`}
                    onClick={(e) => {
                      if (
                        proc.protected ||
                        (e.target as HTMLElement).closest("button,input")
                      ) {
                        return;
                      }
                      toggleProcSelect(proc.pid, idx, e.shiftKey);
                    }}
                    className={`fluent-inset flex flex-col justify-between gap-2.5 rounded-lg px-3.5 py-2.5 text-xs sm:flex-row sm:items-center ${
                      isSelected ? "border-[var(--accent-border)] bg-white/[0.06]" : ""
                    }`}
                  >
                    <div className="min-w-0 flex items-start gap-2.5">
                      <input
                        type="checkbox"
                        checked={isSelected}
                        disabled={proc.protected}
                        aria-label={proc.name}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (!proc.protected) {
                            toggleProcSelect(proc.pid, idx, e.shiftKey);
                          }
                        }}
                        onChange={() => {}}
                        className="mt-0.5 h-4 w-4 shrink-0 rounded border-white/30 bg-black accent-white disabled:cursor-not-allowed disabled:opacity-40"
                      />
                      <div className="min-w-0 space-y-1">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="font-semibold text-[var(--text-primary)]">
                          {proc.name}
                        </span>
                        <span className="tabular-nums rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10.5px] text-[var(--text-secondary)]">
                          PID {proc.pid}
                        </span>
                        <RiskBadge risk={proc.risk} />
                        <span className="inline-flex items-center gap-1 rounded border border-[var(--border-subtle)] bg-white/[0.04] px-1.5 py-0.5 text-[10.5px] text-[#d4d4dc]">
                          {(proc.visibility === "hiddenTray" ||
                            proc.visibility === "windowless") && (
                            <EyeOff className="h-3 w-3 text-[#fcd34d]" />
                          )}
                          <span>{t(`scanner.visibility.${proc.visibility}`)}</span>
                        </span>
                        <span
                          className={`inline-flex items-center gap-1 rounded border px-1.5 py-0.5 text-[10.5px] ${
                            proc.signature === "unsigned"
                              ? "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[#fca5a5]"
                              : proc.signature === "microsoft" ||
                                  proc.signature === "verified"
                                ? "border-[var(--safe-border)] bg-[var(--safe-bg)] text-[#86efac]"
                                : "border-[var(--border-subtle)] bg-white/[0.04] text-[#b4b4bc]"
                          }`}
                        >
                          {(proc.signature === "microsoft" ||
                            proc.signature === "verified") && (
                            <ShieldCheck className="h-3 w-3" />
                          )}
                          <span>{t(`scanner.sig.${proc.signature}`)}</span>
                        </span>
                      </div>

                      <div className="tabular-nums flex flex-wrap items-center gap-x-3 gap-y-0.5 text-[11px] text-[var(--text-secondary)]">
                        <span
                          className={
                            procSort === "cpu"
                              ? "font-semibold text-[var(--accent)]"
                              : ""
                          }
                        >
                          CPU:{" "}
                          <strong className="text-[var(--text-primary)]">
                            {proc.cpuPct.toFixed(1)}%
                          </strong>
                        </span>
                        <span
                          className={
                            procSort === "ram"
                              ? "font-semibold text-[var(--accent)]"
                              : ""
                          }
                        >
                          RAM:{" "}
                          <strong className="text-[var(--text-primary)]">
                            {proc.memoryMb} MB
                          </strong>
                        </span>
                        <span
                          className={
                            procSort === "gpu"
                              ? "font-semibold text-[var(--accent)]"
                              : ""
                          }
                        >
                          GPU:{" "}
                          <strong className="text-[var(--text-primary)]">
                            {proc.gpuPct.toFixed(1)}%
                          </strong>
                        </span>
                        <span
                          className={
                            procSort === "network"
                              ? "font-semibold text-[var(--accent)]"
                              : ""
                          }
                        >
                          {t("scanner.netShort")}:{" "}
                          <strong className="text-[var(--text-primary)]">
                            {proc.netKbps >= 1024
                              ? `${(proc.netKbps / 1024).toFixed(1)} MB/s`
                              : `${proc.netKbps.toFixed(0)} KB/s`}
                          </strong>
                        </span>
                        <span>Session: {proc.sessionId}</span>
                        {proc.publisher && (
                          <span className="truncate">{proc.publisher}</span>
                        )}
                        {proc.triggerSource && (
                          <span className="inline-flex items-center gap-1 font-mono text-[10.5px] text-[#fcd34d]">
                            <Terminal className="h-3 w-3 shrink-0" />
                            <span className="truncate">{proc.triggerSource}</span>
                          </span>
                        )}
                      </div>

                      {proc.exePath && (
                        <p className="truncate font-mono text-[10.5px] text-[var(--text-muted)]">
                          {proc.exePath}
                        </p>
                      )}
                      </div>
                    </div>

                    <div className="flex shrink-0 flex-wrap items-center justify-end gap-2">
                      {proc.protected ? (
                        <span className="inline-flex items-center gap-1.5 rounded-md border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2.5 py-1 text-[11px] font-medium text-[#86efac]">
                          <Lock className="h-3 w-3" />
                          <span>{t("scanner.protectedReadOnly")}</span>
                        </span>
                      ) : (
                        <>
                          <button
                            type="button"
                            disabled={busyId === `pid:${proc.pid}`}
                            onClick={() => void handleSuspendToggle(proc)}
                            className="fluent-btn-secondary px-2.5 py-1 text-[11px]"
                          >
                            {isSuspended ? (
                              <>
                                <Play className="h-3 w-3 text-[#86efac]" />
                                <span>{t("scanner.resume")}</span>
                              </>
                            ) : (
                              <>
                                <Pause className="h-3 w-3 text-[#fcd34d]" />
                                <span>{t("scanner.suspend")}</span>
                              </>
                            )}
                          </button>
                          <button
                            type="button"
                            disabled={inGameMode}
                            onClick={() => void handleAddToGameMode(proc.name)}
                            className="fluent-btn-secondary px-2.5 py-1 text-[11px]"
                          >
                            <PlusCircle className="h-3 w-3 text-[var(--accent)]" />
                            <span>
                              {inGameMode
                                ? t("scanner.inGameMode")
                                : t("scanner.addGameMode")}
                            </span>
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                );
              })
            )}
          </div>
        </div>
      )}

      {tab === "persistence" && (
        <div className="space-y-3">
          <div className="flex flex-wrap gap-1.5 text-[11.5px]">
            {(
              [
                "all",
                "high",
                "registry",
                "tasks",
                "services",
                "uwp",
                "wmi",
                "protected",
              ] as PersistFilter[]
            ).map((f) => (
              <button
                key={f}
                type="button"
                onClick={() => setPersistFilter(f)}
                className={`rounded-md border px-2.5 py-1 font-medium transition-colors ${
                  persistFilter === f
                    ? "border-[var(--accent-border)] bg-white/[0.12] text-[var(--text-primary)]"
                    : "border-[var(--border-subtle)] bg-white/[0.03] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                {t(`scanner.persistFilter.${f}`)}
              </button>
            ))}
          </div>

          <div className="flex flex-wrap items-center gap-1.5 text-[11.5px]">
            <span className="mr-1 font-medium text-[var(--text-muted)]">
              {t("scanner.sortLabel")}:
            </span>
            {(["default", "cpu", "ram", "gpu", "network"] as ProcSort[]).map(
              (s) => (
                <button
                  key={s}
                  type="button"
                  onClick={() => setProcSort(s)}
                  className={`rounded-md border px-2.5 py-1 font-medium transition-colors ${
                    procSort === s
                      ? "border-[var(--accent-border)] bg-[var(--accent)] text-[var(--accent-on)] font-semibold"
                      : "border-[var(--border-subtle)] bg-white/[0.03] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  {t(`scanner.sort.${s}`)}
                </button>
              )
            )}
          </div>

          <div className="max-h-[460px] space-y-2 overflow-y-auto pr-1.5">
            {filteredPersistence.length === 0 ? (
              <div className="fluent-inset rounded-lg p-4 text-center text-xs text-[var(--text-muted)]">
                {t("scanner.empty")}
              </div>
            ) : (
              filteredPersistence.map((item, idx) => {
                const locked = item.protected || item.readOnly;
                const isSelected = selectedPersistIds.has(item.id);
                return (
                  <div
                    key={item.id}
                    onClick={(e) => {
                      if (
                        locked ||
                        (e.target as HTMLElement).closest("button,input")
                      ) {
                        return;
                      }
                      togglePersistSelect(item.id, idx, e.shiftKey);
                    }}
                    className={`fluent-inset flex flex-col justify-between gap-2.5 rounded-lg px-3.5 py-2.5 text-xs sm:flex-row sm:items-center ${
                      isSelected ? "border-[var(--accent-border)] bg-white/[0.06]" : ""
                    }`}
                  >
                    <div className="min-w-0 flex items-start gap-2.5">
                      <input
                        type="checkbox"
                        checked={isSelected}
                        disabled={locked}
                        aria-label={item.name}
                        onClick={(e) => {
                          e.stopPropagation();
                          if (!locked) {
                            togglePersistSelect(item.id, idx, e.shiftKey);
                          }
                        }}
                        onChange={() => {}}
                        className="mt-0.5 h-4 w-4 shrink-0 rounded border-white/30 bg-black accent-white disabled:cursor-not-allowed disabled:opacity-40"
                      />
                      <div className="min-w-0 space-y-1">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="font-semibold text-[var(--text-primary)]">
                        {item.name}
                      </span>
                      <RiskBadge risk={item.risk} />
                      <span className="rounded border border-[var(--border-subtle)] bg-white/[0.05] px-1.5 py-0.5 text-[10.5px] text-[#d4d4dc]">
                        {t(`scanner.kind.${item.kind}`)}
                      </span>
                      {item.detail && (
                        <span className="rounded bg-white/[0.04] px-1.5 py-0.5 text-[10.5px] text-[var(--text-secondary)]">
                          {item.detail}
                        </span>
                      )}
                    </div>
                    <p className="truncate font-mono text-[10.5px] text-[var(--text-secondary)]">
                      {item.location}
                    </p>
                    {item.command && (
                      <p className="truncate font-mono text-[10.5px] text-[var(--text-muted)]">
                        {item.command}
                      </p>
                    )}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center justify-end gap-2.5">
                    {item.protected ? (
                      <span className="inline-flex items-center gap-1.5 rounded-md border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2.5 py-1 text-[11px] font-medium text-[#86efac]">
                        <Lock className="h-3 w-3" />
                        <span>{t("scanner.protectedReadOnly")}</span>
                      </span>
                    ) : item.readOnly ? (
                      <span className="inline-flex items-center gap-1.5 rounded-md border border-[var(--danger-border)] bg-[var(--danger-bg)] px-2.5 py-1 text-[11px] font-medium text-[#fca5a5]">
                        <AlertTriangle className="h-3 w-3" />
                        <span>{t("scanner.readOnlyWarning")}</span>
                      </span>
                    ) : (
                      <>
                        <span className="text-[11px] text-[var(--text-secondary)]">
                          {item.enabled
                            ? t("common.enabled")
                            : t("common.disabled")}
                        </span>
                        <button
                          type="button"
                          role="switch"
                          aria-checked={item.enabled}
                          aria-label={item.name}
                          data-checked={item.enabled ? "true" : "false"}
                          disabled={busyId === item.id}
                          onClick={() => void handleTogglePersistence(item)}
                          className="fluent-switch"
                        >
                          <span className="fluent-switch-thumb" />
                        </button>
                      </>
                    )}
                  </div>
                </div>
                );
              })
            )}
          </div>
        </div>
      )}

      {totalSelected > 0 && (
        <div className="fluent-card sticky bottom-3 z-20 flex flex-wrap items-center justify-between gap-2.5 rounded-xl border-[var(--accent-border)] bg-[#0c0d10]/95 px-4 py-2.5 shadow-xl backdrop-blur-md">
          <span className="tabular-nums text-xs font-semibold text-[var(--text-primary)]">
            {t("batch.selectedCount", { count: totalSelected })}
          </span>
          <div className="flex flex-wrap items-center gap-2">
            {selectedPids.size > 0 && (
              <button
                type="button"
                disabled={busyId === "batch"}
                onClick={() => void handleBatchPauseInGame()}
                className="fluent-btn-primary px-3 py-1.5 text-xs"
              >
                <Pause className="h-3.5 w-3.5" />
                <span>{t("batch.pauseInGame")}</span>
              </button>
            )}
            {selectedPersistIds.size > 0 && (
              <button
                type="button"
                disabled={busyId === "batch"}
                onClick={() => void handleBatchDisableStartup()}
                className="fluent-btn-secondary px-3 py-1.5 text-xs"
              >
                <Shield className="h-3.5 w-3.5" />
                <span>{t("batch.disableStartup")}</span>
              </button>
            )}
            <button
              type="button"
              disabled={busyId === "batch"}
              onClick={() => void handleBatchRestore()}
              className="fluent-btn-secondary px-3 py-1.5 text-xs"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              <span>{t("batch.restore")}</span>
            </button>
          </div>
        </div>
      )}
    </section>
  );
}
