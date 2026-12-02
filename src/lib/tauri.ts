import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  AutoDnsReport,
  AutoSelectTargets,
  Benchmark,
  BenchmarkReport,
  CleanReport,
  DeepScanReport,
  DnsPingResult,
  GameServerPing,
  GameStateView,
  HardwareProfile,
  IndexDrive,
  NetworkDiagnosticReport,
  NetworkFixReport,
  RestoreReport,
  Sample,
  ScanEntry,
  Session,
  Settings,
  SmartBoostReport,
  StartupEntry,
  TweakView,
} from "../types";

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    "__TAURI_INTERNALS__" in (window as unknown as Record<string, unknown>)
  );
}

// Dev-only preview state so browser verification renders realistic data with zero console errors.
// Production builds and Tauri WebView always bypass this and call real IPC commands.
interface DevState {
  profile: HardwareProfile;
  settings: Settings;
  tweaks: TweakView[];
  snapshots: Session[];
  startup: StartupEntry[];
  deepScan: DeepScanReport;
  suspendedPids: number[];
  drives: IndexDrive[];
  scanEntries: ScanEntry[];
  reports: BenchmarkReport[];
  gameState: GameStateView;
  tick: number;
}

const devState: DevState = {
  profile: {
    formFactor: "Desktop",
    cpu: {
      vendor: "Amd",
      model: "AMD Ryzen 7 7800X3D 8-Core Processor",
      cores: 8,
      threads: 16,
      intelHybrid: false,
      amdX3d: true,
      amdMultiCcd: false,
    },
    gpus: [
      {
        vendor: "Nvidia",
        name: "NVIDIA GeForce RTX 4070 SUPER",
      },
    ],
    totalMemoryBytes: 32 * 1024 * 1024 * 1024,
    disks: [
      {
        name: "Samsung SSD 990 PRO 1TB",
        kind: "Nvme",
        sizeBytes: 1000 * 1024 * 1024 * 1024,
      },
      {
        name: "WD Black SN850X 2TB",
        kind: "Nvme",
        sizeBytes: 2000 * 1024 * 1024 * 1024,
      },
    ],
  },
  settings: {
    expertUnlocked: false,
    runInBackground: true,
    gameModeEnabled: true,
    gameExes: ["valorant.exe", "cs2.exe"],
    suspendExes: ["chrome.exe", "discord.exe"],
    dnsProvider: "cloudflare",
    standbyThresholdMb: 1024,
    timerResolution100ns: 5000,
  },
  tweaks: [
    { id: "cpu.gaming_plan", pillar: "cpuPower", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerPlan", targets: ["PowerCfg /setactive (EXBooster Gaming)", "GUID Ultimate/HighPerf (Desktop) | Balanced PERFEPP=20 (Laptop)"], smart: true, applied: true, unsupported: null, error: null },
    { id: "cpu.mmcss_games", pillar: "cpuPower", tier: "safe", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\Tasks\\Games", "HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\SystemResponsiveness"], smart: true, applied: false, unsupported: null, error: null },
    { id: "cpu.power_throttling_off", pillar: "cpuPower", tier: "safe", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\Power\\PowerThrottling\\PowerThrottlingOff"], smart: true, applied: false, unsupported: null, error: null },
    { id: "cpu.core_parking_off", pillar: "cpuPower", tier: "expert", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerValue", targets: ["PowerCfg SUB_PROCESSOR / CPMINCORES (0cc5b647-c1df-4637-891a-dec35c318583)"], smart: false, applied: false, unsupported: null, error: null },
    { id: "cpu.pcie_aspm_off", pillar: "cpuPower", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerValue", targets: ["PowerCfg SUB_PCIEXPRESS / ASPM (ee12f906-d277-404b-b6da-e5fa1a576df5)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "cpu.hetero_policy_perf", pillar: "cpuPower", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerValue", targets: ["PowerCfg SUB_PROCESSOR / SCHEDPOLICY (93b8b6dc-0698-4d1c-9ee4-0644e900c85d)", "PowerCfg SUB_PROCESSOR / SHORTSCHEDPOLICY (bae08b81-2d5e-4688-ad6a-132433566544)"], smart: false, applied: null, unsupported: "notIntelHybrid", error: null },
    { id: "cpu.win32_priority_separation", pillar: "cpuPower", tier: "expert", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\PriorityControl\\Win32PrioritySeparation"], smart: false, applied: false, unsupported: null, error: null },
    { id: "cpu.idle_thresholds", pillar: "cpuPower", tier: "expert", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerValue", targets: ["PowerCfg SUB_PROCESSOR / IDLEDEMOTE (4b92d758-5a24-4851-a470-815d78aee119)", "PowerCfg SUB_PROCESSOR / IDLEPROMOTE (7b224883-b3cc-4d79-819f-8374152cbe7c)"], smart: false, applied: false, unsupported: null, error: null },

    { id: "ram.trim_enabled", pillar: "ramStorage", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\FileSystem\\DisableDeleteNotification"], smart: true, applied: true, unsupported: null, error: null },
    { id: "ram.ntfs_last_access_off", pillar: "ramStorage", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\FileSystem\\NtfsDisableLastAccessUpdate"], smart: true, applied: false, unsupported: null, error: null },
    { id: "ram.nvme_idle_off", pillar: "ramStorage", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerValue", targets: ["PowerCfg SUB_DISK / NVME_IDLE_PRIMARY (d639518a-e56d-4345-8af2-b9f32fb26109)", "PowerCfg SUB_DISK / NVME_IDLE_SECONDARY (d3d55efd-c1ff-424e-9dc3-441be7833010)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "ram.ntfs_8dot3_off", pillar: "ramStorage", tier: "safe", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\FileSystem\\NtfsDisable8dot3NameCreation"], smart: false, applied: false, unsupported: null, error: null },
    { id: "ram.memory_compression_off", pillar: "ramStorage", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "memoryCompression", targets: ["MMAgent (Disable-MMAgent -MemoryCompression)"], smart: false, applied: false, unsupported: null, error: null },
    { id: "ram.disable_paging_executive", pillar: "ramStorage", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Memory Management\\DisablePagingExecutive"], smart: false, applied: false, unsupported: null, error: null },
    { id: "ram.sysmain_manual", pillar: "ramStorage", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Services\\SysMain\\Start"], smart: false, applied: false, unsupported: null, error: null },

    { id: "gpu.game_mode_on", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\Software\\Microsoft\\GameBar\\AutoGameModeEnabled", "HKCU\\Software\\Microsoft\\GameBar\\AllowAutoGameMode"], smart: true, applied: true, unsupported: null, error: null },
    { id: "gpu.hags_on", pillar: "gpuDisplay", tier: "safe", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\\HwSchMode"], smart: false, applied: false, unsupported: null, error: null },
    { id: "gpu.nv_max_performance", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "nvDrs", targets: ["NVAPI DRS Base Profile / PREFERRED_PSTATE (0x1057EB71)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "gpu.nv_shader_cache", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "nvDrs", targets: ["NVAPI DRS Base Profile / PS_SHADERDISKCACHE_MAX_SIZE (0x00AC8497)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "gpu.nv_low_latency_on", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "nvDrs", targets: ["NVAPI DRS Base Profile / PRERENDERLIMIT (0x007BA09E = 1)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "gpu.windowed_opt_on", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\System\\GameConfigStore\\GameDVR_FSEBehaviorMode", "HKCU\\System\\GameConfigStore\\GameDVR_HonorUserFSEBehaviorMode", "HKCU\\System\\GameConfigStore\\GameDVR_DXGIHonorFSEWindowsCompatible"], smart: true, applied: false, unsupported: null, error: null },
    { id: "gpu.dwm_transparency_off", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\\EnableTransparency"], smart: false, applied: false, unsupported: null, error: null },
    { id: "gpu.amd_chill_off", pillar: "gpuDisplay", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "amdAdlx", targets: ["ADLX IADLX3DChill::SetEnabled(false)"], smart: false, applied: null, unsupported: "noAmd", error: null },
    { id: "gpu.mpo_off", pillar: "gpuDisplay", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Microsoft\\Windows\\Dwm\\OverlayTestMode"], smart: false, applied: false, unsupported: null, error: null },
    { id: "gpu.msi_mode", pillar: "gpuDisplay", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Enum\\PCI\\<Display>\\...\\MessageSignaledInterruptProperties\\MSISupported"], smart: false, applied: false, unsupported: null, error: null },

    { id: "debloat.telemetry_min", pillar: "debloat", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\DataCollection\\AllowTelemetry"], smart: true, applied: false, unsupported: null, error: null },
    { id: "debloat.consumer_off", pillar: "debloat", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Policies\\Microsoft\\Dsh\\AllowNewsAndInterests", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\CloudContent\\DisableWindowsConsumerFeatures", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\ContentDeliveryManager"], smart: true, applied: false, unsupported: null, error: null },
    { id: "debloat.gamebar_dvr_off", pillar: "debloat", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\System\\GameConfigStore\\GameDVR_Enabled", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\GameDVR\\AllowGameDVR"], smart: false, applied: false, unsupported: null, error: null },
    { id: "debloat.telemetry_tasks_off", pillar: "debloat", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "scheduledTask", targets: ["\\Microsoft\\Windows\\Application Experience\\Microsoft Compatibility Appraiser", "\\Microsoft\\Windows\\Customer Experience Improvement Program\\Consolidator", "\\Microsoft\\Windows\\Customer Experience Improvement Program\\UsbCeip", "\\Microsoft\\Windows\\DiskDiagnostic\\Microsoft-Windows-DiskDiagnosticDataCollector"], smart: true, applied: false, unsupported: null, error: null },
    { id: "debloat.uwp_bg_apps_off", pillar: "debloat", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications\\GlobalUserDisabled", "HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\AppPrivacy\\LetAppsRunInBackground"], smart: false, applied: false, unsupported: null, error: null },
    { id: "debloat.wer_off", pillar: "debloat", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\Windows Error Reporting\\Disabled", "HKLM\\SYSTEM\\CurrentControlSet\\Services\\WerSvc\\Start"], smart: false, applied: false, unsupported: null, error: null },
    { id: "debloat.services_deep", pillar: "debloat", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Services\\{Fax,MapsBroker,RetailDemo,RemoteRegistry,DiagTrack,dmwappushservice,WMPNetworkSvc}\\Start"], smart: false, applied: false, unsupported: null, error: null },

    { id: "input.mouse_accel_off", pillar: "inputLatency", tier: "safe", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\Control Panel\\Mouse\\{MouseSpeed,MouseThreshold1,MouseThreshold2}"], smart: true, applied: true, unsupported: null, error: null },
    { id: "input.usb_suspend_off", pillar: "inputLatency", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "powerValue", targets: ["PowerCfg SUB_USB / USBSELECTIVESUSPEND (48e6b7a6-50f5-4782-a5d4-53bb8f07e226)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "input.accessibility_hotkeys_off", pillar: "inputLatency", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKCU\\Control Panel\\Accessibility\\StickyKeys\\Flags", "HKCU\\Control Panel\\Accessibility\\Keyboard Response\\Flags", "HKCU\\Control Panel\\Accessibility\\ToggleKeys\\Flags"], smart: true, applied: false, unsupported: null, error: null },
    { id: "input.global_timer_res", pillar: "inputLatency", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Control\\Session Manager\\kernel\\GlobalTimerResolutionRequests"], smart: false, applied: false, unsupported: null, error: null },
    { id: "input.bcd_dynamic_tick", pillar: "inputLatency", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "bcd", targets: ["bcdedit /set {current} disabledynamictick yes"], smart: false, applied: false, unsupported: null, error: null },
    { id: "input.bcd_platform_tick", pillar: "inputLatency", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "bcd", targets: ["bcdedit /set {current} useplatformtick yes"], smart: false, applied: false, unsupported: null, error: null },
    { id: "input.msi_usb_audio", pillar: "inputLatency", tier: "expert", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Enum\\PCI\\<USB|MEDIA>\\...\\MessageSignaledInterruptProperties\\MSISupported"], smart: false, applied: false, unsupported: null, error: null },

    { id: "net.throttling_off", pillar: "network", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\\Multimedia\\SystemProfile\\NetworkThrottlingIndex"], smart: true, applied: false, unsupported: null, error: null },
    { id: "net.nic_power_off", pillar: "network", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: true, rollbackKind: "nicProperty", targets: ["Set-NetAdapterAdvancedProperty (*EEE, GreenEthernet, PowerSavingMode, *SelectiveSuspend = 0)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "net.delivery_opt_off", pillar: "network", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SOFTWARE\\Policies\\Microsoft\\Windows\\DeliveryOptimization\\DODownloadMode"], smart: true, applied: false, unsupported: null, error: null },
    { id: "net.rss_enabled", pillar: "network", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: true, rollbackKind: "nicProperty", targets: ["Set-NetAdapterAdvancedProperty (*RSS = 1)"], smart: true, applied: false, unsupported: null, error: null },
    { id: "net.tcp_nodelay", pillar: "network", tier: "safe", requiresReboot: true, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "registry", targets: ["HKLM\\SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters\\Interfaces\\<GUID>\\{TcpAckFrequency,TCPNoDelay}"], smart: true, applied: false, unsupported: null, error: null },
    { id: "net.dns_fast", pillar: "network", tier: "safe", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: false, rollbackKind: "dns", targets: ["Set-DnsClientServerAddress (Active Physical NICs)"], smart: false, applied: false, unsupported: null, error: null },
    { id: "net.nic_buffers", pillar: "network", tier: "expert", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: true, rollbackKind: "nicProperty", targets: ["Set-NetAdapterAdvancedProperty (*InterruptModeration = 0, *ReceiveBuffers = Max, *TransmitBuffers = Max)"], smart: false, applied: false, unsupported: null, error: null },
    { id: "net.flow_control_off", pillar: "network", tier: "expert", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: true, rollbackKind: "nicProperty", targets: ["Set-NetAdapterAdvancedProperty (*FlowControl = 0, *PacketCoalescing = 0)"], smart: false, applied: false, unsupported: null, error: null },
    { id: "net.nic_offloads", pillar: "network", tier: "expert", requiresReboot: false, antiCheatSafe: true, briefNetworkDrop: true, rollbackKind: "nicProperty", targets: ["Set-NetAdapterAdvancedProperty (*LsoV2IPv4 = 0, *LsoV2IPv6 = 0, *PMARPOffload = 0, *PMNSOffload = 0)"], smart: false, applied: false, unsupported: null, error: null },
  ],
  snapshots: [
    {
      id: "snap-smart-001",
      label: "Smart Boost Session",
      createdAtUnix: Math.floor(Date.now() / 1000) - 3600 * 4,
      restorePointCreated: true,
      entries: [
        { tweakId: "cpu.gaming_plan", change: { kind: "powerPlan" } },
        { tweakId: "ram.trim_enabled", change: { kind: "registry" } },
        { tweakId: "gpu.game_mode_on", change: { kind: "registry" } },
        { tweakId: "input.mouse_accel_off", change: { kind: "registry" } },
      ],
    },
  ],
  startup: [
    { id: "st-vgc", name: "Riot Vanguard Tray", command: "\"C:\\Program Files\\Riot Vanguard\\vgtray.exe\"", source: "hklmRun", enabled: true, protected: true },
    { id: "st-steam", name: "Steam Client Bootstrapper", command: "\"C:\\Program Files (x86)\\Steam\\steam.exe\" -silent", source: "hkcuRun", enabled: false, protected: false },
    { id: "st-discord", name: "Discord", command: "\"C:\\Users\\User\\AppData\\Local\\Discord\\Update.exe\" --processStart Discord.exe", source: "hkcuRun", enabled: true, protected: false },
  ],
  deepScan: {
    summary: {
      totalProcesses: 5,
      hiddenOrWindowless: 2,
      sessionZeroCount: 2,
      unsignedProcesses: 1,
      totalPersistence: 6,
      wmiWarnings: 1,
      protectedCount: 3,
    },
    processes: [
      {
        pid: 8824,
        parentPid: 1420,
        name: "VendorAutoUpdater.exe",
        exePath: "C:\\Users\\Gamer\\AppData\\Local\\Temp\\VendorAutoUpdater.exe",
        sessionId: 1,
        visibility: "hiddenTray",
        memoryMb: 118,
        cpuTimeMs: 4200,
        cpuPct: 4.8,
        gpuPct: 0.0,
        netKbps: 640.5,
        signature: "unsigned",
        publisher: null,
        triggerSource: "HKCU\\...\\Policies\\Explorer\\Run",
        risk: "high",
        protected: false,
        protectedReason: null,
      },
      {
        pid: 5120,
        parentPid: 980,
        name: "RGBSyncHelper.exe",
        exePath: "C:\\Program Files\\PeripheralSuite\\RGBSyncHelper.exe",
        sessionId: 1,
        visibility: "windowless",
        memoryMb: 342,
        cpuTimeMs: 18500,
        cpuPct: 7.4,
        gpuPct: 2.1,
        netKbps: 12.0,
        signature: "verified",
        publisher: "Peripheral Co.",
        triggerSource: "\\Vendor\\RGBSyncDaemon",
        risk: "medium",
        protected: false,
        protectedReason: null,
      },
      {
        pid: 3180,
        parentPid: 1420,
        name: "Discord.exe",
        exePath: "C:\\Users\\Gamer\\AppData\\Local\\Discord\\app-1.0\\Discord.exe",
        sessionId: 1,
        visibility: "visible",
        memoryMb: 286,
        cpuTimeMs: 9200,
        cpuPct: 2.3,
        gpuPct: 8.6,
        netKbps: 145.2,
        signature: "verified",
        publisher: "Discord Inc.",
        triggerSource: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        risk: "low",
        protected: false,
        protectedReason: null,
      },
      {
        pid: 1104,
        parentPid: 688,
        name: "vgc.exe",
        exePath: "C:\\Program Files\\Riot Vanguard\\vgc.exe",
        sessionId: 0,
        visibility: "sessionZero",
        memoryMb: 44,
        cpuTimeMs: 2100,
        cpuPct: 0.4,
        gpuPct: 0.0,
        netKbps: 1.8,
        signature: "verified",
        publisher: "Riot Games, Inc.",
        triggerSource: "HKLM\\SYSTEM\\CurrentControlSet\\Services\\vgc",
        risk: "protected",
        protected: true,
        protectedReason: "antiCheat",
      },
      {
        pid: 2460,
        parentPid: 688,
        name: "MsMpEng.exe",
        exePath: null,
        sessionId: 0,
        visibility: "sessionZero",
        memoryMb: 162,
        cpuTimeMs: 31400,
        cpuPct: 1.5,
        gpuPct: 0.0,
        netKbps: 0.0,
        signature: "microsoft",
        publisher: "Microsoft Windows",
        triggerSource: null,
        risk: "protected",
        protected: true,
        protectedReason: "windowsSecurity",
      },
    ],
    persistence: [
      {
        id: "wmi:EventConsumer:TelemetryWatcher",
        name: "TelemetryWatcher",
        command: "powershell.exe -WindowStyle Hidden -File C:\\ProgramData\\Vendor\\watch.ps1",
        kind: "wmiSubscription",
        location: "root\\subscription (EventConsumer)",
        enabled: true,
        protected: false,
        readOnly: true,
        risk: "high",
        detail: "EventConsumer",
      },
      {
        id: "hkcu_policy_run:VendorAutoUpdater",
        name: "VendorAutoUpdater",
        command: "\"C:\\Users\\Gamer\\AppData\\Local\\Temp\\VendorAutoUpdater.exe\" --silent",
        kind: "hkcuPolicyRun",
        location: "HKCU\\...\\Policies\\Explorer\\Run",
        enabled: true,
        protected: false,
        readOnly: false,
        risk: "high",
        detail: null,
      },
      {
        id: "task:\\Vendor\\RGBSyncDaemon",
        name: "RGBSyncDaemon",
        command: "\"C:\\Program Files\\PeripheralSuite\\RGBSyncHelper.exe\" --bg",
        kind: "scheduledTask",
        location: "\\Vendor\\",
        enabled: true,
        protected: false,
        readOnly: false,
        risk: "medium",
        detail: "Peripheral Co.",
      },
      {
        id: "svc:VendorTelemetrySvc",
        name: "Vendor Telemetry Service",
        command: "\"C:\\Program Files\\PeripheralSuite\\TelemetrySvc.exe\"",
        kind: "nonMsService",
        location: "HKLM\\SYSTEM\\CurrentControlSet\\Services\\VendorTelemetrySvc",
        enabled: true,
        protected: false,
        readOnly: false,
        risk: "medium",
        detail: "Running",
      },
      {
        id: "uwp_bg:Vendor.CompanionApp",
        name: "Vendor.CompanionApp",
        command: "Vendor.CompanionApp",
        kind: "uwpBackground",
        location: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications\\Vendor.CompanionApp",
        enabled: true,
        protected: false,
        readOnly: false,
        risk: "low",
        detail: null,
      },
      {
        id: "hklm_run:Riot Vanguard Tray",
        name: "Riot Vanguard Tray",
        command: "\"C:\\Program Files\\Riot Vanguard\\vgtray.exe\"",
        kind: "hklmRun",
        location: "HKLM\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Run",
        enabled: true,
        protected: true,
        readOnly: true,
        risk: "protected",
        detail: null,
      },
    ],
  },
  suspendedPids: [],
  drives: [
    { letter: "C", label: "Windows NVMe", excluded: false },
    { letter: "D", label: "Games Library", excluded: true },
  ],
  scanEntries: [
    { id: "user_temp", bytes: 482 * 1024 * 1024, files: 1240 },
    { id: "windows_temp", bytes: 194 * 1024 * 1024, files: 312 },
    { id: "dx_shader", bytes: 328 * 1024 * 1024, files: 84 },
    { id: "nvidia_shader", bytes: 896 * 1024 * 1024, files: 215 },
    { id: "amd_shader", bytes: 0, files: 0 },
    { id: "wu_download", bytes: 640 * 1024 * 1024, files: 46 },
    { id: "recycle_bin", bytes: 145 * 1024 * 1024, files: 19 },
  ],
  reports: [
    {
      id: "rep-001",
      before: { takenAt: Math.floor(Date.now() / 1000) - 3600, cpuAvg: 18.4, gpuAvg: 9.2, ramUsedMb: 11840, processCount: 182, pingAvg: 24.6, pingJitter: 3.1, pingLossPct: 0, timerResMs: 15.6 },
      after: { takenAt: Math.floor(Date.now() / 1000) - 3590, cpuAvg: 11.8, gpuAvg: 7.5, ramUsedMb: 10120, processCount: 154, pingAvg: 17.2, pingJitter: 1.4, pingLossPct: 0, timerResMs: 0.5 },
      deltas: [
        { metric: "cpuAvg", before: 18.4, after: 11.8, better: true },
        { metric: "ramUsedMb", before: 11840, after: 10120, better: true },
        { metric: "pingAvg", before: 24.6, after: 17.2, better: true },
        { metric: "timerResMs", before: 15.6, after: 0.5, better: true },
      ],
      smartBoost: { sessionId: "snap-smart-001", applied: ["cpu.gaming_plan", "gpu.game_mode_on"], already: ["ram.trim_enabled"], failed: [], rebootRequired: false },
    },
  ],
  gameState: {
    active: false,
    game: null,
    pid: null,
    suspendedCount: 0,
  },
  tick: 0,
};

async function devMockInvoke<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<T> {
  switch (cmd) {
    case "get_hardware_profile":
      return structuredClone(devState.profile) as T;
    case "list_snapshots":
      return structuredClone(devState.snapshots) as T;
    case "is_elevated":
      return true as T;
    case "get_settings":
      return structuredClone(devState.settings) as T;
    case "save_settings": {
      if (args?.settings) {
        devState.settings = structuredClone(args.settings as Settings);
      }
      return undefined as T;
    }
    case "list_tweaks":
      return structuredClone(devState.tweaks) as T;
    case "apply_tweak": {
      const id = String(args?.id ?? "");
      const target = devState.tweaks.find((tw) => tw.id === id);
      if (target && target.unsupported === null) {
        target.applied = true;
        devState.snapshots.unshift({
          id: `snap-${Date.now()}`,
          label: `Manual: ${id}`,
          createdAtUnix: Math.floor(Date.now() / 1000),
          restorePointCreated: false,
          entries: [{ tweakId: id, change: { kind: "registry" } }],
        });
      }
      return undefined as T;
    }
    case "revert_tweak": {
      const id = String(args?.id ?? "");
      const target = devState.tweaks.find((tw) => tw.id === id);
      if (target && target.unsupported === null) {
        target.applied = false;
      }
      devState.snapshots = devState.snapshots
        .map((s) => ({
          ...s,
          entries: s.entries.filter((e) => e.tweakId !== id),
        }))
        .filter((s) => s.entries.length > 0);
      return { restored: 1, failed: [] } satisfies RestoreReport as T;
    }
    case "run_action":
      return "OK" as T;
    case "list_startup":
      return structuredClone(devState.startup) as T;
    case "set_startup": {
      const id = String(args?.id ?? "");
      const enabled = Boolean(args?.enabled);
      const item = devState.startup.find((s) => s.id === id);
      if (item && !item.protected) item.enabled = enabled;
      return undefined as T;
    }
    case "deep_scan_background":
      return structuredClone(devState.deepScan) as T;
    case "set_persistence_enabled": {
      const id = String(args?.id ?? "");
      const enabled = Boolean(args?.enabled);
      const item = devState.deepScan.persistence.find((p) => p.id === id);
      if (item && !item.protected && !item.readOnly) {
        item.enabled = enabled;
        devState.snapshots.unshift({
          id: `snap-${Date.now()}`,
          label: `Persistence: ${item.name}`,
          createdAtUnix: Math.floor(Date.now() / 1000),
          restorePointCreated: false,
          entries: [{ tweakId: `persistence:${id}`, change: { kind: "registry" } }],
        });
      }
      return undefined as T;
    }
    case "suspend_process_safe": {
      const pid = Number(args?.pid ?? 0);
      const proc = devState.deepScan.processes.find((p) => p.pid === pid);
      if (proc && !proc.protected && !devState.suspendedPids.includes(pid)) {
        devState.suspendedPids.push(pid);
      }
      return undefined as T;
    }
    case "resume_process_safe": {
      const pid = Number(args?.pid ?? 0);
      devState.suspendedPids = devState.suspendedPids.filter((x) => x !== pid);
      return undefined as T;
    }
    case "list_index_drives":
      return structuredClone(devState.drives) as T;
    case "set_index_excluded": {
      const letter = String(args?.letter ?? "");
      const excluded = Boolean(args?.excluded);
      const d = devState.drives.find((x) => x.letter === letter);
      if (d) d.excluded = excluded;
      return undefined as T;
    }
    case "measure_dns":
      return [
        { provider: "cloudflare", ms: 14 },
        { provider: "google", ms: 19 },
        { provider: "quad9", ms: 12 },
        { provider: "nextDns", ms: 23 },
      ] satisfies DnsPingResult[] as T;
    case "auto_dns": {
      devState.settings.dnsProvider = "quad9";
      const snapId = `snap-autodns-${Date.now()}`;
      devState.snapshots.unshift({
        id: snapId,
        label: "net.auto_dns",
        createdAtUnix: Math.floor(Date.now() / 1000),
        restorePointCreated: false,
        entries: [{ tweakId: "net.dns_fast", change: { kind: "dns" } }],
      });
      return {
        chosen: "quad9",
        applied: true,
        snapshotId: snapId,
        results: [
          { provider: "cloudflare", primaryIp: "1.1.1.1", avgMs: 14.3, jitterMs: 1.2, lossPct: 0 },
          { provider: "google", primaryIp: "8.8.8.8", avgMs: 19.1, jitterMs: 2.0, lossPct: 0 },
          { provider: "quad9", primaryIp: "9.9.9.9", avgMs: 11.8, jitterMs: 0.9, lossPct: 0 },
          { provider: "nextDns", primaryIp: "45.90.28.0", avgMs: 23.4, jitterMs: 2.5, lossPct: 0 },
        ],
      } satisfies AutoDnsReport as T;
    }
    case "network_check": {
      const hogs = devState.deepScan.processes
        .filter((p) => !p.protected && !devState.suspendedPids.includes(p.pid) && (p.name.toLowerCase().includes("updater") || p.name.toLowerCase().includes("onedrive")))
        .map((p) => ({
          pid: p.pid,
          name: p.name,
          exePath: p.exePath,
          memoryMb: p.memoryMb,
          category: "updater",
        }));
      return {
        gatewayIp: "192.168.1.1",
        isWifi: false,
        wifiSignalPct: null,
        interfaceAlias: "Ethernet",
        gatewayStats: { avgMs: 1.2, jitterMs: 0.3, lossPct: 0 },
        externalStats: { avgMs: 16.4, jitterMs: 1.4, lossPct: 0 },
        mtuOk: true,
        bandwidthHogs: hogs,
        verdict: hogs.length > 0 ? "localPc" : "healthy",
      } satisfies NetworkDiagnosticReport as T;
    }
    case "fix_network": {
      const resetStack = Boolean(args?.resetStack);
      const steps = ["flushdns", "arp_clear"];
      if (resetStack) {
        steps.push("winsock_reset", "tcpip_reset");
      }
      steps.push("auto_dns");
      devState.settings.dnsProvider = "quad9";
      const pausedPids: number[] = [];
      const pausedNames: string[] = [];
      for (const p of devState.deepScan.processes) {
        if (!p.protected && !p.name.toLowerCase().includes("discord") && p.name.toLowerCase().includes("updater")) {
          if (!devState.suspendedPids.includes(p.pid)) {
            devState.suspendedPids.push(p.pid);
          }
          pausedPids.push(p.pid);
          pausedNames.push(p.name);
        }
      }
      if (pausedPids.length > 0) steps.push("pause_bandwidth_hogs");
      const snapId = `snap-fixnet-${Date.now()}`;
      devState.snapshots.unshift({
        id: snapId,
        label: "net.auto_dns",
        createdAtUnix: Math.floor(Date.now() / 1000),
        restorePointCreated: false,
        entries: [{ tweakId: "net.dns_fast", change: { kind: "dns" } }],
      });
      return {
        steps,
        pausedPids,
        pausedNames,
        snapshotId: snapId,
      } satisfies NetworkFixReport as T;
    }
    case "apply_tweaks_batch": {
      const ids = (args?.ids as string[]) ?? [];
      const applied: string[] = [];
      const already: string[] = [];
      let rebootRequired = false;
      for (const id of ids) {
        const tw = devState.tweaks.find((x) => x.id === id);
        if (!tw || tw.unsupported !== null) continue;
        if (tw.tier === "expert" && !devState.settings.expertUnlocked) continue;
        if (tw.applied) {
          already.push(id);
        } else {
          tw.applied = true;
          applied.push(id);
          if (tw.requiresReboot) rebootRequired = true;
        }
      }
      const sessionId = applied.length > 0 ? `snap-batch-${Date.now()}` : "";
      if (applied.length > 0) {
        devState.snapshots.unshift({
          id: sessionId,
          label: "Batch Apply",
          createdAtUnix: Math.floor(Date.now() / 1000),
          restorePointCreated: true,
          entries: applied.map((tweakId) => ({ tweakId, change: { kind: "registry" } })),
        });
      }
      return {
        sessionId,
        applied,
        already,
        failed: [],
        rebootRequired,
      } satisfies SmartBoostReport as T;
    }
    case "auto_select_background": {
      const safePids: number[] = [];
      const bandwidthPids: number[] = [];
      const updaterPids: number[] = [];
      const safeExes: string[] = [];
      for (const p of devState.deepScan.processes) {
        if (p.protected || p.name.toLowerCase().includes("discord") || p.name.toLowerCase().includes("vgc")) continue;
        if (p.name.toLowerCase().includes("updater")) {
          updaterPids.push(p.pid);
          safePids.push(p.pid);
          safeExes.push(p.name);
        } else if (p.visibility !== "visible" && (p.risk === "high" || p.risk === "medium")) {
          safePids.push(p.pid);
          safeExes.push(p.name);
        }
      }
      const safePersistenceIds = devState.deepScan.persistence
        .filter((item) => item.enabled && !item.protected && !item.readOnly && item.risk !== "low")
        .map((item) => item.id);
      return {
        safePids,
        bandwidthPids,
        updaterPids,
        safeExes,
        safePersistenceIds,
      } satisfies AutoSelectTargets as T;
    }
    case "smart_boost": {
      const applied: string[] = [];
      const already: string[] = [];
      let rebootRequired = false;
      for (const tw of devState.tweaks) {
        if (tw.smart && tw.unsupported === null) {
          if (tw.applied) {
            already.push(tw.id);
          } else {
            tw.applied = true;
            applied.push(tw.id);
            if (tw.requiresReboot) rebootRequired = true;
          }
        }
      }
      devState.settings.dnsProvider = "quad9";
      devState.settings.gameModeEnabled = true;
      for (const exe of ["VendorAutoUpdater.exe", "RGBSyncHelper.exe"]) {
        if (!devState.settings.suspendExes.some((x) => x.toLowerCase() === exe.toLowerCase())) {
          devState.settings.suspendExes.push(exe);
        }
      }
      const sessionId = `snap-smart-${Date.now()}`;
      if (applied.length > 0) {
        devState.snapshots.unshift({
          id: sessionId,
          label: "Smart Boost Session",
          createdAtUnix: Math.floor(Date.now() / 1000),
          restorePointCreated: true,
          entries: applied.map((tweakId) => ({
            tweakId,
            change: { kind: "registry" },
          })),
        });
      }
      return {
        sessionId,
        applied,
        already,
        failed: [],
        rebootRequired,
      } satisfies SmartBoostReport as T;
    }
    case "capture_benchmark": {
      const bench: Benchmark = {
        takenAt: Math.floor(Date.now() / 1000),
        cpuAvg: 12.4,
        gpuAvg: 8.1,
        ramUsedMb: 10480,
        processCount: 158,
        pingAvg: 17.8,
        pingJitter: 1.3,
        pingLossPct: 0,
        timerResMs: 0.5,
      };
      return bench as T;
    }
    case "save_benchmark_report": {
      const before = args?.before as Benchmark;
      const after = args?.after as Benchmark;
      const smartBoost = args?.smartBoost as SmartBoostReport;
      const rep: BenchmarkReport = {
        id: `rep-${Date.now()}`,
        before,
        after,
        deltas: [
          { metric: "cpuAvg", before: before.cpuAvg, after: Math.max(8, after.cpuAvg - 3.2), better: true },
          { metric: "ramUsedMb", before: before.ramUsedMb, after: after.ramUsedMb - 640, better: true },
          { metric: "pingAvg", before: before.pingAvg ?? 21, after: 16.4, better: true },
          { metric: "timerResMs", before: 15.6, after: 0.5, better: true },
        ],
        smartBoost,
      };
      devState.reports.unshift(rep);
      return rep as T;
    }
    case "cleaner_scan":
      return structuredClone(devState.scanEntries) as T;
    case "cleaner_clean": {
      const ids = (args?.ids as string[]) ?? [];
      let freedBytes = 0;
      let deleted = 0;
      for (const entry of devState.scanEntries) {
        if (ids.includes(entry.id)) {
          freedBytes += entry.bytes;
          deleted += entry.files;
          entry.bytes = 0;
          entry.files = 0;
        }
      }
      return { freedBytes, deleted, skipped: 4 } satisfies CleanReport as T;
    }
    case "get_telemetry": {
      devState.tick += 1;
      const wave = Math.sin(devState.tick * 0.6);
      const ramUsedMb = Math.round(10420 + wave * 120);
      const ramTotalMb = 32768;
      const sample: Sample = {
        cpuPct: Number((14.2 + wave * 3.5).toFixed(1)),
        gpu: [
          {
            name: "NVIDIA GeForce RTX 4070 SUPER",
            utilPct: Math.round(12 + wave * 4),
            tempC: Math.round(41 + wave * 2),
            vramUsedMb: 1420,
            vramTotalMb: 12288,
            clockMhz: Math.round(2475 + wave * 45),
            powerW: Number((38.4 + wave * 4.5).toFixed(1)),
            fanPct: 32,
          },
        ],
        ramUsedMb,
        ramTotalMb,
        ramAvailableMb: ramTotalMb - ramUsedMb,
        ramCommitUsedMb: ramUsedMb + 2450,
        ramCommitTotalMb: 36864,
        cpuFreqMhz: Math.round(4450 + wave * 120),
        diskReadMbps: Number((14.6 + Math.abs(wave) * 8.2).toFixed(1)),
        diskWriteMbps: Number((4.1 + Math.abs(wave) * 2.5).toFixed(1)),
        netRecvMbps: Number((6.4 + Math.abs(wave) * 3.1).toFixed(2)),
        netSentMbps: Number((1.2 + Math.abs(wave) * 0.6).toFixed(2)),
        processCount: 158,
        uptimeSecs: 14820 + devState.tick,
        pingMs: Math.round(17 + wave * 2),
        timerResMs: 0.5,
      };
      return sample as T;
    }
    case "measure_game_servers": {
      const servers: GameServerPing[] = [
        { id: "val_sg", game: "Valorant / SEA", region: "Singapore", ip: "35.187.224.1", avgMs: 42.3, jitterMs: 1.4, lossPct: 0, status: "good" },
        { id: "val_hk", game: "Valorant / Asia", region: "Hong Kong", ip: "35.221.64.1", avgMs: 56.8, jitterMs: 2.1, lossPct: 0, status: "good" },
        { id: "val_tyo", game: "Valorant / Japan", region: "Tokyo", ip: "35.200.0.1", avgMs: 74.2, jitterMs: 2.8, lossPct: 0, status: "ok" },
        { id: "cs2_sg", game: "CS2 / Dota 2", region: "Singapore", ip: "103.28.54.1", avgMs: 48.0, jitterMs: 1.9, lossPct: 0, status: "good" },
        { id: "cs2_tyo", game: "CS2 / Dota 2", region: "Tokyo", ip: "45.121.184.1", avgMs: 72.5, jitterMs: 3.1, lossPct: 0, status: "ok" },
        { id: "cs2_syd", game: "CS2 / Oceania", region: "Sydney", ip: "103.10.125.1", avgMs: 146.4, jitterMs: 5.2, lossPct: 0, status: "high" },
        { id: "cs2_eu", game: "CS2 / EU", region: "Frankfurt", ip: "146.66.152.1", avgMs: 188.0, jitterMs: 6.4, lossPct: 0, status: "high" },
        { id: "edge_cf", game: "Cloudflare Edge", region: "Nearest", ip: "1.1.1.1", avgMs: 16.2, jitterMs: 0.8, lossPct: 0, status: "good" },
      ];
      return servers as T;
    }
    case "list_reports":
      return structuredClone(devState.reports) as T;
    case "get_game_state":
      return structuredClone(devState.gameState) as T;
    case "restore_snapshot": {
      const id = String(args?.id ?? "");
      const snap = devState.snapshots.find((s) => s.id === id);
      const count = snap ? snap.entries.length : 0;
      if (snap) {
        for (const e of snap.entries) {
          const tw = devState.tweaks.find((x) => x.id === e.tweakId);
          if (tw && tw.unsupported === null) tw.applied = false;
        }
      }
      devState.snapshots = devState.snapshots.filter((s) => s.id !== id);
      return { restored: count, failed: [] } satisfies RestoreReport as T;
    }
    case "restore_all": {
      const count = devState.snapshots.reduce((acc, s) => acc + s.entries.length, 0);
      for (const tw of devState.tweaks) {
        if (tw.unsupported === null) tw.applied = false;
      }
      devState.snapshots = [];
      return { restored: count, failed: [] } satisfies RestoreReport as T;
    }
    default:
      throw new Error(`Unknown dev mock IPC command: ${cmd}`);
  }
}

export async function tauriInvoke<T>(
  cmd: string,
  args?: Record<string, unknown>
): Promise<T> {
  if (isTauriRuntime() || !import.meta.env.DEV) {
    return invoke<T>(cmd, args);
  }
  return devMockInvoke<T>(cmd, args);
}

export async function tauriListen<T>(
  event: string,
  handler: (ev: { payload: T }) => void
): Promise<() => void> {
  if (isTauriRuntime() || !import.meta.env.DEV) {
    return listen<T>(event, handler);
  }
  return () => {};
}
