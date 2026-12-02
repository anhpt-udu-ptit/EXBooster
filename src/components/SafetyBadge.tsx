import { AlertTriangle, ShieldCheck } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Tier } from "../types";

export default function SafetyBadge({ tier }: { tier: Tier }) {
  const { t } = useTranslation();

  if (tier === "safe") {
    return (
      <span className="inline-flex items-center gap-1 rounded-md border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--safe-text)]">
        <ShieldCheck className="h-3.5 w-3.5 shrink-0" />
        <span>{t("badge.safe")}</span>
      </span>
    );
  }

  return (
    <span className="inline-flex items-center gap-1 rounded-md border border-[var(--expert-border)] bg-[var(--expert-bg)] px-2 py-0.5 text-[11px] font-medium text-[var(--expert-text)]">
      <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
      <span>{t("badge.expert")}</span>
    </span>
  );
}
