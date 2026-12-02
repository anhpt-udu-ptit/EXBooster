import { motion } from "motion/react";
import { useTranslation } from "react-i18next";

interface SplashLoaderProps {
  mode: "boot" | "refresh";
  progress: number;
  stepKey: string;
}

export default function SplashLoader({
  mode,
  progress,
  stepKey,
}: SplashLoaderProps) {
  const { t } = useTranslation();
  const pct = Math.max(0, Math.min(100, Math.round(progress)));

  return (
    <motion.div
      role="status"
      aria-live="polite"
      aria-busy="true"
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.22, ease: [0.16, 1, 0.3, 1] }}
      className="absolute inset-0 z-50 flex flex-col items-center justify-center bg-[#09090b]/95 px-6 backdrop-blur-2xl"
      style={{
        backgroundImage:
          "radial-gradient(640px 420px at 50% 44%, rgba(255, 255, 255, 0.06), transparent 65%)",
      }}
    >
      <div className="flex w-full max-w-sm flex-col items-center text-center">
        <div className="relative mb-6 flex h-24 w-24 items-center justify-center">
          <span
            aria-hidden="true"
            className="exb-loader-ring pointer-events-none absolute inset-0 rounded-full"
          />
          <span
            aria-hidden="true"
            className="pointer-events-none absolute inset-[3px] rounded-full bg-[#09090b]"
          />
          <div className="relative flex h-[68px] w-[68px] items-center justify-center rounded-2xl border border-[var(--border-default)] bg-[#141417] shadow-[inset_0_1px_0_rgba(255,255,255,0.14),0_12px_32px_rgba(0,0,0,0.65)]">
            <svg
              width="36"
              height="36"
              viewBox="0 0 24 24"
              fill="none"
              aria-hidden="true"
            >
              <path
                d="M3.5 5 H19.5 L17.5 8.5 H3.5 Z"
                fill="#FAFAFA"
                className="exb-bar-1"
              />
              <path
                d="M3.5 10.25 H15.5 L13.5 13.75 H3.5 Z"
                fill="#A1A1AA"
                className="exb-bar-2"
              />
              <path
                d="M17.5 10.25 H20.8 L18.3 13.75 H15 Z"
                fill="#A1A1AA"
                className="exb-bar-2"
              />
              <path
                d="M3.5 15.5 H19.5 L17.5 19 H3.5 Z"
                fill="#FAFAFA"
                className="exb-bar-3"
              />
            </svg>
          </div>
        </div>

        <h2 className="text-lg tracking-[-0.025em] text-[var(--text-primary)]">
          <span className="font-bold">EX</span>
          <span className="font-medium text-[#A1A1AA]">Booster</span>
        </h2>

        <p className="mt-1.5 text-xs font-medium text-[var(--text-secondary)]">
          {mode === "refresh" ? t("loader.refreshTitle") : t("loader.bootTitle")}
        </p>

        <div className="mt-5 w-full space-y-2">
          <div className="h-1.5 w-full overflow-hidden rounded-full border border-[var(--border-subtle)] bg-white/[0.06]">
            <div
              className="h-full rounded-full bg-[#e4e4e7] transition-[width] duration-200 ease-[var(--ease-fluent)]"
              style={{ width: `${pct}%` }}
            />
          </div>
          <div className="flex items-center justify-between text-[11.5px] text-[var(--text-muted)]">
            <span className="truncate">{t(stepKey)}</span>
            <span className="tabular-nums font-mono text-[var(--text-secondary)]">
              {pct}%
            </span>
          </div>
        </div>
      </div>
    </motion.div>
  );
}
