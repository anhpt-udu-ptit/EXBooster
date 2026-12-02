import { useCallback, useEffect, useState } from "react";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  Clock,
  History,
  RotateCcw,
  ShieldCheck,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { tauriInvoke } from "../lib/tauri";
import { RestoreReport, Session } from "../types";

export default function Restore({ onChanged }: { onChanged: () => void }) {
  const { t } = useTranslation();
  const [sessions, setSessions] = useState<Session[]>([]);
  const [busy, setBusy] = useState(false);
  const [confirmAll, setConfirmAll] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [failedList, setFailedList] = useState<string[]>([]);
  const [err, setErr] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setSessions(await tauriInvoke<Session[]>("list_snapshots"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const applyReport = async (r: RestoreReport) => {
    setMsg(t("restore.done", { count: r.restored }));
    setFailedList(r.failed);
    await load();
    onChanged();
  };

  const handleRestoreSession = async (id: string) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    setFailedList([]);
    try {
      const r = await tauriInvoke<RestoreReport>("restore_snapshot", { id });
      await applyReport(r);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleRestoreTweak = async (id: string) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    setFailedList([]);
    try {
      const r = await tauriInvoke<RestoreReport>("revert_tweak", { id });
      await applyReport(r);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleRestoreAll = async () => {
    setConfirmAll(false);
    setBusy(true);
    setErr(null);
    setMsg(null);
    setFailedList([]);
    try {
      const r = await tauriInvoke<RestoreReport>("restore_all");
      await applyReport(r);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <div className="flex items-center gap-2.5">
            <h2 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
              {t("restore.title")}
            </h2>
            <span className="inline-flex items-center gap-1 rounded-full border border-[var(--border-default)] bg-white/[0.04] px-2.5 py-0.5 text-[11px] text-[var(--text-secondary)]">
              <ShieldCheck className="h-3.5 w-3.5 text-[var(--safe)]" />
              <span>{t("restore.baselineBadge")}</span>
            </span>
          </div>
          <p className="text-[13px] text-[var(--text-secondary)]">
            {t("restore.timelineHint")}
          </p>
        </div>

        {sessions.length > 0 && (
          <button
            type="button"
            disabled={busy}
            onClick={() => setConfirmAll(true)}
            className="fluent-btn-danger px-4 py-2 text-xs"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            <span>{t("restore.restoreAll")}</span>
          </button>
        )}
      </div>

      {msg && (
        <div className="flex items-center gap-2 rounded-lg border border-[var(--safe-border)] bg-[var(--safe-bg)] p-3 text-xs text-[var(--safe-text)]">
          <CheckCircle2 className="h-4 w-4 shrink-0" />
          <span>{msg}</span>
        </div>
      )}

      {failedList.length > 0 && (
        <div className="space-y-1.5 rounded-lg border border-[var(--expert-border)] bg-[var(--expert-bg)] p-3.5 text-xs text-[var(--expert-text)]">
          <div className="flex items-center gap-2 font-semibold">
            <AlertTriangle className="h-4 w-4 shrink-0" />
            <span>
              {t("restore.partialFailed", { count: failedList.length })}
            </span>
          </div>
          <ul className="list-disc space-y-0.5 pl-6 font-mono text-[11px]">
            {failedList.map((item, idx) => (
              <li key={idx}>{item}</li>
            ))}
          </ul>
        </div>
      )}

      {err && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] p-3 font-mono text-xs text-[var(--danger-text)]">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
          <span>{err}</span>
        </div>
      )}

      {sessions.length === 0 ? (
        <div className="fluent-card flex items-center gap-3 rounded-xl p-6 text-sm text-[var(--text-muted)]">
          <History className="h-5 w-5 shrink-0 text-[var(--text-muted)]" />
          <span>{t("restore.empty")}</span>
        </div>
      ) : (
        <div className="relative space-y-4 pl-6 before:absolute before:bottom-3 before:left-[9px] before:top-3 before:w-px before:bg-[var(--border-default)]">
          {sessions.map((s, idx) => {
            const uniqueTweaks = Array.from(
              new Set(s.entries.map((e) => e.tweakId))
            );
            return (
              <div key={s.id} className="relative">
                <span
                  aria-hidden="true"
                  className={`absolute -left-6 top-5 flex h-5 w-5 items-center justify-center rounded-full border ${
                    idx === 0
                      ? "border-[var(--accent)] bg-[var(--accent-subtle)]"
                      : "border-[var(--border-strong)] bg-[var(--surface-canvas)]"
                  }`}
                >
                  <span
                    className={`h-2 w-2 rounded-full ${
                      idx === 0 ? "bg-[var(--accent)]" : "bg-[var(--text-muted)]"
                    }`}
                  />
                </span>

                <div className="fluent-card space-y-3 rounded-xl p-4">
                  <div className="flex flex-wrap items-start justify-between gap-3">
                    <div className="space-y-1">
                      <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                        {s.label}
                      </h3>
                      <div className="tabular-nums flex flex-wrap items-center gap-2 text-xs text-[var(--text-muted)]">
                        <span className="inline-flex items-center gap-1">
                          <Clock className="h-3.5 w-3.5" />
                          {new Date(s.createdAtUnix * 1000).toLocaleString()}
                        </span>
                        <span className="rounded border border-[var(--border-subtle)] bg-white/[0.04] px-2 py-0.5 text-[var(--text-secondary)]">
                          {s.entries.length} {t("restore.entriesCount")}
                        </span>
                        <span
                          className={`inline-flex items-center gap-1 rounded border px-2 py-0.5 ${
                            s.restorePointCreated
                              ? "border-[var(--safe-border)] bg-[var(--safe-bg)] text-[var(--safe-text)]"
                              : "border-[var(--border-subtle)] bg-white/[0.03] text-[var(--text-muted)]"
                          }`}
                        >
                          {s.restorePointCreated
                            ? t("restore.restorePointOk")
                            : t("restore.restorePointNo")}
                        </span>
                      </div>
                    </div>

                    <button
                      type="button"
                      disabled={busy}
                      onClick={() => handleRestoreSession(s.id)}
                      className="fluent-btn-secondary px-3 py-1.5 text-xs"
                    >
                      <RotateCcw className="h-3.5 w-3.5 text-[var(--accent)]" />
                      <span>{t("restore.restoreSession")}</span>
                    </button>
                  </div>

                  <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3">
                    <p className="text-[11px] text-[var(--text-muted)]">
                      {t("restore.tweakRevertHint")}
                    </p>
                    <div className="flex flex-wrap gap-2">
                      {uniqueTweaks.map((tid) => (
                        <button
                          key={tid}
                          type="button"
                          disabled={busy}
                          onClick={() => handleRestoreTweak(tid)}
                          className="fluent-inset inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-mono text-xs text-[var(--text-secondary)] transition-colors hover:border-[var(--accent-border)] hover:text-[var(--text-primary)] disabled:opacity-50"
                        >
                          <RotateCcw className="h-3 w-3 text-[var(--accent)]" />
                          <span>{tid}</span>
                        </button>
                      ))}
                    </div>
                  </div>
                </div>
              </div>
            );
          })}
        </div>
      )}

      <ConfirmModal
        open={confirmAll}
        danger
        title={t("restore.restoreAllConfirmTitle")}
        body={t("restore.restoreAllConfirmBody")}
        onConfirm={handleRestoreAll}
        onCancel={() => setConfirmAll(false)}
      />
    </div>
  );
}
