import { useState } from "react";
import {
  Activity,
  AlertCircle,
  CheckCircle2,
  Cpu,
  HardDrive,
  Laptop,
  MemoryStick,
  Monitor as MonitorIcon,
  PcCase,
  RefreshCw,
  Rocket,
  ShieldCheck,
  Wrench,
} from "lucide-react";
import { motion } from "motion/react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { tauriInvoke } from "../lib/tauri";
import {
  Benchmark,
  BenchmarkReport,
  HardwareProfile,
  NetworkDiagnosticReport,
  NetworkFixReport,
  SmartBoostReport,
} from "../types";

interface HomeProps {
  profile: HardwareProfile | null;
  hwLoading: boolean;
  hwError: string | null;
  onChanged: () => void;
}

function formatGb(bytes: number): string {
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

export default function Home({
  profile,
  hwLoading,
  hwError,
  onChanged,
}: HomeProps) {
  const { t } = useTranslation();
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [netBusy, setNetBusy] = useState<"check" | "fix" | null>(null);
  const [netDiag, setNetDiag] = useState<NetworkDiagnosticReport | null>(null);
  const [netFixMsg, setNetFixMsg] = useState<string | null>(null);
  const [stageIndex, setStageIndex] = useState<number>(0);
  const [stage, setStage] = useState<string | null>(null);
  const [report, setReport] = useState<SmartBoostReport | null>(null);
  const [benchReport, setBenchReport] = useState<BenchmarkReport | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const runSmartBoost = async () => {
    setConfirmOpen(false);
    setBusy(true);
    setErr(null);
    setBenchReport(null);
    try {
      setStageIndex(1);
      setStage(t("home.stageBefore"));
      const before = await tauriInvoke<Benchmark>("capture_benchmark", {
        seconds: 5,
      });

      setStageIndex(2);
      setStage(t("home.stageBoost"));
      const boostRes = await tauriInvoke<SmartBoostReport>("smart_boost");
      setReport(boostRes);
      onChanged();

      setStageIndex(3);
      setStage(t("home.stageAfter"));
      const after = await tauriInvoke<Benchmark>("capture_benchmark", {
        seconds: 5,
      });

      const saved = await tauriInvoke<BenchmarkReport>(
        "save_benchmark_report",
        {
          before,
          after,
          smartBoost: boostRes,
        }
      );
      setBenchReport(saved);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setStageIndex(0);
      setStage(null);
      setBusy(false);
    }
  };

  const runQuickNetworkCheck = async () => {
    setNetBusy("check");
    setErr(null);
    setNetFixMsg(null);
    try {
      setNetDiag(await tauriInvoke<NetworkDiagnosticReport>("network_check"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setNetBusy(null);
    }
  };

  const runQuickFixNetwork = async () => {
    setNetBusy("fix");
    setErr(null);
    try {
      const fix = await tauriInvoke<NetworkFixReport>("fix_network", {
        resetStack: false,
      });
      setNetFixMsg(
        fix.pausedNames.length > 0
          ? t("networkTools.pausedHogs", { list: fix.pausedNames.join(", ") })
          : t("networkTools.fixComplete")
      );
      setNetDiag(await tauriInvoke<NetworkDiagnosticReport>("network_check"));
      onChanged();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setNetBusy(null);
    }
  };

  return (
    <div className="space-y-6">
      <section className="fluent-card relative overflow-hidden rounded-xl p-6">
        <div
          aria-hidden="true"
          className="pointer-events-none absolute inset-x-0 top-0 h-px bg-gradient-to-r from-transparent via-[var(--accent)]/60 to-transparent"
        />

        <div className="flex flex-col justify-between gap-5 sm:flex-row sm:items-center">
          <div className="space-y-2">
            <div className="inline-flex items-center gap-1.5 rounded-full border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--safe-text)]">
              <ShieldCheck className="h-3.5 w-3.5" />
              <span>{busy ? t("home.optimizingStatus") : t("home.readyStatus")}</span>
            </div>
            <h2 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
              {t("home.smartBoost")}
            </h2>
            <p className="max-w-2xl text-[13px] leading-relaxed text-[var(--text-secondary)]">
              {t("home.smartBoostDesc")}
            </p>
          </div>

          <div className="flex shrink-0 flex-wrap items-center gap-2">
            <button
              type="button"
              disabled={busy || netBusy !== null}
              onClick={() => void runQuickNetworkCheck()}
              className="fluent-btn-secondary px-3.5 py-2.5 text-xs"
            >
              <Activity
                className={`h-3.5 w-3.5 ${netBusy === "check" ? "animate-pulse" : ""}`}
              />
              <span>{t("networkTools.networkCheck")}</span>
            </button>
            <button
              type="button"
              disabled={busy || netBusy !== null}
              onClick={() => void runQuickFixNetwork()}
              className="fluent-btn-secondary px-3.5 py-2.5 text-xs"
            >
              <Wrench
                className={`h-3.5 w-3.5 ${netBusy === "fix" ? "animate-spin" : ""}`}
              />
              <span>{t("networkTools.fixNetwork")}</span>
            </button>
            <button
              type="button"
              disabled={busy}
              onClick={() => setConfirmOpen(true)}
              className="fluent-btn-primary shrink-0 px-5 py-2.5 text-sm"
            >
              <Rocket className="h-4 w-4" />
              <span>{busy ? stage ?? t("common.working") : t("home.smartBoost")}</span>
            </button>
          </div>
        </div>

        {(netDiag || netFixMsg) && (
          <div className="fluent-inset mt-4 flex flex-wrap items-center justify-between gap-2 rounded-lg px-3.5 py-2.5 text-xs">
            {netDiag && (
              <div className="flex flex-wrap items-center gap-3">
                <span className="font-semibold text-[var(--text-primary)]">
                  {t(`networkTools.verdictTitle.${netDiag.verdict}`)}
                </span>
                <span className="tabular-nums text-[var(--text-secondary)]">
                  {t("networkTools.gateway")}:{" "}
                  {netDiag.gatewayStats.avgMs !== null
                    ? `${netDiag.gatewayStats.avgMs.toFixed(1)} ms`
                    : "--"}{" "}
                  | {t("networkTools.external")}:{" "}
                  {netDiag.externalStats.avgMs !== null
                    ? `${netDiag.externalStats.avgMs.toFixed(1)} ms`
                    : "--"}{" "}
                  ({netDiag.externalStats.lossPct.toFixed(0)}%)
                </span>
              </div>
            )}
            {netFixMsg && (
              <span className="text-[var(--safe-text)]">{netFixMsg}</span>
            )}
          </div>
        )}

        {busy && (
          <div className="fluent-inset mt-5 space-y-2.5 rounded-lg p-3.5">
            <div className="flex items-center justify-between text-xs">
              <span className="font-medium text-[var(--accent)]">
                {stage ?? t("common.working")}
              </span>
              <span className="tabular-nums text-[var(--text-muted)]">
                {stageIndex} / 3
              </span>
            </div>
            <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.08]">
              <motion.div
                className="h-full origin-left rounded-full bg-[var(--accent)]"
                initial={{ scaleX: 0 }}
                animate={{ scaleX: Math.max(0.15, stageIndex / 3) }}
                transition={{ duration: 0.28, ease: [0.16, 1, 0.3, 1] }}
              />
            </div>
          </div>
        )}

        {err && (
          <div className="mt-4 flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] p-3 font-mono text-xs text-[var(--danger-text)]">
            <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
            <span>{err}</span>
          </div>
        )}

        {report && (
          <div className="fluent-inset mt-5 space-y-3.5 rounded-lg p-4 text-sm">
            <div className="flex items-center gap-2">
              <CheckCircle2 className="h-4 w-4 text-[var(--safe-text)]" />
              <h3 className="font-semibold text-[var(--text-primary)]">
                {t("home.resultTitle")}
              </h3>
            </div>
            <div className="grid grid-cols-3 gap-3 text-center">
              <div className="rounded-lg bg-white/[0.04] p-3">
                <div className="tabular-nums text-xl font-semibold text-[var(--safe-text)]">
                  {report.applied.length}
                </div>
                <div className="mt-0.5 text-xs text-[var(--text-muted)]">
                  {t("home.appliedCount")}
                </div>
              </div>
              <div className="rounded-lg bg-white/[0.04] p-3">
                <div className="tabular-nums text-xl font-semibold text-[var(--text-primary)]">
                  {report.already.length}
                </div>
                <div className="mt-0.5 text-xs text-[var(--text-muted)]">
                  {t("home.alreadyCount")}
                </div>
              </div>
              <div className="rounded-lg bg-white/[0.04] p-3">
                <div className="tabular-nums text-xl font-semibold text-[var(--danger-text)]">
                  {report.failed.length}
                </div>
                <div className="mt-0.5 text-xs text-[var(--text-muted)]">
                  {t("home.failedCount")}
                </div>
              </div>
            </div>
            {report.rebootRequired && (
              <div className="flex items-center gap-2 text-xs text-[var(--expert-text)]">
                <RefreshCw className="h-3.5 w-3.5 shrink-0" />
                <span>{t("home.rebootNotice")}</span>
              </div>
            )}
            {report.failed.length > 0 && (
              <ul className="space-y-1 font-mono text-xs text-[var(--danger-text)]">
                {report.failed.map(([id, msg]) => (
                  <li key={id}>
                    {id}: {msg}
                  </li>
                ))}
              </ul>
            )}
          </div>
        )}

        {benchReport && (
          <div className="fluent-inset mt-4 space-y-2.5 rounded-lg p-4">
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              {t("home.beforeAfterTitle")}
            </h3>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-[var(--border-subtle)] text-[var(--text-muted)]">
                  <tr>
                    <th className="py-2 pr-4 font-medium">{t("home.metric")}</th>
                    <th className="py-2 pr-4 font-medium">{t("home.before")}</th>
                    <th className="py-2 font-medium">{t("home.after")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-[var(--border-subtle)]">
                  {benchReport.deltas.map((d) => (
                    <tr key={d.metric}>
                      <td className="py-2 pr-4 text-[var(--text-secondary)]">
                        {t(`delta.${d.metric}`)}
                      </td>
                      <td className="tabular-nums py-2 pr-4 font-mono text-[var(--text-muted)]">
                        {d.before.toFixed(2)}
                      </td>
                      <td
                        className={`tabular-nums py-2 font-mono font-semibold ${
                          d.better
                            ? "text-[var(--safe-text)]"
                            : "text-[var(--text-primary)]"
                        }`}
                      >
                        {d.after.toFixed(2)}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </div>
        )}
      </section>

      <section className="space-y-3">
        <div>
          <h2 className="text-base font-semibold text-[var(--text-primary)]">
            {t("hw.title")}
          </h2>
          <p className="text-xs text-[var(--text-muted)]">
            {t("home.hwSummarySubtitle")}
          </p>
        </div>

        {hwLoading && (
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            {[0, 1, 2].map((idx) => (
              <div
                key={idx}
                className="fluent-card h-24 animate-pulse rounded-xl p-4"
              />
            ))}
          </div>
        )}

        {!hwLoading && hwError && (
          <div className="rounded-xl border border-[var(--danger-border)] bg-[var(--danger-bg)] p-4 text-sm text-[var(--danger-text)]">
            <p className="font-semibold">{t("hw.error")}</p>
            <p className="mt-1 font-mono text-xs">{hwError}</p>
          </div>
        )}

        {!hwLoading && !hwError && profile && (
          <div className="grid gap-3 sm:grid-cols-2 lg:grid-cols-3">
            <div className="fluent-card rounded-xl p-4 space-y-2">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("hw.formFactor")}</span>
                {profile.formFactor === "Laptop" ? (
                  <Laptop className="h-4 w-4 text-[var(--accent)]" />
                ) : (
                  <PcCase className="h-4 w-4 text-[var(--accent)]" />
                )}
              </div>
              <div className="text-base font-semibold text-[var(--text-primary)]">
                {profile.formFactor === "Laptop"
                  ? t("hw.laptop")
                  : t("hw.desktop")}
              </div>
            </div>

            <div className="fluent-card rounded-xl p-4 space-y-2">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("hw.ram")}</span>
                <MemoryStick className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <div className="tabular-nums text-base font-semibold text-[var(--text-primary)]">
                {formatGb(profile.totalMemoryBytes)}
              </div>
            </div>

            <div className="fluent-card rounded-xl p-4 space-y-2 sm:col-span-2 lg:col-span-1">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("hw.cpu")}</span>
                <Cpu className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <div className="truncate text-sm font-semibold text-[var(--text-primary)]">
                {profile.cpu.model || profile.cpu.vendor}
              </div>
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="tabular-nums rounded border border-[var(--border-subtle)] bg-white/[0.04] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                  {profile.cpu.cores}C / {profile.cpu.threads}T
                </span>
                {profile.cpu.intelHybrid && (
                  <span className="rounded border border-[var(--accent-border)] bg-[var(--accent-subtle)] px-2 py-0.5 text-[11px] text-[var(--accent)]">
                    {t("hw.hybrid")}
                  </span>
                )}
                {profile.cpu.amdX3d && (
                  <span className="rounded border border-[var(--expert-border)] bg-[var(--expert-bg)] px-2 py-0.5 text-[11px] text-[var(--expert-text)]">
                    {t("hw.x3d")}
                  </span>
                )}
                {profile.cpu.amdMultiCcd && (
                  <span className="rounded border border-[var(--border-default)] bg-white/[0.06] px-2 py-0.5 text-[11px] text-[var(--text-primary)]">
                    {t("hw.multiCcd")}
                  </span>
                )}
              </div>
            </div>

            <div className="fluent-card rounded-xl p-4 space-y-2.5 sm:col-span-2 lg:col-span-2">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("hw.gpu")}</span>
                <MonitorIcon className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <ul className="space-y-1.5">
                {profile.gpus.map((gpu, idx) => (
                  <li
                    key={idx}
                    className="flex items-center gap-2 text-sm text-[var(--text-primary)]"
                  >
                    <span className="rounded border border-[var(--border-default)] bg-white/[0.05] px-2 py-0.5 text-[11px] font-medium text-[var(--text-secondary)]">
                      {gpu.vendor}
                    </span>
                    <span className="truncate font-medium">{gpu.name}</span>
                  </li>
                ))}
              </ul>
            </div>

            <div className="fluent-card rounded-xl p-4 space-y-2.5 sm:col-span-2 lg:col-span-1">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("hw.disks")}</span>
                <HardDrive className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <ul className="space-y-1.5">
                {profile.disks.map((disk, idx) => (
                  <li
                    key={idx}
                    className="flex items-center justify-between gap-2 text-xs text-[var(--text-primary)]"
                  >
                    <div className="flex min-w-0 items-center gap-2">
                      <span className="shrink-0 rounded border border-[var(--accent-border)] bg-[var(--accent-subtle)] px-1.5 py-0.5 text-[10px] font-semibold text-[var(--accent)]">
                        {disk.kind}
                      </span>
                      <span className="truncate">{disk.name}</span>
                    </div>
                    <span className="tabular-nums shrink-0 text-[var(--text-muted)]">
                      {formatGb(disk.sizeBytes)}
                    </span>
                  </li>
                ))}
              </ul>
            </div>
          </div>
        )}
      </section>

      <ConfirmModal
        open={confirmOpen}
        title={t("home.smartConfirmTitle")}
        body={t("home.smartConfirmBody")}
        onConfirm={runSmartBoost}
        onCancel={() => setConfirmOpen(false)}
      />
    </div>
  );
}
