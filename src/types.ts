export type FormFactor = "Laptop" | "Desktop";
export type CpuVendor = "Intel" | "Amd" | "Other";
export type GpuVendor = "Nvidia" | "Amd" | "Intel" | "Other";
export type DiskKind = "Nvme" | "Ssd" | "Hdd" | "Unknown";

export interface CpuInfo {
  vendor: CpuVendor;
  model: string;
  cores: number;
  threads: number;
  intelHybrid: boolean;
  amdX3d: boolean;
  amdMultiCcd: boolean;
}

export interface GpuInfo {
  vendor: GpuVendor;
  name: string;
}

export interface DiskInfo {
  name: string;
  kind: DiskKind;
  sizeBytes: number;
}

export interface HardwareProfile {
  formFactor: FormFactor;
  cpu: CpuInfo;
  gpus: GpuInfo[];
  totalMemoryBytes: number;
  disks: DiskInfo[];
}

export interface SnapshotEntry {
  tweakId: string;
  change: {
    kind: string;
    [key: string]: unknown;
  };
}

export interface Session {
  id: string;
  label: string;
  createdAtUnix: number;
  restorePointCreated: boolean;
  entries: SnapshotEntry[];
}

export interface RestoreReport {
  restored: number;
  failed: string[];
}

export type Pillar =
  | "cpuPower"
  | "ramStorage"
  | "gpuDisplay"
  | "debloat"
  | "inputLatency"
  | "network";

export type Tier = "safe" | "expert";

export interface TweakView {
  id: string;
  pillar: Pillar;
  tier: Tier;
  requiresReboot: boolean;
  smart: boolean;
  applied: boolean | null;
  unsupported: string | null;
  error: string | null;
}

export interface SmartBoostReport {
  sessionId: string;
  applied: string[];
  already: string[];
  failed: [string, string][];
  rebootRequired: boolean;
}

export type DnsProvider = "cloudflare" | "google" | "nextDns";

export interface Settings {
  expertUnlocked: boolean;
  runInBackground: boolean;
  gameModeEnabled: boolean;
  gameExes: string[];
  suspendExes: string[];
  dnsProvider: DnsProvider;
  standbyThresholdMb: number;
  timerResolution100ns: number;
}

export type Action = "trimNow" | "purgeStandby" | "amdResetShaderCache";

export interface DnsPingResult {
  provider: DnsProvider;
  ms: number | null;
}

export type StartupSource =
  | "hkcuRun"
  | "hklmRun"
  | "hklmRun32"
  | "userFolder"
  | "commonFolder";

export interface StartupEntry {
  id: string;
  name: string;
  command: string;
  source: StartupSource;
  enabled: boolean;
  protected: boolean;
}

export interface IndexDrive {
  letter: string;
  label: string;
  excluded: boolean;
}

export interface ScanEntry {
  id: string;
  bytes: number;
  files: number;
}

export interface CleanReport {
  freedBytes: number;
  deleted: number;
  skipped: number;
}

export interface GpuSample {
  name: string;
  utilPct: number;
  tempC: number | null;
  vramUsedMb: number | null;
}

export interface Sample {
  cpuPct: number;
  gpu: GpuSample[];
  ramUsedMb: number;
  ramTotalMb: number;
  pingMs: number | null;
  timerResMs: number;
}

export interface Benchmark {
  takenAt: number;
  cpuAvg: number;
  gpuAvg: number;
  ramUsedMb: number;
  processCount: number;
  pingAvg: number | null;
  pingJitter: number | null;
  pingLossPct: number;
  timerResMs: number;
}

export interface Delta {
  metric: string;
  before: number;
  after: number;
  better: boolean;
}

export interface BenchmarkReport {
  id: string;
  before: Benchmark;
  after: Benchmark;
  deltas: Delta[];
  smartBoost: SmartBoostReport;
}

export interface GameStateView {
  active: boolean;
  game: string | null;
  pid: number | null;
  suspendedCount: number;
}

export type PageId =
  | "home"
  | "tweaks"
  | "gamemode"
  | "cleaner"
  | "monitor"
  | "restore"
  | "settings";
