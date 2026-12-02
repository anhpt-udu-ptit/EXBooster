import { useState } from "react";
import {
  Activity,
  AlertTriangle,
  CheckCircle2,
  Globe,
  RefreshCw,
  Router,
  ShieldCheck,
  Wifi,
  Wrench,
  Zap,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { tauriInvoke } from "../lib/tauri";
import {
  AutoDnsReport,
  NetworkDiagnosticReport,
  NetworkFixReport,
  Settings,
} from "../types";
import ConfirmModal from "./ConfirmModal";

interface NetworkToolsProps {
  settings: Settings;
  onSettingsChanged: (s: Settings) => void;
  onSnapshotsChanged: () => void;
}

function fmtMs(v: number | null): string {
  return v !== null ? `${v.toFixed(1)} ms` : "--";
}

export default function NetworkTools({
  settings,
  onSettingsChanged,
  onSnapshotsChanged,
}: NetworkToolsProps) {
  const { t } = useTranslation();
  const [diag, setDiag] = useState<NetworkDiagnosticReport | null>(null);
  const [autoDnsRep, setAutoDnsRep] = useState<AutoDnsReport | null>(null);
  const [fixRep, setFixRep] = useState<NetworkFixReport | null>(null);
  const [resetStack, setResetStack] = useState(false);
  const [confirmResetOpen, setConfirmResetOpen] = useState(false);
  const [busyOp, setBusyOp] = useState<"check" | "fix" | "dns" | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const runCheck = async () => {
    setBusyOp("check");
    setErr(null);
    try {
      setDiag(await tauriInvoke<NetworkDiagnosticReport>("network_check"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyOp(null);
    }
  };

  const runFix = async (withStackReset: boolean) => {
    setConfirmResetOpen(false);
    setBusyOp("fix");
    setErr(null);
    try {
      const rep = await tauriInvoke<NetworkFixReport>("fix_network", {
        resetStack: withStackReset,
      });
      setFixRep(rep);
      const updated = await tauriInvoke<Settings>("get_settings");
      onSettingsChanged(updated);
      onSnapshotsChanged();
      setDiag(await tauriInvoke<NetworkDiagnosticReport>("network_check"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyOp(null);
    }
  };

  const runAutoDns = async () => {
    setBusyOp("dns");
    setErr(null);
    try {
      const rep = await tauriInvoke<AutoDnsReport>("auto_dns");
      setAutoDnsRep(rep);
      if (rep.applied) {
        onSettingsChanged({ ...settings, dnsProvider: rep.chosen });
        onSnapshotsChanged();
      }
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyOp(null);
    }
  };

  const verdictStyle =
    diag?.verdict === "healthy"
      ? "border-[var(--safe-border)] bg-[var(--safe-bg)] text-[var(--safe-text)]"
      : diag?.verdict === "ispOrGameServer"
        ? "border-[var(--expert-border)] bg-[var(--expert-bg)] text-[var(--expert-text)]"
        : "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[var(--danger-text)]";

  return (
    <section className="fluent-card space-y-4 rounded-xl p-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="space-y-0.5">
          <div className="flex items-center gap-2">
            <ShieldCheck className="h-4 w-4 text-[var(--accent)]" />
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              {t("networkTools.title")}
            </h3>
            <span className="rounded-md border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2 py-0.5 text-[10.5px] font-medium text-[var(--safe-text)]">
              {t("gamemode.valorantReady")}
            </span>
          </div>
          <p className="text-xs text-[var(--text-muted)]">
            {t("networkTools.subtitle")}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <label className="fluent-inset inline-flex cursor-pointer items-center gap-2 rounded-lg px-2.5 py-1.5 text-xs text-[var(--text-secondary)]">
            <input
              type="checkbox"
              checked={resetStack}
              onChange={(e) => setResetStack(e.target.checked)}
              className="h-3.5 w-3.5 rounded border-white/30 bg-black accent-white"
            />
            <span>{t("networkTools.resetStack")}</span>
          </label>

          <button
            type="button"
            disabled={busyOp !== null}
            onClick={() => void runCheck()}
            className="fluent-btn-secondary px-3 py-1.5 text-xs"
          >
            <Activity
              className={`h-3.5 w-3.5 ${busyOp === "check" ? "animate-pulse" : ""}`}
            />
            <span>{t("networkTools.networkCheck")}</span>
          </button>

          <button
            type="button"
            disabled={busyOp !== null}
            onClick={() => void runAutoDns()}
            className="fluent-btn-secondary px-3 py-1.5 text-xs"
          >
            <Zap
              className={`h-3.5 w-3.5 ${busyOp === "dns" ? "animate-pulse" : ""}`}
            />
            <span>{t("networkTools.autoDns")}</span>
          </button>

          <button
            type="button"
            disabled={busyOp !== null}
            onClick={() => {
              if (resetStack) {
                setConfirmResetOpen(true);
              } else {
                void runFix(false);
              }
            }}
            className="fluent-btn-primary px-3.5 py-1.5 text-xs"
          >
            {busyOp === "fix" ? (
              <RefreshCw className="h-3.5 w-3.5 animate-spin" />
            ) : (
              <Wrench className="h-3.5 w-3.5" />
            )}
            <span>{t("networkTools.fixNetwork")}</span>
          </button>
        </div>
      </div>

      {err && (
        <div className="rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] px-3.5 py-2 font-mono text-xs text-[var(--danger-text)]">
          {err}
        </div>
      )}

      {fixRep && (
        <div className="rounded-lg border border-[var(--safe-border)] bg-[var(--safe-bg)] px-3.5 py-2.5 text-xs text-[var(--safe-text)]">
          <div className="flex flex-wrap items-center justify-between gap-2 font-medium">
            <span className="inline-flex items-center gap-1.5">
              <CheckCircle2 className="h-3.5 w-3.5" />
              {t("networkTools.fixComplete")}
            </span>
            <span className="font-mono text-[11px] opacity-85">
              {fixRep.steps.join(" / ")}
            </span>
          </div>
          {fixRep.pausedNames.length > 0 && (
            <p className="mt-1 text-[11px] opacity-90">
              {t("networkTools.pausedHogs", {
                list: fixRep.pausedNames.join(", "),
              })}
            </p>
          )}
        </div>
      )}

      {diag && (
        <div className="space-y-3">
          <div
            className={`flex items-start gap-2 rounded-lg border px-3.5 py-2.5 text-xs ${verdictStyle}`}
          >
            {diag.verdict === "healthy" ? (
              <CheckCircle2 className="mt-0.5 h-4 w-4 shrink-0" />
            ) : (
              <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0" />
            )}
            <div className="space-y-0.5">
              <div className="font-semibold">
                {t(`networkTools.verdictTitle.${diag.verdict}`)}
              </div>
              <p className="opacity-90">
                {t(`networkTools.verdictDesc.${diag.verdict}`)}
              </p>
            </div>
          </div>

          <div className="grid gap-3 sm:grid-cols-2">
            <div className="fluent-inset space-y-2 rounded-lg p-3">
              <div className="flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                  <Router className="h-3.5 w-3.5 text-[var(--accent)]" />
                  {t("networkTools.gateway")}
                </span>
                <span className="font-mono text-[11px] text-[var(--text-muted)]">
                  {diag.gatewayIp ?? "--"}
                </span>
              </div>
              <div className="grid grid-cols-3 gap-2 text-xs">
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    {t("networkTools.ping")}
                  </div>
                  <div className="tabular-nums font-semibold text-[var(--text-primary)]">
                    {fmtMs(diag.gatewayStats.avgMs)}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    {t("networkTools.jitter")}
                  </div>
                  <div className="tabular-nums font-semibold text-[var(--text-primary)]">
                    {fmtMs(diag.gatewayStats.jitterMs)}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    {t("networkTools.loss")}
                  </div>
                  <div className="tabular-nums font-semibold text-[var(--text-primary)]">
                    {diag.gatewayStats.lossPct.toFixed(0)}%
                  </div>
                </div>
              </div>
            </div>

            <div className="fluent-inset space-y-2 rounded-lg p-3">
              <div className="flex items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 text-xs font-semibold text-[var(--text-primary)]">
                  <Globe className="h-3.5 w-3.5 text-[var(--accent)]" />
                  {t("networkTools.external")}
                </span>
                <span className="inline-flex items-center gap-1 text-[11px] text-[var(--text-secondary)]">
                  {diag.isWifi ? (
                    <>
                      <Wifi className="h-3 w-3 text-[#fcd34d]" />
                      {t("networkTools.wifi")}{" "}
                      {diag.wifiSignalPct !== null
                        ? `${diag.wifiSignalPct}%`
                        : ""}
                    </>
                  ) : (
                    t("networkTools.ethernet")
                  )}
                </span>
              </div>
              <div className="grid grid-cols-4 gap-2 text-xs">
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    {t("networkTools.ping")}
                  </div>
                  <div className="tabular-nums font-semibold text-[var(--text-primary)]">
                    {fmtMs(diag.externalStats.avgMs)}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    {t("networkTools.jitter")}
                  </div>
                  <div className="tabular-nums font-semibold text-[var(--text-primary)]">
                    {fmtMs(diag.externalStats.jitterMs)}
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    {t("networkTools.loss")}
                  </div>
                  <div className="tabular-nums font-semibold text-[var(--text-primary)]">
                    {diag.externalStats.lossPct.toFixed(0)}%
                  </div>
                </div>
                <div>
                  <div className="text-[10.5px] text-[var(--text-muted)]">
                    MTU
                  </div>
                  <div
                    className={`font-semibold ${
                      diag.mtuOk
                        ? "text-[var(--safe-text)]"
                        : "text-[var(--danger-text)]"
                    }`}
                  >
                    {diag.mtuOk
                      ? t("networkTools.mtuOk")
                      : t("networkTools.mtuFrag")}
                  </div>
                </div>
              </div>
            </div>
          </div>

          {diag.bandwidthHogs.length > 0 && (
            <div className="fluent-inset space-y-1.5 rounded-lg p-3">
              <div className="text-xs font-semibold text-[var(--text-primary)]">
                {t("networkTools.hogsTitle", {
                  count: diag.bandwidthHogs.length,
                })}
              </div>
              <div className="flex flex-wrap gap-1.5">
                {diag.bandwidthHogs.map((h) => (
                  <span
                    key={h.pid}
                    className="rounded border border-[var(--border-subtle)] bg-white/[0.04] px-2 py-0.5 font-mono text-[11px] text-[var(--text-secondary)]"
                  >
                    {h.name} ({h.memoryMb} MB)
                  </span>
                ))}
              </div>
            </div>
          )}
        </div>
      )}

      {autoDnsRep && (
        <div className="fluent-inset space-y-2 rounded-lg p-3">
          <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
            <span className="font-semibold text-[var(--text-primary)]">
              {t("networkTools.autoDnsChosen", { provider: autoDnsRep.chosen })}
            </span>
          </div>
          <div className="grid gap-2 sm:grid-cols-2 lg:grid-cols-4">
            {autoDnsRep.results.map((r) => {
              const selected = r.provider === autoDnsRep.chosen;
              return (
                <div
                  key={r.provider}
                  className={`rounded-md border px-2.5 py-2 text-xs ${
                    selected
                      ? "border-[var(--accent-border)] bg-white/[0.08] text-[var(--text-primary)]"
                      : "border-[var(--border-subtle)] bg-white/[0.02] text-[var(--text-secondary)]"
                  }`}
                >
                  <div className="flex items-center justify-between font-semibold">
                    <span>{r.provider}</span>
                    <span className="font-mono text-[10.5px] opacity-75">
                      {r.primaryIp}
                    </span>
                  </div>
                  <div className="mt-1 tabular-nums text-[11px] opacity-90">
                    {fmtMs(r.avgMs)} / {fmtMs(r.jitterMs)} /{" "}
                    {r.lossPct.toFixed(0)}%
                  </div>
                </div>
              );
            })}
          </div>
        </div>
      )}

      <ConfirmModal
        open={confirmResetOpen}
        danger
        title={t("networkTools.resetStackConfirmTitle")}
        body={t("networkTools.resetStackConfirmBody")}
        onCancel={() => setConfirmResetOpen(false)}
        onConfirm={() => void runFix(true)}
      />
    </section>
  );
}
