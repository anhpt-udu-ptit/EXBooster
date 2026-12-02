import { useCallback, useEffect, useState } from "react";
import {
  Activity,
  AlertCircle,
  Clock,
  Cpu,
  Gauge,
  Globe,
  HardDrive,
  Layers,
  MemoryStick,
  Monitor as MonitorIcon,
  Network,
  RefreshCw,
  Wifi,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { tauriInvoke } from "../lib/tauri";
import {
  Benchmark,
  BenchmarkReport,
  GameServerPing,
  GameServerStatus,
  Sample,
} from "../types";

function formatUptime(secs: number): string {
  const hrs = Math.floor(secs / 3600);
  const mins = Math.floor((secs % 3600) / 60);
  if (hrs > 0) return `${hrs}h ${mins}m`;
  const rem = secs % 60;
  return `${mins}m ${rem}s`;
}

function statusStyle(status: GameServerStatus): string {
  switch (status) {
    case "good":
      return "border-[var(--safe-border)] bg-[var(--safe-bg)] text-[var(--safe-text)]";
    case "ok":
      return "border-[var(--expert-border)] bg-[var(--expert-bg)] text-[var(--expert-text)]";
    case "high":
    case "unreachable":
      return "border-[var(--danger-border)] bg-[var(--danger-bg)] text-[var(--danger-text)]";
  }
}

export default function Monitor() {
  const { t } = useTranslation();
  const [sample, setSample] = useState<Sample | null>(null);
  const [reports, setReports] = useState<BenchmarkReport[]>([]);
  const [bench, setBench] = useState<Benchmark | null>(null);
  const [servers, setServers] = useState<GameServerPing[]>([]);
  const [pingBusy, setPingBusy] = useState(false);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const loadReports = useCallback(async () => {
    try {
      setReports(await tauriInvoke<BenchmarkReport[]>("list_reports"));
    } catch {
      // ignore report list errors
    }
  }, []);

  const pingGameServers = useCallback(async () => {
    setPingBusy(true);
    setErr(null);
    try {
      setServers(await tauriInvoke<GameServerPing[]>("measure_game_servers"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setPingBusy(false);
    }
  }, []);

  useEffect(() => {
    void loadReports();
    void pingGameServers();
    let mounted = true;
    let timer: number | undefined;
    const poll = async () => {
      try {
        const s = await tauriInvoke<Sample>("get_telemetry");
        if (mounted) {
          setSample(s);
          setErr(null);
        }
      } catch (e) {
        if (mounted) setErr(e instanceof Error ? e.message : String(e));
      } finally {
        if (mounted) {
          timer = window.setTimeout(() => void poll(), 1000);
        }
      }
    };
    void poll();
    return () => {
      mounted = false;
      if (timer !== undefined) window.clearTimeout(timer);
    };
  }, [loadReports, pingGameServers]);

  const runQuickBenchmark = async () => {
    setBusy(true);
    setErr(null);
    try {
      setBench(await tauriInvoke<Benchmark>("capture_benchmark", { seconds: 5 }));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const ramRatio =
    sample && sample.ramTotalMb > 0
      ? Math.min(1, Math.max(0.02, sample.ramUsedMb / sample.ramTotalMb))
      : 0;
  const cpuRatio = sample ? Math.min(1, Math.max(0.02, sample.cpuPct / 100)) : 0;
  const pingRatio =
    sample && sample.pingMs !== null
      ? Math.min(1, Math.max(0.05, sample.pingMs / 150))
      : 0;
  const timerRatio = sample
    ? Math.min(1, Math.max(0.04, (16 - sample.timerResMs) / 16))
    : 0;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2.5">
            <h2 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
              {t("monitor.title")}
            </h2>
            <span className="inline-flex items-center gap-1.5 rounded-full border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2.5 py-0.5 text-[11px] font-medium text-[var(--safe-text)]">
              <span className="fluent-pulse-dot text-[var(--safe)]" />
              <span>{t("monitor.liveBadge")}</span>
            </span>
          </div>
          <p className="text-[13px] text-[var(--text-secondary)]">
            {t("monitor.subtitle")}
          </p>
        </div>

        <button
          type="button"
          disabled={busy}
          onClick={runQuickBenchmark}
          className="fluent-btn-primary px-4 py-2 text-xs"
        >
          <Gauge className="h-4 w-4" />
          <span>{busy ? t("common.working") : t("monitor.runBenchmark")}</span>
        </button>
      </div>

      {err && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] p-3 font-mono text-xs text-[var(--danger-text)]">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
          <span>{err}</span>
        </div>
      )}

      {!sample ? (
        <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
          {[0, 1, 2, 3].map((idx) => (
            <div key={idx} className="fluent-card space-y-3 rounded-xl p-4">
              <div className="h-3 w-16 animate-pulse rounded bg-white/10" />
              <div className="h-7 w-24 animate-pulse rounded bg-white/10" />
              <div className="h-1.5 w-full rounded-full bg-white/[0.06]" />
            </div>
          ))}
        </div>
      ) : (
        <div className="space-y-4">
          <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
            <div className="fluent-card space-y-2 rounded-xl p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("monitor.cpu")}</span>
                <Cpu className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <div className="tabular-nums text-2xl font-semibold text-[var(--accent)]">
                {sample.cpuPct.toFixed(1)}%
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
                <div
                  className="h-full origin-left rounded-full bg-[var(--accent)] transition-transform duration-300 ease-[var(--ease-fluent)]"
                  style={{ transform: `scaleX(${cpuRatio})` }}
                />
              </div>
              <div className="tabular-nums text-[11px] text-[var(--text-muted)]">
                {sample.cpuFreqMhz !== null
                  ? `${sample.cpuFreqMhz} MHz`
                  : t("monitor.cpuFreqNa")}
              </div>
            </div>

            <div className="fluent-card space-y-2 rounded-xl p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("monitor.ram")}</span>
                <MemoryStick className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <div className="tabular-nums text-2xl font-semibold text-[var(--text-primary)]">
                {(sample.ramUsedMb / 1024).toFixed(1)}{" "}
                <span className="text-xs font-normal text-[var(--text-muted)]">
                  / {(sample.ramTotalMb / 1024).toFixed(1)} GB
                </span>
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
                <div
                  className="h-full origin-left rounded-full bg-[var(--accent)] transition-transform duration-300 ease-[var(--ease-fluent)]"
                  style={{ transform: `scaleX(${ramRatio})` }}
                />
              </div>
              <div className="tabular-nums text-[11px] text-[var(--text-muted)]">
                {t("monitor.ramAvail")}: {(sample.ramAvailableMb / 1024).toFixed(1)} GB |{" "}
                {t("monitor.ramCommit")}: {(sample.ramCommitUsedMb / 1024).toFixed(1)}/
                {(sample.ramCommitTotalMb / 1024).toFixed(0)} GB
              </div>
            </div>

            <div className="fluent-card space-y-2 rounded-xl p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("monitor.ping")}</span>
                <Wifi className="h-4 w-4 text-[var(--safe)]" />
              </div>
              <div className="tabular-nums text-2xl font-semibold text-[var(--safe-text)]">
                {sample.pingMs !== null ? `${sample.pingMs} ms` : "--"}
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
                <div
                  className="h-full origin-left rounded-full bg-[var(--safe)] transition-transform duration-300 ease-[var(--ease-fluent)]"
                  style={{ transform: `scaleX(${pingRatio})` }}
                />
              </div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Cloudflare Anycast
              </div>
            </div>

            <div className="fluent-card space-y-2 rounded-xl p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-muted)]">
                <span>{t("monitor.timer")}</span>
                <Clock className="h-4 w-4 text-[var(--accent)]" />
              </div>
              <div className="tabular-nums text-2xl font-semibold text-[var(--text-primary)]">
                {sample.timerResMs.toFixed(2)} ms
              </div>
              <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
                <div
                  className="h-full origin-left rounded-full bg-[var(--accent)] transition-transform duration-300 ease-[var(--ease-fluent)]"
                  style={{ transform: `scaleX(${timerRatio})` }}
                />
              </div>
              <div className="text-[11px] text-[var(--text-muted)]">
                Windows NT Timer
              </div>
            </div>
          </div>

          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <div className="fluent-inset rounded-lg px-3.5 py-2.5 text-xs">
              <div className="flex items-center gap-1.5 text-[var(--text-muted)]">
                <HardDrive className="h-3.5 w-3.5 text-[var(--accent)]" />
                <span>{t("monitor.diskIo")}</span>
              </div>
              <div className="tabular-nums mt-1 font-semibold text-[var(--text-primary)]">
                R {sample.diskReadMbps.toFixed(1)} / W {sample.diskWriteMbps.toFixed(1)} MB/s
              </div>
            </div>

            <div className="fluent-inset rounded-lg px-3.5 py-2.5 text-xs">
              <div className="flex items-center gap-1.5 text-[var(--text-muted)]">
                <Network className="h-3.5 w-3.5 text-[var(--accent)]" />
                <span>{t("monitor.networkIo")}</span>
              </div>
              <div className="tabular-nums mt-1 font-semibold text-[var(--text-primary)]">
                Down {sample.netRecvMbps.toFixed(2)} / Up {sample.netSentMbps.toFixed(2)} Mbps
              </div>
            </div>

            <div className="fluent-inset rounded-lg px-3.5 py-2.5 text-xs">
              <div className="flex items-center gap-1.5 text-[var(--text-muted)]">
                <Layers className="h-3.5 w-3.5 text-[var(--accent)]" />
                <span>{t("monitor.processes")}</span>
              </div>
              <div className="tabular-nums mt-1 font-semibold text-[var(--text-primary)]">
                {sample.processCount}
              </div>
            </div>

            <div className="fluent-inset rounded-lg px-3.5 py-2.5 text-xs">
              <div className="flex items-center gap-1.5 text-[var(--text-muted)]">
                <Clock className="h-3.5 w-3.5 text-[var(--accent)]" />
                <span>{t("monitor.uptime")}</span>
              </div>
              <div className="tabular-nums mt-1 font-semibold text-[var(--text-primary)]">
                {formatUptime(sample.uptimeSecs)}
              </div>
            </div>
          </div>
        </div>
      )}

      {sample && sample.gpu.length > 0 && (
        <div
          className={`grid gap-4 ${
            sample.gpu.length === 1 ? "grid-cols-1" : "sm:grid-cols-2"
          }`}
        >
          {sample.gpu.map((g, i) => {
            const gpuRatio = Math.min(1, Math.max(0.02, g.utilPct / 100));
            return (
              <div key={i} className="fluent-card space-y-3 rounded-xl p-4">
                <div className="flex items-center justify-between gap-2">
                  <div className="flex min-w-0 items-center gap-2">
                    <MonitorIcon className="h-4 w-4 shrink-0 text-[var(--accent)]" />
                    <span className="truncate text-sm font-semibold text-[var(--text-primary)]">
                      {g.name}
                    </span>
                  </div>
                  <span className="tabular-nums text-xs font-semibold text-[var(--accent)]">
                    {g.utilPct.toFixed(0)}%
                  </span>
                </div>

                <div className="h-1.5 w-full overflow-hidden rounded-full bg-white/[0.07]">
                  <div
                    className="h-full origin-left rounded-full bg-[var(--accent)] transition-transform duration-300 ease-[var(--ease-fluent)]"
                    style={{ transform: `scaleX(${gpuRatio})` }}
                  />
                </div>

                <div className="tabular-nums flex flex-wrap gap-x-4 gap-y-1.5 text-xs text-[var(--text-secondary)]">
                  <span>
                    {t("monitor.gpuUtil")}:{" "}
                    <strong className="text-[var(--accent)]">
                      {g.utilPct.toFixed(0)}%
                    </strong>
                  </span>
                  {g.tempC !== null && (
                    <span>
                      {t("monitor.temp")}:{" "}
                      <strong className="text-[var(--expert-text)]">
                        {g.tempC}°C
                      </strong>
                    </span>
                  )}
                  {g.vramUsedMb !== null && (
                    <span>
                      {t("monitor.vram")}:{" "}
                      <strong className="text-[var(--text-primary)]">
                        {g.vramUsedMb}
                        {g.vramTotalMb ? ` / ${g.vramTotalMb}` : ""} MB
                      </strong>
                    </span>
                  )}
                  {g.clockMhz !== null && (
                    <span>
                      {t("monitor.gpuClock")}:{" "}
                      <strong className="text-[var(--text-primary)]">
                        {g.clockMhz} MHz
                      </strong>
                    </span>
                  )}
                  {g.powerW !== null && (
                    <span>
                      {t("monitor.gpuPower")}:{" "}
                      <strong className="text-[var(--text-primary)]">
                        {g.powerW.toFixed(1)} W
                      </strong>
                    </span>
                  )}
                  {g.fanPct !== null && (
                    <span>
                      {t("monitor.gpuFan")}:{" "}
                      <strong className="text-[var(--text-primary)]">
                        {g.fanPct}%
                      </strong>
                    </span>
                  )}
                </div>
              </div>
            );
          })}
        </div>
      )}

      <section className="fluent-card space-y-3 rounded-xl p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-0.5">
            <div className="flex items-center gap-2">
              <Globe className="h-4 w-4 text-[var(--accent)]" />
              <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                {t("monitor.serversTitle")}
              </h3>
            </div>
            <p className="text-xs text-[var(--text-muted)]">
              {t("monitor.serversSubtitle")}
            </p>
          </div>
          <button
            type="button"
            disabled={pingBusy}
            onClick={() => void pingGameServers()}
            className="fluent-btn-secondary px-3 py-1.5 text-xs"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${pingBusy ? "animate-spin" : ""}`}
            />
            <span>{t("monitor.pingServers")}</span>
          </button>
        </div>

        <div className="grid gap-2.5 sm:grid-cols-2 lg:grid-cols-4">
          {servers.map((srv) => (
            <div
              key={srv.id}
              className="fluent-inset space-y-1.5 rounded-lg p-3 text-xs"
            >
              <div className="flex items-center justify-between gap-2">
                <span className="truncate font-semibold text-[var(--text-primary)]">
                  {srv.game}
                </span>
                <span
                  className={`rounded-md border px-1.5 py-0.5 text-[10.5px] font-medium ${statusStyle(srv.status)}`}
                >
                  {t(`monitor.serverStatus.${srv.status}`)}
                </span>
              </div>
              <div className="flex items-center justify-between text-[11px] text-[var(--text-muted)]">
                <span>{srv.region}</span>
                <span className="font-mono">{srv.ip}</span>
              </div>
              <div className="tabular-nums flex items-center justify-between pt-0.5 text-[11.5px] text-[var(--text-secondary)]">
                <span>
                  Ping:{" "}
                  <strong className="text-[var(--text-primary)]">
                    {srv.avgMs !== null ? `${srv.avgMs.toFixed(0)} ms` : "--"}
                  </strong>
                </span>
                <span>
                  Jitter:{" "}
                  <strong className="text-[var(--text-primary)]">
                    {srv.jitterMs !== null ? `${srv.jitterMs.toFixed(1)} ms` : "--"}
                  </strong>
                </span>
                <span>
                  Loss:{" "}
                  <strong className="text-[var(--text-primary)]">
                    {srv.lossPct.toFixed(0)}%
                  </strong>
                </span>
              </div>
            </div>
          ))}
        </div>
      </section>

      {bench && (
        <section className="fluent-card space-y-3 rounded-xl border-[var(--accent-border)] p-4 text-xs">
          <div className="flex items-center gap-2">
            <Activity className="h-4 w-4 text-[var(--accent)]" />
            <h3 className="text-sm font-semibold text-[var(--accent)]">
              {t("monitor.latestBench")}
            </h3>
          </div>
          <div className="tabular-nums grid grid-cols-2 gap-3 sm:grid-cols-4">
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">{t("delta.cpuAvg")}</div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.cpuAvg.toFixed(1)}%
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">{t("delta.gpuAvg")}</div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.gpuAvg.toFixed(1)}%
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">
                {t("delta.ramUsedMb")}
              </div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.ramUsedMb} MB
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">
                {t("delta.processCount")}
              </div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.processCount}
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">{t("delta.pingAvg")}</div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.pingAvg !== null ? `${bench.pingAvg.toFixed(1)} ms` : "--"}
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">
                {t("delta.pingJitter")}
              </div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.pingJitter !== null
                  ? `${bench.pingJitter.toFixed(1)} ms`
                  : "--"}
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">
                {t("delta.pingLossPct")}
              </div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.pingLossPct.toFixed(1)}%
              </div>
            </div>
            <div className="rounded-lg bg-white/[0.035] p-3">
              <div className="text-[var(--text-muted)]">
                {t("delta.timerResMs")}
              </div>
              <div className="mt-0.5 text-sm font-semibold text-[var(--text-primary)]">
                {bench.timerResMs.toFixed(2)} ms
              </div>
            </div>
          </div>
        </section>
      )}

      <section className="space-y-3">
        <h3 className="text-base font-semibold text-[var(--text-primary)]">
          {t("monitor.reportsTitle")}
        </h3>
        {reports.length === 0 ? (
          <div className="fluent-card rounded-xl p-5 text-sm text-[var(--text-muted)]">
            {t("monitor.noReports")}
          </div>
        ) : (
          <div className="space-y-3">
            {reports.map((r) => (
              <div
                key={r.id}
                className="fluent-card space-y-3 rounded-xl p-4"
              >
                <div className="tabular-nums flex items-center justify-between text-xs text-[var(--text-muted)]">
                  <span>
                    {new Date(r.before.takenAt * 1000).toLocaleString()}
                  </span>
                  <span className="rounded-md border border-[var(--border-subtle)] bg-white/[0.04] px-2 py-0.5 text-[var(--text-secondary)]">
                    {t("home.appliedCount")}: {r.smartBoost.applied.length}
                  </span>
                </div>
                <div className="grid grid-cols-2 gap-2.5 text-xs sm:grid-cols-4">
                  {r.deltas.map((d) => (
                    <div
                      key={d.metric}
                      className="space-y-1 rounded-lg bg-white/[0.035] px-3 py-2"
                    >
                      <div className="text-[var(--text-muted)]">
                        {t(`delta.${d.metric}`)}
                      </div>
                      <div
                        className={`tabular-nums font-mono ${
                          d.better
                            ? "font-semibold text-[var(--safe-text)]"
                            : "text-[var(--text-primary)]"
                        }`}
                      >
                        {d.before.toFixed(1)} → {d.after.toFixed(1)}
                      </div>
                    </div>
                  ))}
                </div>
              </div>
            ))}
          </div>
        )}
      </section>
    </div>
  );
}
