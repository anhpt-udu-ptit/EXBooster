import { ReactNode } from "react";
import { ShieldAlert } from "lucide-react";
import { useTranslation } from "react-i18next";
import Sidebar from "./Sidebar";
import { PageId } from "../types";

interface LayoutProps {
  page: PageId;
  onSelectPage: (p: PageId) => void;
  snapshotCount: number;
  isElevated: boolean;
  children: ReactNode;
}

export default function Layout({
  page,
  onSelectPage,
  snapshotCount,
  isElevated,
  children,
}: LayoutProps) {
  const { t } = useTranslation();

  return (
    <div className="flex min-h-screen bg-slate-950 text-slate-100">
      <Sidebar
        page={page}
        onSelect={onSelectPage}
        snapshotCount={snapshotCount}
      />
      <div className="flex flex-1 flex-col overflow-x-hidden">
        {!isElevated && (
          <div className="flex items-center gap-2 border-b border-amber-800/60 bg-amber-950/70 px-6 py-2.5 text-xs text-amber-200">
            <ShieldAlert className="h-4 w-4 shrink-0 text-amber-400" />
            <span>{t("common.adminWarning")}</span>
          </div>
        )}
        <main className="flex-1 p-6">
          <div className="mx-auto max-w-5xl">{children}</div>
        </main>
      </div>
    </div>
  );
}
