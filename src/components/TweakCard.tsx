import { useCallback, useEffect, useRef, useState } from "react";
import {
  AlertCircle,
  BookOpen,
  Info,
  Lock,
  RefreshCw,
  Sparkles,
  WifiOff,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { TweakView } from "../types";
import SafetyBadge from "./SafetyBadge";
import TweakHoverCard from "./TweakHoverCard";

interface TweakCardProps {
  tweak: TweakView;
  expertUnlocked: boolean;
  busy: boolean;
  selectable?: boolean;
  selected?: boolean;
  onToggleSelect?: () => void;
  onApply: (tweak: TweakView) => void;
  onRevert: (id: string) => void;
}

const HOVER_OPEN_DELAY_MS = 190;
const HOVER_CLOSE_DELAY_MS = 160;

export default function TweakCard({
  tweak,
  expertUnlocked,
  busy,
  selectable = false,
  selected = false,
  onToggleSelect,
  onApply,
  onRevert,
}: TweakCardProps) {
  const { t } = useTranslation();
  const cardRef = useRef<HTMLElement | null>(null);
  const openTimerRef = useRef<number | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const [popoverOpen, setPopoverOpen] = useState(false);

  const isExpertLocked = tweak.tier === "expert" && !expertUnlocked;
  const isUnsupported = tweak.unsupported !== null;
  const isApplied = tweak.applied === true;
  const switchDisabled = busy || isUnsupported || (!isApplied && isExpertLocked);

  const clearTimers = useCallback(() => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  }, []);

  useEffect(() => clearTimers, [clearTimers]);

  const scheduleOpen = useCallback(() => {
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
    if (popoverOpen) return;
    if (openTimerRef.current !== null) return;
    openTimerRef.current = window.setTimeout(() => {
      openTimerRef.current = null;
      setPopoverOpen(true);
    }, HOVER_OPEN_DELAY_MS);
  }, [popoverOpen]);

  const scheduleClose = useCallback(() => {
    if (openTimerRef.current !== null) {
      window.clearTimeout(openTimerRef.current);
      openTimerRef.current = null;
    }
    if (closeTimerRef.current !== null) {
      window.clearTimeout(closeTimerRef.current);
    }
    closeTimerRef.current = window.setTimeout(() => {
      closeTimerRef.current = null;
      setPopoverOpen(false);
    }, HOVER_CLOSE_DELAY_MS);
  }, []);

  const handleCloseImmediate = useCallback(() => {
    clearTimers();
    setPopoverOpen(false);
  }, [clearTimers]);

  const handleToggle = () => {
    if (switchDisabled) return;
    if (isApplied) {
      onRevert(tweak.id);
    } else {
      onApply(tweak);
    }
  };

  return (
    <article
      ref={cardRef}
      onMouseEnter={scheduleOpen}
      onMouseLeave={scheduleClose}
      aria-describedby={popoverOpen ? `tweak-popover-${tweak.id}` : undefined}
      className={`fluent-card-interactive rounded-xl p-4 ${
        isApplied
          ? "border-[var(--accent-border)] bg-white/[0.045]"
          : ""
      }`}
    >
      <div className="flex flex-col justify-between gap-4 sm:flex-row sm:items-center">
        <div className="min-w-0 space-y-1.5">
          <div className="flex flex-wrap items-center gap-2">
            {selectable && (
              <input
                type="checkbox"
                checked={selected}
                disabled={switchDisabled}
                aria-label={t(`tweak.${tweak.id}.name`)}
                onClick={(e) => e.stopPropagation()}
                onChange={() => onToggleSelect?.()}
                className="h-4 w-4 shrink-0 rounded border-white/30 bg-black accent-white disabled:cursor-not-allowed disabled:opacity-40"
              />
            )}
            <h4 className="text-[14px] font-semibold text-[var(--text-primary)]">
              {t(`tweak.${tweak.id}.name`)}
            </h4>
            <SafetyBadge tier={tweak.tier} />
            {tweak.smart && (
              <span className="inline-flex items-center gap-1 rounded-md border border-[var(--accent-border)] bg-[var(--accent-subtle)] px-2 py-0.5 text-[11px] font-medium text-[var(--accent)]">
                <Sparkles className="h-3 w-3" />
                {t("common.smartTag")}
              </span>
            )}
            {tweak.requiresReboot && (
              <span className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-white/[0.04] px-2 py-0.5 text-[11px] text-[var(--text-secondary)]">
                <RefreshCw className="h-3 w-3" />
                {t("common.rebootRequired")}
              </span>
            )}
            {tweak.briefNetworkDrop && (
              <span className="inline-flex items-center gap-1 rounded-md border border-[var(--expert-border)] bg-[var(--expert-bg)] px-2 py-0.5 text-[11px] text-[var(--expert-text)]">
                <WifiOff className="h-3 w-3" />
                {t("hover.briefNetworkDrop")}
              </span>
            )}
            <button
              type="button"
              onFocus={() => {
                clearTimers();
                setPopoverOpen(true);
              }}
              onBlur={scheduleClose}
              onClick={(e) => {
                e.stopPropagation();
                clearTimers();
                setPopoverOpen((prev) => !prev);
              }}
              aria-expanded={popoverOpen}
              aria-label={t("hover.inspectDetails", {
                name: t(`tweak.${tweak.id}.name`),
              })}
              className="inline-flex items-center gap-1 rounded-md border border-[var(--border-subtle)] bg-white/[0.04] px-1.5 py-0.5 text-[11px] text-[var(--text-secondary)] transition-colors hover:border-[var(--border-default)] hover:text-[var(--text-primary)]"
            >
              <BookOpen className="h-3 w-3" />
              <span>{t("hover.detailsBadge")}</span>
            </button>
          </div>

          <p className="text-[13px] leading-relaxed text-[var(--text-secondary)]">
            {t(`tweak.${tweak.id}.desc`)}
          </p>

          {isUnsupported && tweak.unsupported && (
            <div className="flex items-start gap-1.5 rounded-lg border border-[var(--expert-border)] bg-[var(--expert-bg)] px-2.5 py-1.5 text-xs text-[var(--expert-text)]">
              <Info className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>
                {t("common.unsupported")}: {t(`guard.${tweak.unsupported}`)}
              </span>
            </div>
          )}

          {tweak.error && (
            <div className="flex items-start gap-1.5 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] px-2.5 py-1.5 font-mono text-xs text-[var(--danger-text)]">
              <AlertCircle className="mt-0.5 h-3.5 w-3.5 shrink-0" />
              <span>{tweak.error}</span>
            </div>
          )}
        </div>

        <div className="flex shrink-0 items-center justify-end gap-3">
          {isExpertLocked && !isApplied ? (
            <span className="inline-flex items-center gap-1 text-xs font-medium text-[var(--expert-text)]">
              <Lock className="h-3.5 w-3.5" />
              {t("badge.expert")}
            </span>
          ) : (
            <span
              className={`text-xs font-medium ${
                isApplied
                  ? "text-[var(--safe-text)]"
                  : "text-[var(--text-muted)]"
              }`}
            >
              {isApplied
                ? t("common.applied")
                : !isUnsupported
                  ? t("common.notApplied")
                  : t("common.unsupported")}
            </span>
          )}

          <button
            type="button"
            role="switch"
            aria-checked={isApplied}
            aria-label={t(`tweak.${tweak.id}.name`)}
            data-checked={isApplied ? "true" : "false"}
            data-tone={tweak.tier === "expert" ? "expert" : "accent"}
            disabled={switchDisabled}
            onClick={handleToggle}
            className="fluent-switch"
          >
            <span className="fluent-switch-thumb" />
          </button>
        </div>
      </div>

      <TweakHoverCard
        tweak={tweak}
        anchorEl={cardRef.current}
        open={popoverOpen}
        onPointerEnterPopup={() => {
          if (closeTimerRef.current !== null) {
            window.clearTimeout(closeTimerRef.current);
            closeTimerRef.current = null;
          }
        }}
        onPointerLeavePopup={scheduleClose}
        onClose={handleCloseImmediate}
      />
    </article>
  );
}
