import { useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import ConfirmModal from "../components/ConfirmModal";
import { setLang } from "../i18n";
import { Settings as SettingsType } from "../types";

interface SettingsProps {
  settings: SettingsType;
  onChanged: (s: SettingsType) => void;
}

export default function Settings({ settings, onChanged }: SettingsProps) {
  const { t, i18n } = useTranslation();
  const [confirmExpert, setConfirmExpert] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const persist = async (next: SettingsType) => {
    setErr(null);
    try {
      await invoke("save_settings", { settings: next });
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

  return (
    <div className="space-y-5">
      <h2 className="text-xl font-bold text-slate-100">
        {t("settings.title")}
      </h2>

      {err && (
        <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-3 font-mono text-xs text-rose-200">
          {err}
        </div>
      )}

      <div className="space-y-4 rounded-xl border border-slate-800 bg-slate-900/70 p-5">
        <div className="flex items-center justify-between gap-4">
          <div>
            <h3 className="font-medium text-slate-100">
              {t("settings.expertMode")}
            </h3>
            <p className="text-xs text-slate-400">{t("settings.expertDesc")}</p>
          </div>
          <button
            type="button"
            onClick={toggleExpert}
            className={`rounded-lg px-4 py-1.5 text-xs font-semibold ${
              settings.expertUnlocked
                ? "bg-amber-400 text-slate-950"
                : "bg-slate-800 text-slate-300"
            }`}
          >
            {settings.expertUnlocked
              ? t("common.enabled")
              : t("common.disabled")}
          </button>
        </div>

        <div className="flex items-center justify-between gap-4 border-t border-slate-800 pt-4">
          <div>
            <h3 className="font-medium text-slate-100">
              {t("settings.runInBackground")}
            </h3>
            <p className="text-xs text-slate-400">
              {t("settings.runInBackgroundDesc")}
            </p>
          </div>
          <button
            type="button"
            onClick={() =>
              void persist({
                ...settings,
                runInBackground: !settings.runInBackground,
              })
            }
            className={`rounded-lg px-4 py-1.5 text-xs font-semibold ${
              settings.runInBackground
                ? "bg-cyan-400 text-slate-950"
                : "bg-slate-800 text-slate-300"
            }`}
          >
            {settings.runInBackground
              ? t("common.enabled")
              : t("common.disabled")}
          </button>
        </div>

        <div className="flex items-center justify-between gap-4 border-t border-slate-800 pt-4">
          <h3 className="font-medium text-slate-100">{t("lang.label")}</h3>
          <button
            type="button"
            onClick={() => void setLang(i18n.language === "vi" ? "en" : "vi")}
            className="rounded-lg border border-slate-700 bg-slate-800 px-4 py-1.5 text-xs font-medium text-slate-200 hover:border-cyan-500"
          >
            {t("lang.switch")}
          </button>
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
