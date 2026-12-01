import { ShieldCheck, AlertTriangle } from "lucide-react";
import { useTranslation } from "react-i18next";
import { Tier } from "../types";

export default function SafetyBadge({ tier }: { tier: Tier }) {
  const { t } = useTranslation();
  if (tier === "safe") {
    return (
      <span className="inline-flex items-center gap-1 rounded-full bg-emerald-950/80 px-2.5 py-0.5 text-xs font-medium text-emerald-300 ring-1 ring-emerald-700/60">
        <ShieldCheck className="h-3.5 w-3.5" />
        {t("badge.safe")}
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 rounded-full bg-amber-950/80 px-2.5 py-0.5 text-xs font-medium text-amber-300 ring-1 ring-amber-700/60">
      <AlertTriangle className="h-3.5 w-3.5" />
      {t("badge.expert")}
    </span>
  );
}
