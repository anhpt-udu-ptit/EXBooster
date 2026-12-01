import { useEffect, useState } from "react";
import { invoke } from "@tauri-apps/api/core";
import { useTranslation } from "react-i18next";
import { setLang } from "./i18n";

type FormFactor = "Laptop" | "Desktop";
type CpuVendor = "Intel" | "Amd" | "Other";
type GpuVendor = "Nvidia" | "Amd" | "Intel" | "Other";
type DiskKind = "Nvme" | "Ssd" | "Hdd" | "Unknown";

interface CpuInfo {
  vendor: CpuVendor;
  model: string;
  cores: number;
  threads: number;
  intelHybrid: boolean;
  amdX3d: boolean;
  amdMultiCcd: boolean;
}

interface GpuInfo {
  vendor: GpuVendor;
  name: string;
}

interface DiskInfo {
  name: string;
  kind: DiskKind;
  sizeBytes: number;
}

interface HardwareProfile {
  formFactor: FormFactor;
  cpu: CpuInfo;
  gpus: GpuInfo[];
  totalMemoryBytes: number;
  disks: DiskInfo[];
}

interface Session {
  id: string;
  label: string;
  createdAtUnix: number;
  restorePointCreated: boolean;
}

function formatGb(bytes: number): string {
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(1)} GB`;
}

export default function App() {
  const { t, i18n } = useTranslation();
  const [profile, setProfile] = useState<HardwareProfile | null>(null);
  const [snapshotCount, setSnapshotCount] = useState<number>(0);
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let active = true;
    Promise.all([
      invoke<HardwareProfile>("get_hardware_profile"),
      invoke<Session[]>("list_snapshots"),
    ])
      .then(([hw, snaps]) => {
        if (!active) return;
        setProfile(hw);
        setSnapshotCount(snaps.length);
        setError(null);
      })
      .catch((err) => {
        if (!active) return;
        setError(err instanceof Error ? err.message : String(err));
      })
      .finally(() => {
        if (active) setLoading(false);
      });

    return () => {
      active = false;
    };
  }, []);

  const toggleLang = () => {
    const next = i18n.language === "vi" ? "en" : "vi";
    void setLang(next);
  };

  return (
    <div className="min-h-screen bg-slate-950 text-slate-100 p-8">
      <div className="mx-auto max-w-4xl space-y-6">
        <header className="flex items-center justify-between border-b border-slate-800 pb-5">
          <div>
            <h1 className="text-2xl font-bold tracking-tight text-cyan-400">
              {t("app.title")}
            </h1>
            <p className="text-sm text-slate-400">{t("app.subtitle")}</p>
          </div>
          <div className="flex items-center gap-3">
            <div className="rounded-lg border border-slate-800 bg-slate-900 px-3 py-1.5 text-sm">
              <span className="text-slate-400">{t("snap.count")}: </span>
              <span className="font-semibold text-cyan-300">{snapshotCount}</span>
            </div>
            <button
              type="button"
              onClick={toggleLang}
              className="rounded-lg border border-slate-700 bg-slate-900 px-3.5 py-1.5 text-sm font-medium text-slate-200 transition hover:border-cyan-500 hover:text-cyan-300"
            >
              {t("lang.switch")}
            </button>
          </div>
        </header>

        <main className="rounded-xl border border-slate-800 bg-slate-900/70 p-6">
          <h2 className="mb-4 text-lg font-semibold text-slate-100">
            {t("hw.title")}
          </h2>

          {loading && (
            <p className="text-sm text-slate-400">{t("hw.loading")}</p>
          )}

          {!loading && error && (
            <div className="rounded-lg border border-rose-800 bg-rose-950/60 p-4 text-sm text-rose-200">
              <p className="font-semibold">{t("hw.error")}</p>
              <p className="mt-1 font-mono text-xs text-rose-300">{error}</p>
            </div>
          )}

          {!loading && !error && profile && (
            <div className="overflow-hidden rounded-lg border border-slate-800">
              <table className="w-full text-left text-sm">
                <tbody className="divide-y divide-slate-800">
                  <tr className="bg-slate-900/50">
                    <th className="w-40 px-4 py-3 font-medium text-slate-400">
                      {t("hw.formFactor")}
                    </th>
                    <td className="px-4 py-3 text-slate-100">
                      {profile.formFactor === "Laptop"
                        ? t("hw.laptop")
                        : t("hw.desktop")}
                    </td>
                  </tr>
                  <tr>
                    <th className="px-4 py-3 font-medium text-slate-400">
                      {t("hw.cpu")}
                    </th>
                    <td className="px-4 py-3 text-slate-100">
                      <div className="font-medium">
                        {profile.cpu.model || profile.cpu.vendor} (
                        {profile.cpu.cores}C / {profile.cpu.threads}T)
                      </div>
                      <div className="mt-1.5 flex flex-wrap gap-2">
                        {profile.cpu.intelHybrid && (
                          <span className="rounded bg-cyan-950 px-2 py-0.5 text-xs text-cyan-300 ring-1 ring-cyan-800">
                            {t("hw.hybrid")}
                          </span>
                        )}
                        {profile.cpu.amdX3d && (
                          <span className="rounded bg-amber-950 px-2 py-0.5 text-xs text-amber-300 ring-1 ring-amber-800">
                            {t("hw.x3d")}
                          </span>
                        )}
                        {profile.cpu.amdMultiCcd && (
                          <span className="rounded bg-purple-950 px-2 py-0.5 text-xs text-purple-300 ring-1 ring-purple-800">
                            {t("hw.multiCcd")}
                          </span>
                        )}
                      </div>
                    </td>
                  </tr>
                  <tr className="bg-slate-900/50">
                    <th className="px-4 py-3 font-medium text-slate-400">
                      {t("hw.ram")}
                    </th>
                    <td className="px-4 py-3 text-slate-100">
                      {formatGb(profile.totalMemoryBytes)}
                    </td>
                  </tr>
                  <tr>
                    <th className="px-4 py-3 font-medium text-slate-400">
                      {t("hw.gpu")}
                    </th>
                    <td className="px-4 py-3 text-slate-100">
                      <ul className="space-y-1">
                        {profile.gpus.map((gpu, idx) => (
                          <li key={idx}>
                            <span className="mr-2 rounded bg-slate-800 px-1.5 py-0.5 text-xs text-slate-300">
                              {gpu.vendor}
                            </span>
                            {gpu.name}
                          </li>
                        ))}
                      </ul>
                    </td>
                  </tr>
                  <tr className="bg-slate-900/50">
                    <th className="px-4 py-3 font-medium text-slate-400">
                      {t("hw.disks")}
                    </th>
                    <td className="px-4 py-3 text-slate-100">
                      <ul className="space-y-1">
                        {profile.disks.map((disk, idx) => (
                          <li key={idx}>
                            <span className="mr-2 rounded bg-slate-800 px-1.5 py-0.5 text-xs text-cyan-300">
                              {disk.kind}
                            </span>
                            {disk.name} ({formatGb(disk.sizeBytes)})
                          </li>
                        ))}
                      </ul>
                    </td>
                  </tr>
                </tbody>
              </table>
            </div>
          )}
        </main>
      </div>
    </div>
  );
}
