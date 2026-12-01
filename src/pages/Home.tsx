import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Rocket } from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import {
  Benchmark,
  BenchmarkReport,
  HardwareProfile,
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
      setStage(t("home.stageBefore"));
      const before = await invoke<Benchmark>("capture_benchmark", {
        seconds: 5,
      });

      setStage(t("home.stageBoost"));
      const boostRes = await invoke<SmartBoostReport>("smart_boost");
      setReport(boostRes);
      onChanged();

      setStage(t("home.stageAfter"));
      const after = await invoke<Benchmark>("capture_benchmark", {
        seconds: 5,
      });

      const saved = await invoke<BenchmarkReport>("save_benchmark_report", {
        before,
        after,
        smartBoost: boostRes,
      });
      setBenchReport(saved);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setStage(null);
      setBusy(false);
    }
  };

  return (
    <div className="space-y-6">
      <section className="rounded-xl border border-cyan-500/30 bg-gradient-to-br from-slate-900 to-slate-900/60 p-6">
        <div className="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
          <div className="space-y-1">
            <h2 className="text-xl font-bold text-slate-100">
              {t("home.smartBoost")}
            </h2>
            <p className="text-sm text-slate-400">{t("home.smartBoostDesc")}</p>
          </div>
          <button
            type="button"
            disabled={busy}
            onClick={() => setConfirmOpen(true)}
            className="inline-flex shrink-0 items-center gap-2 rounded-xl bg-cyan-400 px-6 py-3 text-sm font-bold text-slate-950 shadow-lg shadow-cyan-500/20 transition hover:bg-cyan-300 disabled:opacity-50"
          >
            <Rocket className="h-4 w-4" />
            {busy ? stage ?? t("common.working") : t("home.smartBoost")}
          </button>
        </div>

        {err && (
          <div className="mt-4 rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
            {err}
          </div>
        )}

        {report && (
          <div className="mt-5 space-y-3 rounded-lg border border-slate-800 bg-slate-950/60 p-4 text-sm">
            <h3 className="font-semibold text-cyan-300">
              {t("home.resultTitle")}
            </h3>
            <div className="grid grid-cols-3 gap-3 text-center">
              <div className="rounded-lg bg-slate-900 p-3">
                <div className="text-xl font-bold text-emerald-400">
                  {report.applied.length}
                </div>
                <div className="text-xs text-slate-400">
                  {t("home.appliedCount")}
                </div>
              </div>
              <div className="rounded-lg bg-slate-900 p-3">
                <div className="text-xl font-bold text-slate-300">
                  {report.already.length}
                </div>
                <div className="text-xs text-slate-400">
                  {t("home.alreadyCount")}
                </div>
              </div>
              <div className="rounded-lg bg-slate-900 p-3">
                <div className="text-xl font-bold text-rose-400">
                  {report.failed.length}
                </div>
                <div className="text-xs text-slate-400">
                  {t("home.failedCount")}
                </div>
              </div>
            </div>
            {report.rebootRequired && (
              <p className="text-xs text-amber-300">{t("home.rebootNotice")}</p>
            )}
            {report.failed.length > 0 && (
              <ul className="space-y-1 font-mono text-xs text-rose-300">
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
          <div className="mt-4 space-y-2 rounded-lg border border-slate-800 bg-slate-950/60 p-4">
            <h3 className="text-sm font-semibold text-slate-100">
              {t("home.beforeAfterTitle")}
            </h3>
            <div className="overflow-x-auto">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-slate-800 text-slate-400">
                  <tr>
                    <th className="py-2 pr-4">{t("home.metric")}</th>
                    <th className="py-2 pr-4">{t("home.before")}</th>
                    <th className="py-2">{t("home.after")}</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-slate-800/60">
                  {benchReport.deltas.map((d) => (
                    <tr key={d.metric}>
                      <td className="py-2 pr-4 text-slate-300">
                        {t(`delta.${d.metric}`)}
                      </td>
                      <td className="py-2 pr-4 font-mono text-slate-400">
                        {d.before.toFixed(2)}
                      </td>
                      <td
                        className={`py-2 font-mono font-semibold ${
                          d.better ? "text-emerald-400" : "text-slate-200"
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

      <section className="rounded-xl border border-slate-800 bg-slate-900/70 p-6">
        <h2 className="mb-4 text-lg font-semibold text-slate-100">
          {t("hw.title")}
        </h2>

        {hwLoading && (
          <p className="text-sm text-slate-400">{t("hw.loading")}</p>
        )}

        {!hwLoading && hwError && (
          <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-4 text-sm text-rose-200">
            <p className="font-semibold">{t("hw.error")}</p>
            <p className="mt-1 font-mono text-xs text-rose-300">{hwError}</p>
          </div>
        )}

        {!hwLoading && !hwError && profile && (
          <div className="overflow-hidden rounded-lg border border-slate-800">
            <table className="w-full text-left text-sm">
              <tbody className="divide-y divide-slate-800">
                <tr className="bg-slate-900/50">
                  <th className="w-40 px-4 py-3 font-medium text-slate-400">
                    {t("hw.formFactor")}
                  </th>
                  <td className="px-4 py-3 text-slate-100">
                    {profile.formFactor === "Laptop"
                      ? t("hw.laptop")
                      : t("hw.desktop")}
                  </td>
                </tr>
                <tr>
                  <th className="px-4 py-3 font-medium text-slate-400">
                    {t("hw.cpu")}
                  </th>
                  <td className="px-4 py-3 text-slate-100">
                    <div className="font-medium">
                      {profile.cpu.model || profile.cpu.vendor} (
                      {profile.cpu.cores}C / {profile.cpu.threads}T)
                    </div>
                    <div className="mt-1.5 flex flex-wrap gap-2">
                      {profile.cpu.intelHybrid && (
                        <span className="rounded bg-cyan-950 px-2 py-0.5 text-xs text-cyan-300 ring-1 ring-cyan-800">
                          {t("hw.hybrid")}
                        </span>
                      )}
                      {profile.cpu.amdX3d && (
                        <span className="rounded bg-amber-950 px-2 py-0.5 text-xs text-amber-300 ring-1 ring-amber-800">
                          {t("hw.x3d")}
                        </span>
                      )}
                      {profile.cpu.amdMultiCcd && (
                        <span className="rounded bg-purple-950 px-2 py-0.5 text-xs text-purple-300 ring-1 ring-purple-800">
                          {t("hw.multiCcd")}
                        </span>
                      )}
                    </div>
                  </td>
                </tr>
                <tr className="bg-slate-900/50">
                  <th className="px-4 py-3 font-medium text-slate-400">
                    {t("hw.ram")}
                  </th>
                  <td className="px-4 py-3 text-slate-100">
                    {formatGb(profile.totalMemoryBytes)}
                  </td>
                </tr>
                <tr>
                  <th className="px-4 py-3 font-medium text-slate-400">
                    {t("hw.gpu")}
                  </th>
                  <td className="px-4 py-3 text-slate-100">
                    <ul className="space-y-1">
                      {profile.gpus.map((gpu, idx) => (
                        <li key={idx}>
                          <span className="mr-2 rounded bg-slate-800 px-1.5 py-0.5 text-xs text-slate-300">
                            {gpu.vendor}
                          </span>
                          {gpu.name}
                        </li>
                      ))}
                    </ul>
                  </td>
                </tr>
                <tr className="bg-slate-900/50">
                  <th className="px-4 py-3 font-medium text-slate-400">
                    {t("hw.disks")}
                  </th>
                  <td className="px-4 py-3 text-slate-100">
                    <ul className="space-y-1">
                      {profile.disks.map((disk, idx) => (
                        <li key={idx}>
                          <span className="mr-2 rounded bg-slate-800 px-1.5 py-0.5 text-xs text-cyan-300">
                            {disk.kind}
                          </span>
                          {disk.name} ({formatGb(disk.sizeBytes)})
                        </li>
                      ))}
                    </ul>
                  </td>
                </tr>
              </tbody>
            </table>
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
