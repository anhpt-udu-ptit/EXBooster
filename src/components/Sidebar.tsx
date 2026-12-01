import {
  Activity,
  Gamepad2,
  History,
  Home,
  Settings,
  Sliders,
  Sparkles,
  Zap,
} from "lucide-react";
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
    <aside className="flex w-60 shrink-0 flex-col border-r border-slate-800 bg-slate-900/90 p-4">
      <div className="mb-6 flex items-center gap-2.5 px-2">
        <div className="flex h-9 w-9 items-center justify-center rounded-lg bg-cyan-400/15 text-cyan-400 ring-1 ring-cyan-400/30">
          <Zap className="h-5 w-5" />
        </div>
        <div>
          <h1 className="text-lg font-bold tracking-tight text-cyan-400">
            {t("app.title")}
          </h1>
          <p className="text-[11px] text-slate-400">{t("app.subtitle")}</p>
        </div>
      </div>

      <nav className="flex-1 space-y-1">
        {items.map((item) => {
          const Icon = item.icon;
          const active = page === item.id;
          return (
            <button
              key={item.id}
              type="button"
              onClick={() => onSelect(item.id)}
              className={`flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-sm font-medium transition ${
                active
                  ? "bg-cyan-400/15 text-cyan-300 ring-1 ring-cyan-400/30"
                  : "text-slate-300 hover:bg-slate-800/80 hover:text-slate-100"
              }`}
            >
              <span className="flex items-center gap-2.5">
                <Icon className="h-4 w-4" />
                {item.label}
              </span>
              {item.id === "restore" && snapshotCount > 0 && (
                <span className="rounded-full bg-slate-800 px-2 py-0.5 text-xs text-cyan-300">
                  {snapshotCount}
                </span>
              )}
            </button>
          );
        })}
      </nav>
    </aside>
  );
}
