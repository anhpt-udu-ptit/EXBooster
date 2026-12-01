import { useCallback, useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { RotateCcw } from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { RestoreReport, Session } from "../types";

export default function Restore({ onChanged }: { onChanged: () => void }) {
  const { t } = useTranslation();
  const [sessions, setSessions] = useState<Session[]>([]);
  const [busy, setBusy] = useState(false);
  const [confirmAll, setConfirmAll] = useState(false);
  const [msg, setMsg] = useState<string | null>(null);
  const [err, setErr] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setSessions(await invoke<Session[]>("list_snapshots"));
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const handleRestoreSession = async (id: string) => {
    setBusy(true);
    setErr(null);
    setMsg(null);
    try {
      const r = await invoke<RestoreReport>("restore_snapshot", { id });
      setMsg(t("restore.done", { count: r.restored }));
      await load();
      onChanged();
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
    try {
      const r = await invoke<RestoreReport>("revert_tweak", { id });
      setMsg(t("restore.done", { count: r.restored }));
      await load();
      onChanged();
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
    try {
      const r = await invoke<RestoreReport>("restore_all");
      setMsg(t("restore.done", { count: r.restored }));
      await load();
      onChanged();
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="space-y-5">
      <div className="flex items-center justify-between">
        <h2 className="text-xl font-bold text-slate-100">
          {t("restore.title")}
        </h2>
        {sessions.length > 0 && (
          <button
            type="button"
            disabled={busy}
            onClick={() => setConfirmAll(true)}
            className="inline-flex items-center gap-2 rounded-lg bg-amber-400 px-4 py-2 text-xs font-bold text-slate-950 hover:bg-amber-300 disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            {t("restore.restoreAll")}
          </button>
        )}
      </div>

      {msg && (
        <div className="rounded-lg border border-emerald-800 bg-emerald-950/60 p-3 text-xs text-emerald-200">
          {msg}
        </div>
      )}
      {err && (
        <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
          {err}
        </div>
      )}

      {sessions.length === 0 ? (
        <p className="rounded-xl border border-slate-800 bg-slate-900/50 p-6 text-sm text-slate-400">
          {t("restore.empty")}
        </p>
      ) : (
        <div className="space-y-4">
          {sessions.map((s) => {
            const uniqueTweaks = Array.from(
              new Set(s.entries.map((e) => e.tweakId))
            );
            return (
              <div
                key={s.id}
                className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-3"
              >
                <div className="flex flex-wrap items-center justify-between gap-2">
                  <div>
                    <h3 className="font-semibold text-slate-100">{s.label}</h3>
                    <p className="text-xs text-slate-400">
                      {new Date(s.createdAtUnix * 1000).toLocaleString()} •{" "}
                      {s.entries.length} {t("restore.entriesCount")} •{" "}
                      {s.restorePointCreated
                        ? t("restore.restorePointOk")
                        : t("restore.restorePointNo")}
                    </p>
                  </div>
                  <button
                    type="button"
                    disabled={busy}
                    onClick={() => handleRestoreSession(s.id)}
                    className="rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-cyan-500 disabled:opacity-50"
                  >
                    {t("restore.restoreSession")}
                  </button>
                </div>

                <div className="flex flex-wrap gap-2">
                  {uniqueTweaks.map((tid) => (
                    <button
                      key={tid}
                      type="button"
                      disabled={busy}
                      onClick={() => handleRestoreTweak(tid)}
                      className="inline-flex items-center gap-1 rounded-md bg-slate-950 px-2.5 py-1 text-xs text-slate-300 ring-1 ring-slate-800 hover:ring-cyan-500"
                    >
                      <RotateCcw className="h-3 w-3 text-cyan-400" />
                      {tid}
                    </button>
                  ))}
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
