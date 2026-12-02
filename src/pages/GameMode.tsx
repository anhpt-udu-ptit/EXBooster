import { useEffect, useState } from "react";
import {
  AlertCircle,
  CheckSquare,
  Clock,
  Gamepad2,
  Layers,
  MemoryStick,
  Plus,
  ShieldCheck,
  X,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { tauriInvoke, tauriListen } from "../lib/tauri";
import { AutoSelectTargets, GameStateView, Settings } from "../types";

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
    void tauriInvoke<GameStateView>("get_game_state")
      .then(setState)
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    void tauriListen<GameStateView>("game-state", (ev) => {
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
      await tauriInvoke("save_settings", { settings: next });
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
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="space-y-1">
          <h2 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
            {t("gamemode.title")}
          </h2>
          <p className="text-[13px] text-[var(--text-secondary)]">
            {t("gamemode.subtitle")}
          </p>
        </div>

        <div className="flex items-center gap-3">
          <span className="text-xs font-medium text-[var(--text-secondary)]">
            {settings.gameModeEnabled
              ? t("common.enabled")
              : t("common.disabled")}
          </span>
          <button
            type="button"
            role="switch"
            aria-checked={settings.gameModeEnabled}
            aria-label={t("gamemode.title")}
            data-checked={settings.gameModeEnabled ? "true" : "false"}
            onClick={() =>
              void persist({
                ...settings,
                gameModeEnabled: !settings.gameModeEnabled,
              })
            }
            className="fluent-switch"
          >
            <span className="fluent-switch-thumb" />
          </button>
        </div>
      </div>

      {err && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] p-3 font-mono text-xs text-[var(--danger-text)]">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
          <span>{err}</span>
        </div>
      )}

      <div className="fluent-card rounded-xl p-5">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-3">
            <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-[var(--border-default)] bg-white/[0.04] text-[var(--accent)]">
              <Gamepad2 className="h-5 w-5" />
            </div>
            <span className="text-sm font-medium text-[var(--text-primary)]">
              {t("gamemode.statusLabel")}
            </span>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <span className="inline-flex items-center gap-1.5 rounded-full border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2.5 py-1 text-[11px] font-medium text-[var(--safe-text)]">
              <ShieldCheck className="h-3.5 w-3.5" />
              <span>{t("gamemode.valorantReady")}</span>
            </span>

            {state.active ? (
              <span className="tabular-nums inline-flex items-center gap-2 rounded-full border border-[var(--safe-border)] bg-[var(--safe-bg)] px-3.5 py-1 text-xs font-semibold text-[var(--safe-text)]">
                <span className="fluent-pulse-dot text-[var(--safe)]" />
                <span>
                  {t("gamemode.activeGame", {
                    game: state.game,
                    pid: state.pid,
                    count: state.suspendedCount,
                  })}
                </span>
              </span>
            ) : (
              <span className="inline-flex items-center gap-2 rounded-full border border-[var(--border-default)] bg-white/[0.04] px-3.5 py-1 text-xs text-[var(--text-secondary)]">
                {settings.gameModeEnabled && (
                  <span className="fluent-pulse-dot text-[var(--accent)]" />
                )}
                <span>{t("gamemode.idle")}</span>
              </span>
            )}
          </div>
        </div>
      </div>

      <div className="grid gap-4 sm:grid-cols-2">
        <div className="fluent-card space-y-2.5 rounded-xl p-4">
          <label
            htmlFor="standby-threshold"
            className="flex items-center gap-2 text-xs font-medium text-[var(--text-secondary)]"
          >
            <MemoryStick className="h-4 w-4 text-[var(--accent)]" />
            <span>{t("gamemode.standbyThreshold")}</span>
          </label>
          <input
            id="standby-threshold"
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
            className="fluent-input tabular-nums w-full px-3 py-2 text-sm"
          />
        </div>

        <div className="fluent-card space-y-2.5 rounded-xl p-4">
          <label
            htmlFor="timer-resolution"
            className="flex items-center gap-2 text-xs font-medium text-[var(--text-secondary)]"
          >
            <Clock className="h-4 w-4 text-[var(--accent)]" />
            <span>{t("gamemode.timerRes")}</span>
          </label>
          <select
            id="timer-resolution"
            value={settings.timerResolution100ns}
            onChange={(e) =>
              void persist({
                ...settings,
                timerResolution100ns: Number(e.target.value),
              })
            }
            className="fluent-input tabular-nums w-full px-3 py-2 text-sm"
          >
            <option value={5000}>{t("gamemode.timer05")}</option>
            <option value={10000}>{t("gamemode.timer10")}</option>
          </select>
        </div>
      </div>

      <div className="grid gap-5 sm:grid-cols-2">
        <section className="fluent-card space-y-3 rounded-xl p-4">
          <div className="flex items-center gap-2">
            <Gamepad2 className="h-4 w-4 text-[var(--accent)]" />
            <h3 className="text-sm font-semibold text-[var(--text-primary)]">
              {t("gamemode.customGames")}
            </h3>
          </div>
          <div className="flex gap-2">
            <input
              type="text"
              value={newGame}
              onChange={(e) => setNewGame(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") addGame();
              }}
              placeholder={t("gamemode.exePlaceholder")}
              className="fluent-input flex-1 px-3 py-1.5 text-xs"
            />
            <button
              type="button"
              onClick={addGame}
              className="fluent-btn-primary px-3 py-1.5 text-xs"
            >
              <Plus className="h-3.5 w-3.5" />
              <span>{t("gamemode.add")}</span>
            </button>
          </div>
          <div className="flex flex-wrap gap-2">
            {settings.gameExes.map((exe) => (
              <span
                key={exe}
                className="fluent-inset inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-mono text-xs text-[var(--text-primary)]"
              >
                <span>{exe}</span>
                <button
                  type="button"
                  aria-label={exe}
                  onClick={() =>
                    void persist({
                      ...settings,
                      gameExes: settings.gameExes.filter((x) => x !== exe),
                    })
                  }
                  className="text-[var(--text-muted)] transition-colors hover:text-[var(--danger-text)]"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </span>
            ))}
          </div>
        </section>

        <section className="fluent-card space-y-3 rounded-xl p-4">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex items-center gap-2">
              <Layers className="h-4 w-4 text-[var(--accent)]" />
              <h3 className="text-sm font-semibold text-[var(--text-primary)]">
                {t("gamemode.suspendList")}
              </h3>
            </div>
            <div className="flex items-center gap-2">
              {settings.suspendExes.length > 0 && (
                <button
                  type="button"
                  onClick={() => void persist({ ...settings, suspendExes: [] })}
                  className="fluent-btn-secondary px-2.5 py-1 text-xs"
                >
                  <X className="h-3.5 w-3.5" />
                  <span>{t("batch.clear")}</span>
                </button>
              )}
              <button
                type="button"
                onClick={() => {
                  void tauriInvoke<AutoSelectTargets>("auto_select_background")
                    .then((targets) => {
                      const merged = [...settings.suspendExes];
                      for (const exe of targets.safeExes) {
                        if (
                          !merged.some(
                            (x) => x.toLowerCase() === exe.toLowerCase()
                          )
                        ) {
                          merged.push(exe);
                        }
                      }
                      return persist({ ...settings, suspendExes: merged });
                    })
                    .catch((e) =>
                      setErr(e instanceof Error ? e.message : String(e))
                    );
                }}
                className="fluent-btn-secondary px-2.5 py-1 text-xs"
              >
                <CheckSquare className="h-3.5 w-3.5 text-[var(--safe-text)]" />
                <span>{t("gamemode.autoSelect")}</span>
              </button>
            </div>
          </div>
          <div className="flex gap-2">
            <input
              type="text"
              value={newSuspend}
              onChange={(e) => setNewSuspend(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === "Enter") addSuspend();
              }}
              placeholder={t("gamemode.exePlaceholder")}
              className="fluent-input flex-1 px-3 py-1.5 text-xs"
            />
            <button
              type="button"
              onClick={addSuspend}
              className="fluent-btn-primary px-3 py-1.5 text-xs"
            >
              <Plus className="h-3.5 w-3.5" />
              <span>{t("gamemode.add")}</span>
            </button>
          </div>
          <div className="flex flex-wrap gap-2">
            {settings.suspendExes.map((exe) => (
              <span
                key={exe}
                className="fluent-inset inline-flex items-center gap-1.5 rounded-md px-2.5 py-1 font-mono text-xs text-[var(--text-primary)]"
              >
                <span>{exe}</span>
                <button
                  type="button"
                  aria-label={exe}
                  onClick={() =>
                    void persist({
                      ...settings,
                      suspendExes: settings.suspendExes.filter(
                        (x) => x !== exe
                      ),
                    })
                  }
                  className="text-[var(--text-muted)] transition-colors hover:text-[var(--danger-text)]"
                >
                  <X className="h-3.5 w-3.5" />
                </button>
              </span>
            ))}
          </div>
        </section>
      </div>
    </div>
  );
}
