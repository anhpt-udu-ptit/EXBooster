import { useCallback, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import {
  AlertTriangle,
  CheckCircle2,
  Cpu,
  RefreshCw,
  RotateCcw,
  ShieldAlert,
  ShieldCheck,
  WifiOff,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import { TweakView } from "../types";
import SafetyBadge from "./SafetyBadge";

interface TweakHoverCardProps {
  tweak: TweakView;
  anchorEl: HTMLElement | null;
  open: boolean;
  onPointerEnterPopup: () => void;
  onPointerLeavePopup: () => void;
  onClose: () => void;
}

interface PopoverCoords {
  top: number;
  left: number;
  maxHeight: number;
  width: number;
  placement: "bottom" | "top";
}

const VIEWPORT_MARGIN = 12;
const GAP = 8;

export default function TweakHoverCard({
  tweak,
  anchorEl,
  open,
  onPointerEnterPopup,
  onPointerLeavePopup,
  onClose,
}: TweakHoverCardProps) {
  const { t } = useTranslation();
  const popupRef = useRef<HTMLDivElement | null>(null);
  const [coords, setCoords] = useState<PopoverCoords | null>(null);

  const computePosition = useCallback(() => {
    if (!anchorEl) return;
    const rect = anchorEl.getBoundingClientRect();
    const vw = window.innerWidth;
    const vh = window.innerHeight;

    const width = Math.min(548, vw - VIEWPORT_MARGIN * 2);
    const spaceBelow = vh - rect.bottom - VIEWPORT_MARGIN - GAP;
    const spaceAbove = rect.top - VIEWPORT_MARGIN - GAP;

    const measuredHeight = popupRef.current?.scrollHeight ?? 420;
    const maxCap = Math.min(540, vh - VIEWPORT_MARGIN * 2);
    const desiredHeight = Math.min(measuredHeight, maxCap);

    let placement: "bottom" | "top" = "bottom";
    if (spaceBelow < Math.min(desiredHeight, 300) && spaceAbove > spaceBelow) {
      placement = "top";
    }

    const availableVertical = Math.max(
      200,
      Math.min(maxCap, placement === "bottom" ? spaceBelow : spaceAbove)
    );
    const effectiveHeight = Math.min(measuredHeight, availableVertical);

    let top =
      placement === "bottom"
        ? rect.bottom + GAP
        : rect.top - GAP - effectiveHeight;

    top = Math.max(
      VIEWPORT_MARGIN,
      Math.min(top, vh - VIEWPORT_MARGIN - effectiveHeight)
    );

    let left = rect.left;
    if (left + width > vw - VIEWPORT_MARGIN) {
      left = vw - VIEWPORT_MARGIN - width;
    }
    left = Math.max(VIEWPORT_MARGIN, left);

    setCoords({
      top,
      left,
      maxHeight: availableVertical,
      width,
      placement,
    });
  }, [anchorEl]);

  useLayoutEffect(() => {
    if (!open || !anchorEl) {
      setCoords(null);
      return;
    }
    computePosition();
    const raf = window.requestAnimationFrame(computePosition);
    const onResizeOrScroll = () => computePosition();
    window.addEventListener("resize", onResizeOrScroll);
    window.addEventListener("scroll", onResizeOrScroll, true);
    return () => {
      window.cancelAnimationFrame(raf);
      window.removeEventListener("resize", onResizeOrScroll);
      window.removeEventListener("scroll", onResizeOrScroll, true);
    };
  }, [open, anchorEl, computePosition]);

  useEffect(() => {
    if (!open) return;
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.stopPropagation();
        onClose();
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [open, onClose]);

  if (!open || !anchorEl) return null;

  const prosRaw = t(`tweak.${tweak.id}.pros`, { returnObjects: true });
  const consRaw = t(`tweak.${tweak.id}.cons`, { returnObjects: true });
  const pros = Array.isArray(prosRaw) ? (prosRaw as string[]) : [];
  const cons = Array.isArray(consRaw) ? (consRaw as string[]) : [];

  const content = (
    <div
      ref={popupRef}
      id={`tweak-popover-${tweak.id}`}
      role="tooltip"
      onMouseEnter={onPointerEnterPopup}
      onMouseLeave={onPointerLeavePopup}
      style={{
        position: "fixed",
        top: coords ? `${coords.top}px` : "12px",
        left: coords ? `${coords.left}px` : "12px",
        width: coords ? `${coords.width}px` : "540px",
        maxHeight: coords ? `${coords.maxHeight}px` : "520px",
        zIndex: 80,
      }}
      className="fluent-popover overflow-y-auto rounded-xl p-3.5 text-left shadow-2xl"
    >
      <div className="space-y-2.5">
        <div className="flex flex-wrap items-start justify-between gap-2 border-b border-[var(--border-subtle)] pb-2.5">
          <div className="min-w-0 space-y-1">
            <div className="flex flex-wrap items-center gap-2">
              <h5 className="text-[13.5px] font-semibold text-[#fafafa]">
                {t(`tweak.${tweak.id}.name`)}
              </h5>
              <SafetyBadge tier={tweak.tier} />
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {tweak.antiCheatSafe && (
                <span className="inline-flex items-center gap-1 rounded-md border border-[var(--safe-border)] bg-[var(--safe-bg)] px-2 py-0.5 text-[11px] font-medium text-[#86efac]">
                  <ShieldCheck className="h-3 w-3 shrink-0" />
                  <span>{t("hover.antiCheatSafe")}</span>
                </span>
              )}
              {tweak.requiresReboot && (
                <span className="inline-flex items-center gap-1 rounded-md border border-[var(--border-default)] bg-white/[0.06] px-2 py-0.5 text-[11px] font-medium text-[#e4e4e7]">
                  <RefreshCw className="h-3 w-3 shrink-0" />
                  <span>{t("common.rebootRequired")}</span>
                </span>
              )}
              {tweak.briefNetworkDrop && (
                <span className="inline-flex items-center gap-1 rounded-md border border-[var(--expert-border)] bg-[var(--expert-bg)] px-2 py-0.5 text-[11px] font-medium text-[#fcd34d]">
                  <WifiOff className="h-3 w-3 shrink-0" />
                  <span>{t("hover.briefNetworkDrop")}</span>
                </span>
              )}
            </div>
          </div>
          <span className="rounded bg-white/[0.08] px-1.5 py-0.5 font-mono text-[10.5px] text-[#d4d4dc]">
            {tweak.id}
          </span>
        </div>

        <section className="space-y-1.5">
          <div className="flex items-center gap-1.5 text-[11.5px] font-semibold uppercase tracking-wide text-[#fafafa]">
            <Cpu className="h-3.5 w-3.5 text-[#d4d4dc]" />
            <span>{t("hover.mechanism")}</span>
          </div>
          <p className="text-[12.5px] leading-relaxed text-[#d4d4dc]">
            {t(`tweak.${tweak.id}.mechanism`)}
          </p>
          {tweak.targets.length > 0 && (
            <div className="flex flex-col gap-1 pt-0.5">
              {tweak.targets.map((target) => (
                <code
                  key={target}
                  className="block break-all rounded-md border border-[var(--border-subtle)] bg-black/50 px-2 py-1 font-mono text-[11px] text-[#e4e4e7]"
                >
                  {target}
                </code>
              ))}
            </div>
          )}
        </section>

        <div className="grid gap-3 sm:grid-cols-2">
          <section className="space-y-1.5 rounded-lg border border-[var(--safe-border)] bg-[rgba(74,222,128,0.07)] p-2.5">
            <div className="flex items-center gap-1.5 text-[11.5px] font-semibold uppercase tracking-wide text-[#86efac]">
              <CheckCircle2 className="h-3.5 w-3.5 shrink-0" />
              <span>{t("hover.pros")}</span>
            </div>
            <ul className="space-y-1 text-[12px] leading-snug text-[#e4e4e7]">
              {pros.map((item) => (
                <li key={item} className="flex items-start gap-1.5">
                  <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-[#86efac]" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
          </section>

          <section className="space-y-1.5 rounded-lg border border-[var(--expert-border)] bg-[rgba(245,158,11,0.07)] p-2.5">
            <div className="flex items-center gap-1.5 text-[11.5px] font-semibold uppercase tracking-wide text-[#fcd34d]">
              <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
              <span>{t("hover.cons")}</span>
            </div>
            <ul className="space-y-1 text-[12px] leading-snug text-[#e4e4e7]">
              {cons.map((item) => (
                <li key={item} className="flex items-start gap-1.5">
                  <span className="mt-1.5 h-1 w-1 shrink-0 rounded-full bg-[#fcd34d]" />
                  <span>{item}</span>
                </li>
              ))}
            </ul>
          </section>
        </div>

        <section className="space-y-1 rounded-lg border border-[var(--border-subtle)] bg-white/[0.04] p-2.5">
          <div className="flex items-center gap-1.5 text-[11.5px] font-semibold uppercase tracking-wide text-[#fafafa]">
            <ShieldAlert className="h-3.5 w-3.5 shrink-0 text-[#fcd34d]" />
            <span>{t("hover.impact")}</span>
          </div>
          <p className="text-[12px] leading-relaxed text-[#d4d4dc]">
            {t(`tweak.${tweak.id}.impact`)}
          </p>
        </section>

        <section className="flex items-start gap-2 border-t border-[var(--border-subtle)] pt-2.5">
          <RotateCcw className="mt-0.5 h-3.5 w-3.5 shrink-0 text-[#86efac]" />
          <div className="min-w-0 space-y-0.5">
            <div className="flex flex-wrap items-center gap-2">
              <span className="text-[11.5px] font-semibold uppercase tracking-wide text-[#fafafa]">
                {t("hover.rollback")}
              </span>
              <span className="rounded border border-[var(--border-subtle)] bg-white/[0.06] px-1.5 py-0.5 font-mono text-[10.5px] text-[#d4d4dc]">
                {t(`rollbackKind.${tweak.rollbackKind}`)}
              </span>
            </div>
            <p className="text-[12px] leading-snug text-[#d4d4dc]">
              {t(`tweak.${tweak.id}.rollback`)}
            </p>
          </div>
        </section>
      </div>
    </div>
  );

  return createPortal(content, document.body);
}
