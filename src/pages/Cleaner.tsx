import { useCallback, useEffect, useState } from "react";
import {
  AlertCircle,
  Check,
  CheckCircle2,
  CheckSquare,
  FolderLock,
  Search,
  Trash2,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { tauriInvoke } from "../lib/tauri";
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
      const list = await tauriInvoke<ScanEntry[]>("cleaner_scan");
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
      const rep = await tauriInvoke<CleanReport>("cleaner_clean", { ids });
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

  const maxEntryBytes = Math.max(1, ...entries.map((e) => e.bytes));

  return (
    <div className="space-y-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <h2 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
            {t("cleaner.title")}
          </h2>
          <p className="text-[13px] text-[var(--text-secondary)]">
            {t("cleaner.subtitle")}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            disabled={busy || entries.length === 0}
            onClick={() => {
              const nextSel: Record<string, boolean> = {};
              for (const e of entries) {
                nextSel[e.id] = e.bytes > 0;
              }
              setSelected(nextSel);
            }}
            className="fluent-btn-secondary px-3 py-2 text-xs"
          >
            <CheckSquare className="h-3.5 w-3.5 text-[var(--safe-text)]" />
            <span>{t("cleaner.autoSelectSafe")}</span>
          </button>
          <button
            type="button"
            disabled={busy}
            onClick={() => void runScan()}
            className="fluent-btn-secondary px-3.5 py-2 text-xs"
          >
            <Search className="h-3.5 w-3.5" />
            <span>{t("cleaner.scan")}</span>
          </button>
          <button
            type="button"
            disabled={busy || totalSelectedBytes === 0}
            onClick={() => setConfirmClean(true)}
            className="fluent-btn-primary tabular-nums px-4 py-2 text-xs"
          >
            <Trash2 className="h-3.5 w-3.5" />
            <span>
              {t("cleaner.clean")} ({formatBytes(totalSelectedBytes)})
            </span>
          </button>
        </div>
      </div>

      <div className="flex items-center gap-3 rounded-xl border border-[var(--safe-border)] bg-[var(--safe-bg)] px-4 py-2.5">
        <FolderLock className="h-4 w-4 shrink-0 text-[var(--safe-text)]" />
        <p className="text-xs text-[var(--text-secondary)]">
          <strong className="font-semibold text-[var(--safe-text)]">
            {t("cleaner.gameGuardTitle")}:{" "}
          </strong>
          {t("cleaner.gameGuardDesc")}
        </p>
      </div>

      {err && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] p-3 font-mono text-xs text-[var(--danger-text)]">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
          <span>{err}</span>
        </div>
      )}

      {report && (
        <div className="flex items-center gap-2 rounded-lg border border-[var(--safe-border)] bg-[var(--safe-bg)] p-3 text-xs text-[var(--safe-text)]">
          <CheckCircle2 className="h-4 w-4 shrink-0" />
          <span className="tabular-nums">
            {t("cleaner.cleanedSummary", {
              freed: formatBytes(report.freedBytes),
              deleted: report.deleted,
              skipped: report.skipped,
            })}
          </span>
        </div>
      )}

      <div className="space-y-2.5">
        {entries.map((entry) => {
          const checked = !!selected[entry.id];
          const ratio = entry.bytes > 0 ? Math.max(0.04, entry.bytes / maxEntryBytes) : 0;
          return (
            <label
              key={entry.id}
              className={`fluent-card-interactive flex cursor-pointer items-center justify-between gap-4 rounded-xl p-4 ${
                checked ? "border-[var(--accent-border)]" : ""
              }`}
            >
              <div className="flex min-w-0 flex-1 items-center gap-3.5">
                <input
                  type="checkbox"
                  checked={checked}
                  onChange={(ev) =>
                    setSelected((prev) => ({
                      ...prev,
                      [entry.id]: ev.target.checked,
                    }))
                  }
                  className="sr-only"
                />
                <span
                  aria-hidden="true"
                  className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md border transition-colors ${
                    checked
                      ? "border-[var(--accent)] bg-[var(--accent)] text-[var(--accent-on)]"
                      : "border-[var(--border-control)] bg-black/25 text-transparent"
                  }`}
                >
                  <Check className="h-3.5 w-3.5 stroke-[2.5]" />
                </span>

                <div className="min-w-0 flex-1 space-y-1.5">
                  <div className="flex flex-wrap items-baseline justify-between gap-2">
                    <span className="truncate text-sm font-medium text-[var(--text-primary)]">
                      {t(`cleaner.target.${entry.id}`)}
                    </span>
                    <span className="tabular-nums text-xs text-[var(--text-muted)]">
                      {entry.files} {t("cleaner.files")}
                    </span>
                  </div>
                  <div className="h-1 w-full overflow-hidden rounded-full bg-white/[0.06]">
                    <div
                      className="h-full origin-left rounded-full bg-[var(--accent)]/80 transition-transform duration-300 ease-[var(--ease-fluent)]"
                      style={{ transform: `scaleX(${ratio})` }}
                    />
                  </div>
                </div>
              </div>

              <span className="tabular-nums shrink-0 font-mono text-sm font-semibold text-[var(--accent)]">
                {formatBytes(entry.bytes)}
              </span>
            </label>
          );
        })}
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
