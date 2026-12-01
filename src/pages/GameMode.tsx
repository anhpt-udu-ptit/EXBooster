import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { Plus, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { GameStateView, Settings } from "../types";

interface GameModeProps {
  settings: Settings;
  onSettingsChanged: (s: Settings) => void;
}

export default function GameMode({
  settings,
  onSettingsChanged,
}: GameModeProps) {
  const { t } = useTranslation();
  const [state, setState] = useState<GameStateView>({
    active: false,
    game: null,
    pid: null,
    suspendedCount: 0,
  });
  const [newGame, setNewGame] = useState("");
  const [newSuspend, setNewSuspend] = useState("");
  const [err, setErr] = useState<string | null>(null);

  useEffect(() => {
    void invoke<GameStateView>("get_game_state")
      .then(setState)
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    void listen<GameStateView>("game-state", (ev) => {
      setState(ev.payload);
    }).then((fn) => {
      unlisten = fn;
    });

    return () => {
      if (unlisten) unlisten();
    };
  }, []);

  const persist = async (next: Settings) => {
    setErr(null);
    try {
      await invoke("save_settings", { settings: next });
      onSettingsChanged(next);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const addGame = () => {
    const val = newGame.trim();
    if (!val || settings.gameExes.includes(val)) return;
    setNewGame("");
    void persist({ ...settings, gameExes: [...settings.gameExes, val] });
  };

  const addSuspend = () => {
    const val = newSuspend.trim();
    if (!val || settings.suspendExes.includes(val)) return;
    setNewSuspend("");
    void persist({ ...settings, suspendExes: [...settings.suspendExes, val] });
  };

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="text-xl font-bold text-slate-100">
            {t("gamemode.title")}
          </h2>
          <p className="text-xs text-slate-400">{t("gamemode.subtitle")}</p>
        </div>
        <button
          type="button"
          onClick={() =>
            void persist({
              ...settings,
              gameModeEnabled: !settings.gameModeEnabled,
            })
          }
          className={`rounded-lg px-4 py-2 text-xs font-bold ${
            settings.gameModeEnabled
              ? "bg-cyan-400 text-slate-950"
              : "bg-slate-800 text-slate-300"
          }`}
        >
          {settings.gameModeEnabled
            ? t("common.enabled")
            : t("common.disabled")}
        </button>
      </div>

      {err && (
        <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
          {err}
        </div>
      )}

      <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-5">
        <div className="flex items-center justify-between">
          <span className="text-sm font-medium text-slate-300">
            {t("gamemode.statusLabel")}
          </span>
          {state.active ? (
            <span className="rounded-full bg-emerald-950 px-3 py-1 text-xs font-semibold text-emerald-300 ring-1 ring-emerald-700">
              {t("gamemode.activeGame", {
                game: state.game,
                pid: state.pid,
                count: state.suspendedCount,
              })}
            </span>
          ) : (
            <span className="rounded-full bg-slate-800 px-3 py-1 text-xs text-slate-400">
              {t("gamemode.idle")}
            </span>
          )}
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-2">
          <label className="block text-xs font-medium text-slate-300">
            {t("gamemode.standbyThreshold")}
          </label>
          <input
            type="number"
            min={256}
            step={128}
            value={settings.standbyThresholdMb}
            onChange={(e) => {
              const v = Number(e.target.value);
              if (Number.isFinite(v) && v >= 256) {
                void persist({ ...settings, standbyThresholdMb: v });
              }
            }}
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-slate-100"
          />
        </div>

        <div className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-2">
          <label className="block text-xs font-medium text-slate-300">
            {t("gamemode.timerRes")}
          </label>
          <select
            value={settings.timerResolution100ns}
            onChange={(e) =>
              void persist({
                ...settings,
                timerResolution100ns: Number(e.target.value),
              })
            }
            className="w-full rounded-lg border border-slate-700 bg-slate-950 px-3 py-2 text-sm text-slate-100"
          >
            <option value={5000}>{t("gamemode.timer05")}</option>
            <option value={10000}>{t("gamemode.timer10")}</option>
          </select>
        </div>
      </div>

      <div className="grid gap-5 sm:grid-cols-2">
        <section className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-3">
          <h3 className="text-sm font-semibold text-slate-100">
            {t("gamemode.customGames")}
          </h3>
          <div className="flex gap-2">
            <input
              type="text"
              value={newGame}
              onChange={(e) => setNewGame(e.target.value)}
              placeholder={t("gamemode.exePlaceholder")}
              className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-slate-100"
            />
            <button
              type="button"
              onClick={addGame}
              className="inline-flex items-center gap-1 rounded-lg bg-cyan-400 px-3 py-1.5 text-xs font-semibold text-slate-950"
            >
              <Plus className="h-3.5 w-3.5" />
              {t("gamemode.add")}
            </button>
          </div>
          <div className="flex flex-wrap gap-2">
            {settings.gameExes.map((exe) => (
              <span
                key={exe}
                className="inline-flex items-center gap-1.5 rounded-md bg-slate-950 px-2.5 py-1 text-xs text-slate-200 ring-1 ring-slate-800"
              >
                {exe}
                <button
                  type="button"
                  onClick={() =>
                    void persist({
                      ...settings,
                      gameExes: settings.gameExes.filter((x) => x !== exe),
                    })
                  }
                  className="text-slate-400 hover:text-rose-400"
                >
                  <X className="h-3 w-3" />
                </button>
              </span>
            ))}
          </div>
        </section>

        <section className="rounded-xl border border-slate-800 bg-slate-900/70 p-4 space-y-3">
          <h3 className="text-sm font-semibold text-slate-100">
            {t("gamemode.suspendList")}
          </h3>
          <div className="flex gap-2">
            <input
              type="text"
              value={newSuspend}
              onChange={(e) => setNewSuspend(e.target.value)}
              placeholder={t("gamemode.exePlaceholder")}
              className="flex-1 rounded-lg border border-slate-700 bg-slate-950 px-3 py-1.5 text-xs text-slate-100"
            />
            <button
              type="button"
              onClick={addSuspend}
              className="inline-flex items-center gap-1 rounded-lg bg-cyan-400 px-3 py-1.5 text-xs font-semibold text-slate-950"
            >
              <Plus className="h-3.5 w-3.5" />
              {t("gamemode.add")}
            </button>
          </div>
          <div className="flex flex-wrap gap-2">
            {settings.suspendExes.map((exe) => (
              <span
                key={exe}
                className="inline-flex items-center gap-1.5 rounded-md bg-slate-950 px-2.5 py-1 text-xs text-slate-200 ring-1 ring-slate-800"
              >
                {exe}
                <button
                  type="button"
                  onClick={() =>
                    void persist({
                      ...settings,
                      suspendExes: settings.suspendExes.filter(
                        (x) => x !== exe
                      ),
                    })
                  }
                  className="text-slate-400 hover:text-rose-400"
                >
                  <X className="h-3 w-3" />
                </button>
              </span>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
