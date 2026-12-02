import { ChangeEvent, useRef, useState } from "react";
import {
  AlertCircle,
  AppWindow,
  Globe,
  Image as ImageIcon,
  ShieldAlert,
  SlidersHorizontal,
  Trash2,
  Upload,
} from "lucide-react";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { setLang } from "../i18n";
import {
  AppearanceSettings,
  fileToWallpaperDataUrl,
} from "../lib/appearance";
import { tauriInvoke } from "../lib/tauri";
import { Settings as SettingsType } from "../types";

interface SettingsProps {
  settings: SettingsType;
  onChanged: (s: SettingsType) => void;
  appearance: AppearanceSettings;
  onAppearanceChange: (next: AppearanceSettings) => boolean;
}

export default function Settings({
  settings,
  onChanged,
  appearance,
  onAppearanceChange,
}: SettingsProps) {
  const { t, i18n } = useTranslation();
  const [confirmExpert, setConfirmExpert] = useState(false);
  const [err, setErr] = useState<string | null>(null);
  const [wallpaperBusy, setWallpaperBusy] = useState(false);
  const fileInputRef = useRef<HTMLInputElement>(null);

  const persist = async (next: SettingsType) => {
    setErr(null);
    try {
      await tauriInvoke("save_settings", { settings: next });
      onChanged(next);
    } catch (e) {
      setErr(e instanceof Error ? e.message : String(e));
    }
  };

  const toggleExpert = () => {
    if (!settings.expertUnlocked) {
      setConfirmExpert(true);
    } else {
      void persist({ ...settings, expertUnlocked: false });
    }
  };

  const handleFileChange = async (ev: ChangeEvent<HTMLInputElement>) => {
    const file = ev.target.files?.[0];
    ev.target.value = "";
    if (!file) return;
    setErr(null);
    setWallpaperBusy(true);
    try {
      const dataUrl = await fileToWallpaperDataUrl(file);
      const saved = onAppearanceChange({
        ...appearance,
        wallpaperDataUrl: dataUrl,
        wallpaperName: file.name,
      });
      if (!saved) {
        setErr(t("settings.wallpaperError"));
      }
    } catch {
      setErr(t("settings.wallpaperError"));
    } finally {
      setWallpaperBusy(false);
    }
  };

  const handleRemoveWallpaper = () => {
    setErr(null);
    onAppearanceChange({
      ...appearance,
      wallpaperDataUrl: null,
      wallpaperName: null,
    });
  };

  const activeLang = i18n.language.startsWith("en") ? "en" : "vi";

  return (
    <div className="space-y-6">
      <h2 className="text-xl font-semibold tracking-tight text-[var(--text-primary)]">
        {t("settings.title")}
      </h2>

      {err && (
        <div className="flex items-start gap-2 rounded-lg border border-[var(--danger-border)] bg-[var(--danger-bg)] p-3 font-mono text-xs text-[var(--danger-text)]">
          <AlertCircle className="mt-0.5 h-4 w-4 shrink-0" />
          <span>{err}</span>
        </div>
      )}

      <div className="space-y-3">
        <div className="px-1 text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          {t("settings.sectionAppearance")}
        </div>
        <div className="fluent-card divide-y divide-[var(--border-subtle)] rounded-xl">
          <div className="flex flex-wrap items-center justify-between gap-4 p-4">
            <div className="flex min-w-0 items-start gap-3.5">
              <div className="flex h-11 w-16 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-[var(--border-default)] bg-white/[0.04] text-[var(--text-muted)]">
                {appearance.wallpaperDataUrl ? (
                  <img
                    src={appearance.wallpaperDataUrl}
                    alt=""
                    className="h-full w-full object-cover"
                  />
                ) : (
                  <ImageIcon className="h-5 w-5" />
                )}
              </div>
              <div className="min-w-0 space-y-0.5">
                <h3 className="text-sm font-medium text-[var(--text-primary)]">
                  {t("settings.wallpaperTitle")}
                </h3>
                <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                  {t("settings.wallpaperDesc")}
                </p>
                <p className="truncate font-mono text-[11px] text-[var(--text-muted)]">
                  {appearance.wallpaperName ?? t("settings.wallpaperEmpty")}
                </p>
              </div>
            </div>

            <div className="flex shrink-0 items-center gap-2">
              <input
                ref={fileInputRef}
                type="file"
                accept="image/png,image/jpeg,image/webp"
                onChange={(ev) => void handleFileChange(ev)}
                className="sr-only"
                aria-label={t("settings.wallpaperChoose")}
              />
              <button
                type="button"
                disabled={wallpaperBusy}
                onClick={() => fileInputRef.current?.click()}
                className="fluent-btn-secondary px-3 py-1.5 text-xs"
              >
                <Upload className="h-3.5 w-3.5" />
                <span>{t("settings.wallpaperChoose")}</span>
              </button>
              {appearance.wallpaperDataUrl && (
                <button
                  type="button"
                  disabled={wallpaperBusy}
                  onClick={handleRemoveWallpaper}
                  className="fluent-btn-secondary px-3 py-1.5 text-xs text-[var(--danger-text)]"
                >
                  <Trash2 className="h-3.5 w-3.5" />
                  <span>{t("settings.wallpaperRemove")}</span>
                </button>
              )}
            </div>
          </div>

          <div className="grid gap-4 p-4 sm:grid-cols-2">
            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <label
                  htmlFor="wallpaper-blur-range"
                  className="flex items-center gap-2 text-xs font-medium text-[var(--text-primary)]"
                >
                  <SlidersHorizontal className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                  <span>{t("settings.blurLabel")}</span>
                </label>
                <span className="tabular-nums font-mono text-xs font-semibold text-[var(--text-primary)]">
                  {appearance.blurPx} px
                </span>
              </div>
              <input
                id="wallpaper-blur-range"
                type="range"
                min={0}
                max={40}
                step={1}
                disabled={!appearance.wallpaperDataUrl}
                value={appearance.blurPx}
                onChange={(e) =>
                  onAppearanceChange({
                    ...appearance,
                    blurPx: Number(e.target.value),
                  })
                }
                className="fluent-range w-full"
              />
              <p className="text-[11px] text-[var(--text-muted)]">
                {t("settings.blurDesc")}
              </p>
            </div>

            <div className="space-y-2">
              <div className="flex items-center justify-between gap-2">
                <label
                  htmlFor="wallpaper-dim-range"
                  className="flex items-center gap-2 text-xs font-medium text-[var(--text-primary)]"
                >
                  <SlidersHorizontal className="h-3.5 w-3.5 text-[var(--text-secondary)]" />
                  <span>{t("settings.dimLabel")}</span>
                </label>
                <span className="tabular-nums font-mono text-xs font-semibold text-[var(--text-primary)]">
                  {appearance.dimPct}%
                </span>
              </div>
              <input
                id="wallpaper-dim-range"
                type="range"
                min={20}
                max={85}
                step={1}
                disabled={!appearance.wallpaperDataUrl}
                value={appearance.dimPct}
                onChange={(e) =>
                  onAppearanceChange({
                    ...appearance,
                    dimPct: Number(e.target.value),
                  })
                }
                className="fluent-range w-full"
              />
              <p className="text-[11px] text-[var(--text-muted)]">
                {t("settings.dimDesc")}
              </p>
            </div>
          </div>
        </div>
      </div>

      <div className="space-y-3">
        <div className="px-1 text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          {t("settings.sectionSafety")}
        </div>
        <div className="fluent-card rounded-xl p-4">
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-start gap-3.5">
              <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-[var(--expert-border)] bg-[var(--expert-bg)] text-[var(--expert)]">
                <ShieldAlert className="h-5 w-5" />
              </div>
              <div className="space-y-0.5">
                <h3 className="text-sm font-medium text-[var(--text-primary)]">
                  {t("settings.expertMode")}
                </h3>
                <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                  {t("settings.expertDesc")}
                </p>
              </div>
            </div>

            <div className="flex shrink-0 items-center gap-3">
              <span
                className={`text-xs font-medium ${
                  settings.expertUnlocked
                    ? "text-[var(--expert-text)]"
                    : "text-[var(--text-muted)]"
                }`}
              >
                {settings.expertUnlocked
                  ? t("common.enabled")
                  : t("common.disabled")}
              </span>
              <button
                type="button"
                role="switch"
                aria-checked={settings.expertUnlocked}
                aria-label={t("settings.expertMode")}
                data-checked={settings.expertUnlocked ? "true" : "false"}
                data-tone="expert"
                onClick={toggleExpert}
                className="fluent-switch"
              >
                <span className="fluent-switch-thumb" />
              </button>
            </div>
          </div>
        </div>
      </div>

      <div className="space-y-3">
        <div className="px-1 text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          {t("settings.sectionSystem")}
        </div>
        <div className="fluent-card rounded-xl p-4">
          <div className="flex items-center justify-between gap-4">
            <div className="flex items-start gap-3.5">
              <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-[var(--border-default)] bg-white/[0.04] text-[var(--accent)]">
                <AppWindow className="h-5 w-5" />
              </div>
              <div className="space-y-0.5">
                <h3 className="text-sm font-medium text-[var(--text-primary)]">
                  {t("settings.runInBackground")}
                </h3>
                <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
                  {t("settings.runInBackgroundDesc")}
                </p>
              </div>
            </div>

            <div className="flex shrink-0 items-center gap-3">
              <span className="text-xs font-medium text-[var(--text-secondary)]">
                {settings.runInBackground
                  ? t("common.enabled")
                  : t("common.disabled")}
              </span>
              <button
                type="button"
                role="switch"
                aria-checked={settings.runInBackground}
                aria-label={t("settings.runInBackground")}
                data-checked={settings.runInBackground ? "true" : "false"}
                onClick={() =>
                  void persist({
                    ...settings,
                    runInBackground: !settings.runInBackground,
                  })
                }
                className="fluent-switch"
              >
                <span className="fluent-switch-thumb" />
              </button>
            </div>
          </div>
        </div>
      </div>

      <div className="space-y-3">
        <div className="px-1 text-xs font-semibold uppercase tracking-wider text-[var(--text-muted)]">
          {t("settings.sectionLanguage")}
        </div>
        <div className="fluent-card rounded-xl p-4">
          <div className="flex flex-wrap items-center justify-between gap-4">
            <div className="flex items-start gap-3.5">
              <div className="mt-0.5 flex h-9 w-9 shrink-0 items-center justify-center rounded-lg border border-[var(--border-default)] bg-white/[0.04] text-[var(--accent)]">
                <Globe className="h-5 w-5" />
              </div>
              <div className="space-y-0.5">
                <h3 className="text-sm font-medium text-[var(--text-primary)]">
                  {t("lang.label")}
                </h3>
                <p className="text-xs text-[var(--text-secondary)]">
                  {t("settings.langDesc")}
                </p>
              </div>
            </div>

            <div className="fluent-inset inline-flex rounded-lg p-1 text-xs">
              <button
                type="button"
                onClick={() => void setLang("vi")}
                className={`rounded-md px-3 py-1.5 font-medium transition-colors ${
                  activeLang === "vi"
                    ? "bg-[var(--accent)] font-semibold text-[var(--accent-on)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                Tiếng Việt
              </button>
              <button
                type="button"
                onClick={() => void setLang("en")}
                className={`rounded-md px-3 py-1.5 font-medium transition-colors ${
                  activeLang === "en"
                    ? "bg-[var(--accent)] font-semibold text-[var(--accent-on)]"
                    : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                }`}
              >
                English
              </button>
            </div>
          </div>
        </div>
      </div>

      <ConfirmModal
        open={confirmExpert}
        danger
        title={t("settings.expertUnlockTitle")}
        body={t("settings.expertUnlockBody")}
        onConfirm={() => {
          setConfirmExpert(false);
          void persist({ ...settings, expertUnlocked: true });
        }}
        onCancel={() => setConfirmExpert(false)}
      />
    </div>
  );
}
