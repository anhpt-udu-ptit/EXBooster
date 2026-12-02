import { ReactNode } from "react";
import { ShieldAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import Sidebar from "./Sidebar";
import TitleBar from "./TitleBar";
import type { AppearanceSettings } from "../lib/appearance";
import { PageId } from "../types";

interface LayoutProps {
  page: PageId;
  onSelectPage: (p: PageId) => void;
  snapshotCount: number;
  isElevated: boolean;
  appearance: AppearanceSettings;
  onRefresh?: () => void;
  refreshing?: boolean;
  loadingOverlay?: ReactNode;
  children: ReactNode;
}

export default function Layout({
  page,
  onSelectPage,
  snapshotCount,
  isElevated,
  appearance,
  onRefresh,
  refreshing = false,
  loadingOverlay,
  children,
}: LayoutProps) {
  const { t } = useTranslation();

  return (
    <div className="relative z-0 flex h-screen flex-col overflow-hidden text-[var(--text-primary)]">
      {appearance.wallpaperDataUrl && (
        <div
          aria-hidden="true"
          className="pointer-events-none fixed inset-0 -z-10 overflow-hidden"
        >
          <img
            src={appearance.wallpaperDataUrl}
            alt=""
            className="h-full w-full scale-105 object-cover"
          />
          <div
            className="absolute inset-0"
            style={{
              backdropFilter: `blur(${appearance.blurPx}px)`,
              WebkitBackdropFilter: `blur(${appearance.blurPx}px)`,
              backgroundColor: `rgba(9, 9, 11, ${appearance.dimPct / 100})`,
            }}
          />
        </div>
      )}

      <TitleBar onRefresh={onRefresh} refreshing={refreshing} />

      <div className="relative flex min-h-0 flex-1 overflow-hidden">
        {loadingOverlay}
        <Sidebar
          page={page}
          onSelect={onSelectPage}
          snapshotCount={snapshotCount}
        />
        <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
          {!isElevated && (
            <div
              role="alert"
              className="flex items-center gap-2.5 border-b border-[var(--expert-border)] bg-[var(--expert-bg)] px-6 py-2.5 text-xs text-[var(--expert-text)]"
            >
              <ShieldAlert className="h-4 w-4 shrink-0 text-[var(--expert)]" />
              <span>{t("common.adminWarning")}</span>
            </div>
          )}
          <main className="flex-1 overflow-y-auto px-6 py-6 sm:px-8">
            <div className="mx-auto max-w-5xl">{children}</div>
          </main>
        </div>
      </div>
    </div>
  );
}
