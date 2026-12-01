# Kế hoạch Thiết kế & Triển khai — EXBooster

## 1. Mục tiêu & Ranh giới Sản phẩm

**EXBooster** là phần mềm tối ưu hóa Windows All-in-One chuyên sâu dành cho cộng đồng game thủ, xây dựng bằng **Tauri v2 (Rust Core Engine + React / TypeScript / Tailwind UI)**.

- **Tối ưu sâu toàn hệ thống**: 6 trụ cột tối ưu hệ thống + **Dọn rác / Cache sạch** + **Real-time Game Mode** + **Giám sát phần cứng & Benchmark trước–sau**.
- **An toàn & Hoàn tác 100%**: Mọi tinh chỉnh đều lưu trạng thái gốc (**Atomic Snapshot**) trước khi thay đổi để hoàn tác từng mục hoặc toàn bộ chỉ với 1 bấm, kèm tạo **Windows System Restore Point**.
- **Tự nhận diện phần cứng (Hardware-Aware)**: Tự phân biệt **Laptop vs Desktop**, **Intel Hybrid (P/E-core) vs AMD (X3D/Multi-CCD)**, **NVIDIA / AMD / Intel GPU**, **SSD / HDD**, dung lượng RAM để **Smart Boost** chỉ áp dụng đúng tweak có lợi cho máy đó.
- **100% Local / Offline-first**: Không bắt đăng nhập, không phụ thuộc backend server ở Giai đoạn 1.
- **Siêu nhẹ khi chạy nền**: Khi thu nhỏ xuống System Tray, hủy hoàn toàn cửa sổ WebView2 — chỉ giữ tiến trình Rust nền (**~5–15 MB RAM, ~0% CPU**), và cho phép tắt hẳn chạy nền nếu không dùng.
- **Song ngữ Việt / Anh (i18n)** ngay từ đầu: Màn hình chính có nút **Smart Boost** + các tab chi tiết bật/tắt từng tweak kèm nhãn **Safe / Expert** và mô tả tác động.
- **Ranh giới đỏ (Tuyệt đối không làm)**:
  - **KHÔNG BAO GIỜ động vào file trong thư mục cài đặt game**.
  - **KHÔNG dùng kernel driver tự viết (Ring-0)**, **KHÔNG inject vào game**, **KHÔNG nạp `WinRing0`** (tránh bị Riot Vanguard / FACEIT AC chặn).
  - **KHÔNG tắt âm thầm Windows Security / Anti-Cheat / dịch vụ thiết yếu** (Audio, Bluetooth, Wi-Fi, Printer) ở chế độ mặc định.

---

## 2. Kiến trúc Hệ thống

```mermaid
flowchart TD
    subgraph UI["Tauri v2 Frontend (React + TypeScript + Tailwind + i18n VI/EN)"]
        Home["Home / Smart Boost"]
        TweaksUI["6 Optimization Pillar Tabs"]
        CleanerUI["Cleaner & Cache"]
        MonitorUI["Hardware Monitor & Benchmark"]
        GameModeUI["Real-time Game Mode & Profiles"]
        RestoreUI["Snapshots & Restore Center"]
        Phase2UI["[Phase 2] Game Hub & Esports Tracker"]
    end

    subgraph IPC["Tauri v2 IPC Bridge (Typed Commands & Events)"]
        Cmd["tauri::command API"]
        Evt["Event Stream (1Hz Telemetry / Game State)"]
    end

    subgraph Core["Rust Workspace: crates/exbooster-core"]
        HW["Hardware Profiler<br/>(Desktop/Laptop, Intel/AMD, GPU, RAM, SSD)"]
        Registry["Tweak Registry & Engine<br/>(Safe / Expert Tiers, Hardware Guards)"]
        Snapshot["Atomic Snapshot & Restore Engine<br/>(JSON Backup + System Restore Point)"]
        Cleaner["Safe Cleaner Engine<br/>(Strict OS/Shader Allowlist)"]
        Daemon["Real-time Game Mode Watcher<br/>(Process Monitor, Standby RAM, Power, Timer)"]
        Telemetry["Anti-Cheat-Safe Telemetry<br/>(NVML / ADLX / PDH / Ping)"]
        PluginBus["[Phase 2] GameUtilityModule Trait<br/>(CS2 GSI / LoL LCU / OpenDota)"]
    end

    subgraph OS["Windows 10 / 11 Native APIs (User-Mode + Admin)"]
        WinAPI["Win32 / windows-rs<br/>(Registry, SCM, PowrProf, NtDll, Process)"]
        NetAPI["Network / NIC / DNS<br/>(CIM / Netsh / ICMP)"]
        GPUAPI["Vendor APIs<br/>(NVML / ADLX)"]
    end

    UI <--> IPC <--> Core
    Core --> OS
```

### Quy ước kỹ thuật quan trọng
- **Tách `crates/exbooster-core` độc lập khỏi Tauri**: Mọi thao tác chạm hệ điều hành (Registry, Service, PowerCfg, Filesystem, Process) đều đi qua trait (`OsContext`) có bản **Windows thật** và bản **Mock** để chạy Unit Test 100% an toàn mà không làm hỏng máy dev.
- **Quyền Administrator (UAC)**: Nhúng manifest `requireAdministrator` để chỉ hỏi UAC **1 lần khi mở app**, tránh popup liên tục khi chỉnh Registry/Power/Services/Standby RAM.
- **Đọc cảm biến an toàn với Anti-Cheat**: Dùng **NVML** (NVIDIA), **ADLX/ADL** (AMD) và **Windows PDH / WMI** (CPU/RAM/Disk/Network) — 100% user-mode, không dùng `WinRing0`.

---

## 3. Cấu trúc Thư mục Dự án (`d:\EXBooster`)

```text
d:\EXBooster\
├── Cargo.toml                         # Rust Workspace (crates/exbooster-core, src-tauri)
├── package.json                       # React, Vite, Tailwind, Lucide, i18next
├── crates\exbooster-core\src\
│   ├── hardware\                      # Auto-detect CPU/GPU/RAM/Disk/Laptop vs Desktop
│   ├── os\                            # Trait abstractions + Windows real impl + Mock impl
│   ├── snapshot\                      # Atomic JSON snapshots (%ProgramData%\EXBooster\snapshots)
│   ├── tweaks\                        # 6 trụ cột tối ưu (mỗi tweak implement trait Tweak)
│   ├── cleaner\                       # Safe Cleaner (strict allowlist, khóa thư mục game)
│   ├── gamemode\                      # Real-time Game Detector + Auto-Boost + Auto-Revert
│   ├── telemetry\                     # NVML/ADLX/PDH Monitor + Before/After Benchmark
│   └── modules\                       # [Phase 2] Plugin trait cho Game Hub & Esports Tracker
├── src-tauri\src\
│   ├── main.rs / commands.rs          # Tauri IPC handlers
│   └── tray.rs                        # System Tray (hủy/tạo lại WebView2 để tiết kiệm RAM)
└── src\                               # React + TypeScript + Tailwind UI
    ├── i18n\                          # vi.json, en.json
    ├── components\                    # Layout, Sidebar, TweakCard, SafetyBadge, ConfirmModal
    └── pages\                         # Home (Smart Boost), Tweaks, GameMode, Cleaner, Monitor, Restore, Settings
```

---

## 4. Chi tiết 6 Trụ cột Tối ưu & Các Module Cốt lõi

### 4.1. 6 Trụ cột Tối ưu (Phân tầng Safe / Expert)

| Trụ cột | Chế độ **Safe / Anti-Cheat Ready** (Mặc định) | Chế độ **Extreme / Expert** (Cảnh báo rõ) |
|---|---|---|
| **1. CPU & Power** | Tạo & kích hoạt EXBooster Gaming Power Plan (Desktop: Ultimate/High Perf; Laptop: Balanced-Gaming tránh quá nhiệt); tối ưu MMCSS cho game; tắt Power Throttling cho game. | Mở khóa & tắt CPU Core Parking ẩn; tinh chỉnh Idle Demote/Promote threshold. |
| **2. RAM & Storage** | Dọn Standby RAM thông minh theo ngưỡng (chỉ xả khi Free RAM thấp, tránh stutter); kiểm tra & chạy SSD TRIM; tắt Indexing trên ổ chỉ chứa game (tùy chọn). | Tắt Memory Compression (chỉ khuyến nghị máy ≥ 32 GB RAM); tinh chỉnh SysMain có chọn lọc. |
| **3. GPU & Display** | Bật Windows Game Mode; tùy chọn HAGS; tinh chỉnh NVIDIA/AMD Power Management & Shader Cache qua cấu hình driver/hệ thống (không động file game). | Toggle MPO (Multi-Plane Overlay) xử lý giật/nháy khung hình; MSI Mode cho GPU PCIe. |
| **4. Windows Debloat** | Tắt Telemetry mức an toàn, Widgets/Tips/Consumer Features, Startup thừa, Xbox Game Bar/DVR (tùy chọn); whitelist cứng bảo vệ Anti-Cheat, Audio, Bluetooth, Wi-Fi, Printer. | Debloat sâu các service nền ít dùng (Fax, MapsBroker, RetailDemo, RemoteRegistry...). |
| **5. Input & Latency** | Tắt Enhance Pointer Precision (chuẩn hóa chuột 1:1); tắt USB Selective Suspend; quản lý Timer Resolution động (0.5–1ms khi vào game). | Tinh chỉnh BCDedit nâng cao (`disabledynamictick`, `useplatformtick` có kiểm tra tương thích); MSI Mode cho USB/Audio. |
| **6. Network & Ping** | Tắt `NetworkThrottlingIndex`; tắt tiết kiệm điện card mạng (NIC EEE/Power Saving); tối ưu TCP/IP (`TCPNoDelay`, RSS); đổi DNS nhanh (Cloudflare/Google/NextDNS) kèm đo ping trực tiếp. | Tinh chỉnh Interrupt Moderation & Receive/Transmit Buffers của NIC (cảnh báo ngắt mạng 1–2 giây khi áp dụng). |

### 4.2. Các Module đi kèm Giai đoạn 1
- **Safe Cleaner**: Chỉ quét & dọn theo **allowlist cứng** (`%TEMP%`, `C:\Windows\Temp`, DirectX/NVIDIA/AMD Shader Cache, Windows Update Download Cache, Recycle Bin); từ chối mọi đường dẫn thuộc thư mục game.
- **Real-time Game Mode (System Tray)**: Tự nhận diện khi mở game → chuyển Power Plan, bật Timer Resolution 0.5–1ms, tạm dừng app nền người dùng chọn, canh ngưỡng Standby RAM, tối ưu CPU Priority/Affinity (tự bỏ qua êm ái nếu tiến trình được Anti-Cheat bảo vệ) → **tự hoàn tác toàn bộ khi thoát game**.
- **Hardware Monitor & Before/After Benchmark**: Hiển thị trực tiếp CPU/RAM/GPU/Ping/Timer Resolution và chụp so sánh **Trước vs Sau khi Smart Boost** bằng số liệu đo được thực tế.
- **Restore Center**: Hoàn tác từng tweak, theo từng phiên Smart Boost, hoặc **Restore All to Baseline**.

### 4.3. Giai đoạn 2 (Module hóa sẵn sàng)
- **Game Hub & Esports Tracker**: Cắm vào `modules/` thông qua trait `GameUtilityModule`, đọc dữ liệu read-only từ nguồn chính thống (**CS2 GSI**, **Dota 2 GSI / OpenDota**, **LoL LCU**) — không inject, không sửa file game.

---

## 5. Lộ trình Triển khai theo Mốc (Milestones)

1. **Mốc 1 — Nền tảng & Core Engine**: Khởi tạo Tauri v2 + Rust Workspace + React/Tailwind + i18n VI/EN; xây `OsContext` (Windows + Mock), **Hardware Profiler**, và **Atomic Snapshot / Restore Engine** kèm Unit Test.
2. **Mốc 2 — 6 Trụ cột Tối ưu & Smart Boost**: Triển khai 6 module tweak (`inspect` / `apply` / `revert`), thuật toán **Smart Boost** theo phần cứng, màn hình **Home**, **6 Pillar Tabs**, và **Restore Center**.
3. **Mốc 3 — Safe Cleaner & Giám sát / Benchmark**: Triển khai **Safe Cleaner**, **Telemetry (NVML/ADLX/PDH/Ping)** và báo cáo **Before / After Diagnostics**.
4. **Mốc 4 — Real-time Game Mode & System Tray Siêu nhẹ**: Xây watcher nhận diện game, auto-boost/auto-revert, và cơ chế hủy WebView2 khi thu nhỏ xuống Tray (mục tiêu < 15 MB RAM).
5. **Mốc 5 — Đóng gói & Kiểm thử Thực tế**: Hoàn thiện UAC manifest, bản dịch VI/EN, bộ cài NSIS, và kiểm thử Restore Roundtrip trên Windows thực.
6. **Mốc 6 (Giai đoạn 2) — Game Hub & Esports Tracker**: Bổ sung module CS2 / Dota 2 / LoL theo hợp đồng `GameUtilityModule`.

---

## 6. Kế hoạch Kiểm chứng

- **Tự động**:
  - `cargo test --workspace`: kiểm chứng toàn bộ vòng đời `inspect → apply → snapshot → revert` trên `MockOsContext`, kiểm chứng `laptop_safe` guard và allowlist của `SafeCleaner`.
  - `npm run typecheck && npm run build` và `cargo tauri build --no-bundle`.
- **Thủ công trên Windows**:
  - Kiểm tra nhận diện phần cứng (Desktop/Laptop, CPU, GPU, RAM, SSD).
  - Chạy **Smart Boost** → kiểm tra báo cáo Before/After & file snapshot → chạy **Restore All** và đối chiếu thông số về đúng gốc.
  - Kiểm tra khóa cảnh báo ở **Expert Mode**, kiểm tra RAM khi ẩn xuống System Tray (< 15 MB), và test Real-time Game Mode khi mở/đóng game.
