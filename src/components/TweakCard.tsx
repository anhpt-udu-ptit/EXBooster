import { RotateCcw, Play, Lock } from "lucide-react";
import { useTranslation } from "react-i18next";
import { TweakView } from "../types";
import SafetyBadge from "./SafetyBadge";

interface TweakCardProps {
  tweak: TweakView;
  expertUnlocked: boolean;
  busy: boolean;
  onApply: (tweak: TweakView) => void;
  onRevert: (id: string) => void;
}

export default function TweakCard({
  tweak,
  expertUnlocked,
  busy,
  onApply,
  onRevert,
}: TweakCardProps) {
  const { t } = useTranslation();
  const isExpertLocked = tweak.tier === "expert" && !expertUnlocked;
  const isUnsupported = tweak.unsupported !== null;

  return (
    <div className="flex flex-col justify-between gap-4 rounded-xl border border-slate-800 bg-slate-900/70 p-4 sm:flex-row sm:items-center">
      <div className="space-y-1.5">
        <div className="flex flex-wrap items-center gap-2">
          <h4 className="font-semibold text-slate-100">
            {t(`tweak.${tweak.id}.name`)}
          </h4>
          <SafetyBadge tier={tweak.tier} />
          {tweak.smart && (
            <span className="rounded bg-cyan-950/80 px-2 py-0.5 text-xs text-cyan-300 ring-1 ring-cyan-800/60">
              {t("common.smartTag")}
            </span>
          )}
          {tweak.requiresReboot && (
            <span className="rounded bg-slate-800 px-2 py-0.5 text-xs text-slate-300">
              {t("common.rebootRequired")}
            </span>
          )}
        </div>
        <p className="text-sm text-slate-400">{t(`tweak.${tweak.id}.desc`)}</p>
        {isUnsupported && tweak.unsupported && (
          <p className="text-xs text-amber-300">
            {t("common.unsupported")}: {t(`guard.${tweak.unsupported}`)}
          </p>
        )}
        {tweak.error && (
          <p className="font-mono text-xs text-rose-400">{tweak.error}</p>
        )}
      </div>

      <div className="flex shrink-0 items-center gap-2">
        {tweak.applied === true && (
          <span className="rounded-md bg-emerald-950/70 px-2.5 py-1 text-xs font-medium text-emerald-300">
            {t("common.applied")}
          </span>
        )}
        {tweak.applied === false && !isUnsupported && (
          <span className="rounded-md bg-slate-800 px-2.5 py-1 text-xs text-slate-400">
            {t("common.notApplied")}
          </span>
        )}

        {tweak.applied ? (
          <button
            type="button"
            disabled={busy}
            onClick={() => onRevert(tweak.id)}
            className="inline-flex items-center gap-1.5 rounded-lg border border-slate-700 bg-slate-800 px-3 py-1.5 text-xs font-medium text-slate-200 hover:border-cyan-500 disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            {t("common.revert")}
          </button>
        ) : (
          <button
            type="button"
            disabled={busy || isUnsupported || isExpertLocked}
            onClick={() => onApply(tweak)}
            className="inline-flex items-center gap-1.5 rounded-lg bg-cyan-400 px-3.5 py-1.5 text-xs font-semibold text-slate-950 hover:bg-cyan-300 disabled:cursor-not-allowed disabled:bg-slate-800 disabled:text-slate-500"
          >
            {isExpertLocked ? (
              <Lock className="h-3.5 w-3.5" />
            ) : (
              <Play className="h-3.5 w-3.5" />
            )}
            {t("common.apply")}
          </button>
        )}
      </div>
    </div>
  );
}
