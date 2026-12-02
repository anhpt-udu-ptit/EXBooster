import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Copy, Minus, RefreshCw, Square, X } from "lucide-react";
import { useTranslation } from "react-i18next";
import { isTauriRuntime } from "../lib/tauri";

interface TitleBarProps {
  onRefresh?: () => void;
  refreshing?: boolean;
}

export default function TitleBar({
  onRefresh,
  refreshing = false,
}: TitleBarProps) {
  const { t } = useTranslation();
  const [maximized, setMaximized] = useState(false);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const win = getCurrentWindow();
    let active = true;
    void win
      .isMaximized()
      .then((m) => {
        if (active) setMaximized(m);
      })
      .catch(() => {});

    let unlisten: (() => void) | undefined;
    void win
      .onResized(() => {
        void win
          .isMaximized()
          .then((m) => {
            if (active) setMaximized(m);
          })
          .catch(() => {});
      })
      .then((fn) => {
        unlisten = fn;
      })
      .catch(() => {});

    return () => {
      active = false;
      if (unlisten) unlisten();
    };
  }, []);

  const handleMinimize = () => {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().minimize();
  };

  const handleToggleMaximize = () => {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().toggleMaximize();
  };

  const handleClose = () => {
    if (!isTauriRuntime()) return;
    void getCurrentWindow().close();
  };

  return (
    <header
      data-tauri-drag-region
      className="fluent-mica flex h-9 shrink-0 select-none items-center justify-between border-b border-[var(--border-subtle)] bg-[#09090b]/90 pl-3.5"
    >
      <div
        data-tauri-drag-region
        className="flex min-w-0 flex-1 items-center gap-2.5"
      >
        <div
          data-tauri-drag-region
          className="flex h-5 w-5 shrink-0 items-center justify-center rounded-[5px] border border-[var(--border-subtle)] bg-[#141417]"
        >
          <svg
            width="13"
            height="13"
            viewBox="0 0 24 24"
            fill="none"
            aria-hidden="true"
            className="pointer-events-none"
          >
            <path d="M3.5 5 H19.5 L17.5 8.5 H3.5 Z" fill="#FAFAFA" />
            <path d="M3.5 10.25 H15.5 L13.5 13.75 H3.5 Z" fill="#A1A1AA" />
            <path d="M3.5 15.5 H19.5 L17.5 19 H3.5 Z" fill="#FAFAFA" />
            <path d="M17.5 10.25 H20.8 L18.3 13.75 H15 Z" fill="#A1A1AA" />
          </svg>
        </div>
        <span
          data-tauri-drag-region
          className="truncate text-[12px] font-medium tracking-tight text-[var(--text-secondary)]"
        >
          {t("app.title")}
        </span>
      </div>

      <div className="flex h-full shrink-0 items-stretch">
        {onRefresh && (
          <button
            type="button"
            disabled={refreshing}
            onClick={onRefresh}
            aria-label={t("window.refresh")}
            title={t("window.refresh")}
            className="flex w-10 items-center justify-center text-[var(--text-secondary)] transition-colors hover:bg-white/[0.08] hover:text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-45"
          >
            <RefreshCw
              className={`h-3.5 w-3.5 ${refreshing ? "animate-spin" : ""}`}
            />
          </button>
        )}
        <button
          type="button"
          onClick={handleMinimize}
          aria-label={t("window.minimize")}
          title={t("window.minimize")}
          className="flex w-11 items-center justify-center text-[var(--text-secondary)] transition-colors hover:bg-white/[0.08] hover:text-[var(--text-primary)]"
        >
          <Minus className="h-3.5 w-3.5" />
        </button>
        <button
          type="button"
          onClick={handleToggleMaximize}
          aria-label={maximized ? t("window.restore") : t("window.maximize")}
          title={maximized ? t("window.restore") : t("window.maximize")}
          className="flex w-11 items-center justify-center text-[var(--text-secondary)] transition-colors hover:bg-white/[0.08] hover:text-[var(--text-primary)]"
        >
          {maximized ? (
            <Copy className="h-3 w-3" />
          ) : (
            <Square className="h-3 w-3" />
          )}
        </button>
        <button
          type="button"
          onClick={handleClose}
          aria-label={t("window.close")}
          title={t("window.close")}
          className="flex w-11 items-center justify-center text-[var(--text-secondary)] transition-colors hover:bg-[#dc2626] hover:text-white"
        >
          <X className="h-3.5 w-3.5" />
        </button>
      </div>
    </header>
  );
}
