import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Gauge } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Benchmark, BenchmarkReport, Sample } from "../types";

export default function Monitor() {
  const { t } = useTranslation();
  const [sample, setSample] = useState<Sample | null>(null);
  const [reports, setReports] = useState<BenchmarkReport[]>([]);
  const [bench, setBench] = useState<Benchmark | null>(null);
  const [busy, setBusy] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const loadReports = useCallback(async () => {
    try {
      setReports(await invoke<BenchmarkReport[]>("list_reports"));
    } catch {
      // ignore report list errors
    }
  }, []);

  useEffect(() => {
    void loadReports();
    let mounted = true;
    const poll = async () => {
      try {
        const s = await invoke<Sample>("get_telemetry");
        if (mounted) {
          setSample(s);
          setErr(null);
        }
      } catch (e) {
        if (mounted) setErr(e instanceof Error ? e.message : String(e));
      }
    };
    void poll();
    const timer = window.setInterval(() => void poll(), 1000);
    return () => {
      mounted = false;
      window.clearInterval(timer);
    };
  }, [loadReports]);

  const runQuickBenchmark = async () => {
    setBusy(true);
    setErr(null);
    try {
      setBench(await invoke<Benchmark>("capture_benchmark", { seconds: 5 }));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-slate-100">
            {t("monitor.title")}
          </h2>
          <p className="text-xs text-slate-400">{t("monitor.subtitle")}</p>
        </div>
        <button
          type="button"
          disabled={busy}
          onClick={runQuickBenchmark}
          className="inline-flex items-center gap-2 rounded-lg bg-cyan-400 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-cyan-300 disabled:opacity-50"
        >
          <Gauge className="h-4 w-4" />
          {busy ? t("common.working") : t("monitor.runBenchmark")}
        </button>
      </div>

      {err && (
        <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
          {err}
        </div>
      )}

      {sample && (
        <div className="grid grid-cols-2 gap-4 sm:grid-cols-4">
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
            <div className="text-xs text-slate-400">{t("monitor.cpu")}</div>
            <div className="mt-1 text-2xl font-bold text-cyan-300">
              {sample.cpuPct.toFixed(1)}%
            </div>
          </div>
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
            <div className="text-xs text-slate-400">{t("monitor.ram")}</div>
            <div className="mt-1 text-2xl font-bold text-slate-100">
              {(sample.ramUsedMb / 1024).toFixed(1)}{" "}
              <span className="text-xs font-normal text-slate-400">
                / {(sample.ramTotalMb / 1024).toFixed(1)} GB
              </span>
            </div>
          </div>
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
            <div className="text-xs text-slate-400">{t("monitor.ping")}</div>
            <div className="mt-1 text-2xl font-bold text-emerald-300">
              {sample.pingMs !== null ? `${sample.pingMs} ms` : "—"}
            </div>
          </div>
          <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4">
            <div className="text-xs text-slate-400">{t("monitor.timer")}</div>
            <div className="mt-1 text-2xl font-bold text-slate-100">
              {sample.timerResMs.toFixed(2)} ms
            </div>
          </div>
        </div>
      )}

      {sample && sample.gpu.length > 0 && (
        <div className="grid gap-3 sm:grid-cols-2">
          {sample.gpu.map((g, i) => (
            <div
              key={i}
              className="rounded-xl border border-slate-800 bg-slate-900/70 p-4"
            >
              <div className="text-sm font-semibold text-slate-100">
                {g.name}
              </div>
              <div className="mt-2 flex flex-wrap gap-4 text-xs text-slate-300">
                <span>
                  {t("monitor.gpuUtil")}:{" "}
                  <strong className="text-cyan-300">
                    {g.utilPct.toFixed(0)}%
                  </strong>
                </span>
                {g.tempC !== null && (
                  <span>
                    {t("monitor.temp")}:{" "}
                    <strong className="text-amber-300">{g.tempC}°C</strong>
                  </span>
                )}
                {g.vramUsedMb !== null && (
                  <span>
                    {t("monitor.vram")}:{" "}
                    <strong>{g.vramUsedMb} MB</strong>
                  </span>
                )}
              </div>
            </div>
          ))}
        </div>
      )}

      {bench && (
        <section className="rounded-xl border border-cyan-500/30 bg-slate-900/70 p-4 text-xs">
          <h3 className="mb-2 text-sm font-semibold text-cyan-300">
            {t("monitor.latestBench")}
          </h3>
          <div className="grid grid-cols-2 gap-3 sm:grid-cols-4">
            <div>
              {t("delta.cpuAvg")}: <strong>{bench.cpuAvg.toFixed(1)}%</strong>
            </div>
            <div>
              {t("delta.ramUsedMb")}: <strong>{bench.ramUsedMb} MB</strong>
            </div>
            <div>
              {t("delta.processCount")}: <strong>{bench.processCount}</strong>
            </div>
            <div>
              {t("delta.pingAvg")}:{" "}
              <strong>
                {bench.pingAvg !== null ? `${bench.pingAvg.toFixed(1)} ms` : "—"}
              </strong>
            </div>
          </div>
        </section>
      )}

      <section className="space-y-3">
        <h3 className="text-base font-semibold text-slate-100">
          {t("monitor.reportsTitle")}
        </h3>
        {reports.length === 0 ? (
          <p className="rounded-xl border border-slate-800 bg-slate-900/50 p-4 text-sm text-slate-400">
            {t("monitor.noReports")}
          </p>
        ) : (
          <div className="space-y-3">
            {reports.map((r) => (
              <div
                key={r.id}
                className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-2"
              >
                <div className="flex items-center justify-between text-xs text-slate-400">
                  <span>
                    {new Date(r.before.takenAt * 1000).toLocaleString()}
                  </span>
                  <span>
                    {t("home.appliedCount")}: {r.smartBoost.applied.length}
                  </span>
                </div>
                <div className="grid grid-cols-2 gap-2 text-xs sm:grid-cols-4">
                  {r.deltas.map((d) => (
                    <div
                      key={d.metric}
                      className="rounded-lg bg-slate-950/70 px-2.5 py-2"
                    >
                      <div className="text-slate-400">
                        {t(`delta.${d.metric}`)}
                      </div>
                      <div
                        className={
                          d.better
                            ? "font-semibold text-emerald-400"
                            : "text-slate-200"
                        }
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
