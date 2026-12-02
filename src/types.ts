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

export type RollbackKind =
  | "registry"
  | "powerPlan"
  | "powerValue"
  | "bcd"
  | "nicProperty"
  | "dns"
  | "memoryCompression"
  | "nvDrs"
  | "amdAdlx"
  | "scheduledTask"
  | "mixed";

export interface TweakView {
  id: string;
  pillar: Pillar;
  tier: Tier;
  requiresReboot: boolean;
  antiCheatSafe: boolean;
  briefNetworkDrop: boolean;
  rollbackKind: RollbackKind;
  targets: string[];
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

export type DnsProvider = "cloudflare" | "google" | "quad9" | "nextDns";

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

export interface ProbeStats {
  avgMs: number | null;
  jitterMs: number | null;
  lossPct: number;
}

export interface DnsDetailedResult {
  provider: DnsProvider;
  primaryIp: string;
  avgMs: number | null;
  jitterMs: number | null;
  lossPct: number;
}

export interface AutoDnsReport {
  chosen: DnsProvider;
  results: DnsDetailedResult[];
  applied: boolean;
  snapshotId: string | null;
}

export type NetworkVerdict =
  | "healthy"
  | "localPc"
  | "localWifiOrRouter"
  | "ispOrGameServer";

export interface BandwidthHog {
  pid: number;
  name: string;
  exePath: string | null;
  memoryMb: number;
  category: string;
}

export interface NetworkDiagnosticReport {
  gatewayIp: string | null;
  isWifi: boolean;
  wifiSignalPct: number | null;
  interfaceAlias: string | null;
  gatewayStats: ProbeStats;
  externalStats: ProbeStats;
  mtuOk: boolean;
  bandwidthHogs: BandwidthHog[];
  verdict: NetworkVerdict;
}

export interface NetworkFixReport {
  steps: string[];
  pausedPids: number[];
  pausedNames: string[];
  snapshotId: string | null;
}

export interface AutoSelectTargets {
  safePids: number[];
  bandwidthPids: number[];
  updaterPids: number[];
  safeExes: string[];
  safePersistenceIds: string[];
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

export type SignatureStatus = "microsoft" | "verified" | "unsigned" | "unknown";

export type WindowVisibility =
  | "visible"
  | "hiddenTray"
  | "windowless"
  | "sessionZero";

export type RiskLevel = "protected" | "low" | "medium" | "high";

export type PersistenceKind =
  | "hkcuRun"
  | "hklmRun"
  | "hklmRun32"
  | "hkcuRunOnce"
  | "hklmRunOnce"
  | "hklmRunOnce32"
  | "hkcuPolicyRun"
  | "hklmPolicyRun"
  | "userFolder"
  | "commonFolder"
  | "scheduledTask"
  | "nonMsService"
  | "uwpBackground"
  | "wmiSubscription";

export interface BackgroundProcessItem {
  pid: number;
  parentPid: number;
  name: string;
  exePath: string | null;
  sessionId: number;
  visibility: WindowVisibility;
  memoryMb: number;
  cpuTimeMs: number;
  cpuPct: number;
  gpuPct: number;
  netKbps: number;
  signature: SignatureStatus;
  publisher: string | null;
  triggerSource: string | null;
  risk: RiskLevel;
  protected: boolean;
  protectedReason: string | null;
}

export interface PersistenceItem {
  id: string;
  name: string;
  command: string;
  kind: PersistenceKind;
  location: string;
  enabled: boolean;
  protected: boolean;
  readOnly: boolean;
  risk: RiskLevel;
  detail: string | null;
}

export interface DeepScanSummary {
  totalProcesses: number;
  hiddenOrWindowless: number;
  sessionZeroCount: number;
  unsignedProcesses: number;
  totalPersistence: number;
  wmiWarnings: number;
  protectedCount: number;
}

export interface DeepScanReport {
  summary: DeepScanSummary;
  processes: BackgroundProcessItem[];
  persistence: PersistenceItem[];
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
  vramTotalMb: number | null;
  clockMhz: number | null;
  powerW: number | null;
  fanPct: number | null;
}

export interface Sample {
  cpuPct: number;
  gpu: GpuSample[];
  ramUsedMb: number;
  ramTotalMb: number;
  ramAvailableMb: number;
  ramCommitUsedMb: number;
  ramCommitTotalMb: number;
  cpuFreqMhz: number | null;
  diskReadMbps: number;
  diskWriteMbps: number;
  netRecvMbps: number;
  netSentMbps: number;
  processCount: number;
  uptimeSecs: number;
  pingMs: number | null;
  timerResMs: number;
}

export type GameServerStatus = "good" | "ok" | "high" | "unreachable";

export interface GameServerPing {
  id: string;
  game: string;
  region: string;
  ip: string;
  avgMs: number | null;
  jitterMs: number | null;
  lossPct: number;
  status: GameServerStatus;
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
