import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { Search, Trash2 } from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { CleanReport, ScanEntry } from "../types";

function formatBytes(bytes: number): string {
  if (bytes >= 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
  }
  return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
}

export default function Cleaner() {
  const { t } = useTranslation();
  const [entries, setEntries] = useState<ScanEntry[]>([]);
  const [selected, setSelected] = useState<Record<string, boolean>>({});
  const [busy, setBusy] = useState(false);
  const [confirmClean, setConfirmClean] = useState(false);
  const [report, setReport] = useState<CleanReport | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const runScan = useCallback(async () => {
    setBusy(true);
    setErr(null);
    try {
      const list = await invoke<ScanEntry[]>("cleaner_scan");
      setEntries(list);
      const nextSel: Record<string, boolean> = {};
      for (const e of list) {
        nextSel[e.id] = e.bytes > 0;
      }
      setSelected(nextSel);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  }, []);

  useEffect(() => {
    void runScan();
  }, [runScan]);

  const runClean = async () => {
    setConfirmClean(false);
    const ids = entries.filter((e) => selected[e.id]).map((e) => e.id);
    if (ids.length === 0) return;
    setBusy(true);
    setErr(null);
    try {
      const rep = await invoke<CleanReport>("cleaner_clean", { ids });
      setReport(rep);
      await runScan();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const totalSelectedBytes = entries
    .filter((e) => selected[e.id])
    .reduce((acc, e) => acc + e.bytes, 0);

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-slate-100">
            {t("cleaner.title")}
          </h2>
          <p className="text-xs text-slate-400">{t("cleaner.subtitle")}</p>
        </div>
        <div className="flex items-center gap-2">
          <button
            type="button"
            disabled={busy}
            onClick={() => void runScan()}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-800 px-3.5 py-2 text-xs font-medium text-slate-200 hover:border-cyan-500 disabled:opacity-50"
          >
            <Search className="h-3.5 w-3.5" />
            {t("cleaner.scan")}
          </button>
          <button
            type="button"
            disabled={busy || totalSelectedBytes === 0}
            onClick={() => setConfirmClean(true)}
            className="inline-flex items-center gap-1.5 rounded-lg bg-cyan-400 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-cyan-300 disabled:opacity-50"
          >
            <Trash2 className="h-3.5 w-3.5" />
            {t("cleaner.clean")} ({formatBytes(totalSelectedBytes)})
          </button>
        </div>
      </div>

      {err && (
        <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
          {err}
        </div>
      )}

      {report && (
        <div className="rounded-lg border border-emerald-800 bg-emerald-950/60 p-3 text-xs text-emerald-200">
          {t("cleaner.cleanedSummary", {
            freed: formatBytes(report.freedBytes),
            deleted: report.deleted,
            skipped: report.skipped,
          })}
        </div>
      )}

      <div className="space-y-2.5">
        {entries.map((entry) => (
          <label
            key={entry.id}
            className="flex cursor-pointer items-center justify-between rounded-xl border border-slate-800 bg-slate-900/70 p-4 hover:border-slate-700"
          >
            <div className="flex items-center gap-3">
              <input
                type="checkbox"
                checked={!!selected[entry.id]}
                onChange={(ev) =>
                  setSelected((prev) => ({
                    ...prev,
                    [entry.id]: ev.target.checked,
                  }))
                }
                className="h-4 w-4 accent-cyan-400"
              />
              <div>
                <div className="font-medium text-slate-100">
                  {t(`cleaner.target.${entry.id}`)}
                </div>
                <div className="text-xs text-slate-400">
                  {entry.files} {t("cleaner.files")}
                </div>
              </div>
            </div>
            <span className="font-mono text-sm font-semibold text-cyan-300">
              {formatBytes(entry.bytes)}
            </span>
          </label>
        ))}
      </div>

      <ConfirmModal
        open={confirmClean}
        danger
        title={t("cleaner.confirmTitle")}
        body={t("cleaner.confirmBody")}
        onConfirm={runClean}
        onCancel={() => setConfirmClean(false)}
      />
    </div>
  );
}
