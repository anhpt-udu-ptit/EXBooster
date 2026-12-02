import { useState } from "react";
import {
  Activity,
  Gamepad2,
  History,
  Home,
  PanelLeftClose,
  PanelLeftOpen,
  Settings,
  Sliders,
  Sparkles,
} from "lucide-react";
import { motion } from "motion/react";
import { useTranslation } from "react-i18next";
import { PageId } from "../types";

interface SidebarProps {
  page: PageId;
  onSelect: (p: PageId) => void;
  snapshotCount: number;
}

export default function Sidebar({
  page,
  onSelect,
  snapshotCount,
}: SidebarProps) {
  const { t } = useTranslation();
  const [collapsed, setCollapsed] = useState(false);

  const items: { id: PageId; label: string; icon: typeof Home }[] = [
    { id: "home", label: t("nav.home"), icon: Home },
    { id: "tweaks", label: t("nav.tweaks"), icon: Sliders },
    { id: "gamemode", label: t("nav.gamemode"), icon: Gamepad2 },
    { id: "cleaner", label: t("nav.cleaner"), icon: Sparkles },
    { id: "monitor", label: t("nav.monitor"), icon: Activity },
    { id: "restore", label: t("nav.restore"), icon: History },
    { id: "settings", label: t("nav.settings"), icon: Settings },
  ];

  return (
    <aside
      className={`fluent-mica flex shrink-0 flex-col border-r p-3 transition-[width] duration-200 ease-[var(--ease-fluent)] ${
        collapsed ? "w-[68px]" : "w-60"
      }`}
    >
      <div className="mb-5 space-y-1.5 px-1.5 pt-1">
        <div
          className={`flex items-center ${
            collapsed ? "justify-center" : "justify-between"
          }`}
        >
          {!collapsed && (
            <div className="flex items-center gap-2.5">
              <div className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg border border-[var(--border-default)] bg-[#141417] shadow-[var(--highlight-top)]">
                <svg
                  width="20"
                  height="20"
                  viewBox="0 0 24 24"
                  fill="none"
                  aria-hidden="true"
                >
                  <path d="M3.5 5 H19.5 L17.5 8.5 H3.5 Z" fill="#FAFAFA" />
                  <path d="M3.5 10.25 H15.5 L13.5 13.75 H3.5 Z" fill="#A1A1AA" />
                  <path d="M3.5 15.5 H19.5 L17.5 19 H3.5 Z" fill="#FAFAFA" />
                  <path d="M17.5 10.25 H20.8 L18.3 13.75 H15 Z" fill="#A1A1AA" />
                </svg>
              </div>
              <h1 className="text-base tracking-[-0.025em] leading-none">
                {t("app.title") === "EXBooster" ? (
                  <>
                    <span className="font-bold text-[var(--text-primary)]">EX</span>
                    <span className="font-medium text-[#A1A1AA]">Booster</span>
                  </>
                ) : (
                  <span className="font-semibold text-[var(--text-primary)]">
                    {t("app.title")}
                  </span>
                )}
              </h1>
            </div>
          )}

          <button
            type="button"
            onClick={() => setCollapsed((prev) => !prev)}
            title={collapsed ? t("nav.expand") : t("nav.collapse")}
            aria-label={collapsed ? t("nav.expand") : t("nav.collapse")}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-md text-[var(--text-secondary)] transition-colors hover:bg-white/[0.07] hover:text-[var(--text-primary)]"
          >
            {collapsed ? (
              <PanelLeftOpen className="h-4 w-4" />
            ) : (
              <PanelLeftClose className="h-4 w-4" />
            )}
          </button>
        </div>

        {!collapsed && (
          <p className="text-[11px] leading-snug text-[var(--text-muted)]">
            {t("app.subtitle")}
          </p>
        )}
      </div>

      <nav className="flex-1 space-y-1" aria-label={t("app.title")}>
        {items.map((item) => {
          const Icon = item.icon;
          const active = page === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelect(item.id)}
              title={collapsed ? item.label : undefined}
              aria-current={active ? "page" : undefined}
              className={`group relative flex w-full items-center rounded-lg px-2.5 py-2 text-[13px] font-medium transition-colors duration-150 ${
                collapsed ? "justify-center" : "justify-between"
              } ${
                active
                  ? "bg-white/[0.08] text-[var(--text-primary)] shadow-[var(--highlight-top)]"
                  : "text-[var(--text-secondary)] hover:bg-white/[0.05] hover:text-[var(--text-primary)]"
              }`}
            >
              {active && (
                <motion.span
                  layoutId="sidebar-active-pill"
                  transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
                  className="absolute left-0 top-1/2 h-4 w-[3px] -translate-y-1/2 rounded-full bg-[var(--accent)]"
                />
              )}

              <span className="flex min-w-0 items-center gap-2.5">
                <Icon
                  className={`h-4 w-4 shrink-0 transition-colors ${
                    active
                      ? "text-[var(--accent)]"
                      : "text-[var(--text-muted)] group-hover:text-[var(--text-secondary)]"
                  }`}
                />
                {!collapsed && <span className="truncate">{item.label}</span>}
              </span>

              {!collapsed && item.id === "restore" && snapshotCount > 0 && (
                <span className="tabular-nums rounded-full border border-[var(--accent-border)] bg-[var(--accent-subtle)] px-2 py-0.5 text-[11px] font-semibold text-[var(--accent-text)]">
                  {snapshotCount}
                </span>
              )}

              {collapsed && item.id === "restore" && snapshotCount > 0 && (
                <span className="absolute right-1.5 top-1.5 h-1.5 w-1.5 rounded-full bg-[var(--accent)]" />
              )}
            </button>
          );
        })}
      </nav>
    </aside>
  );
}
