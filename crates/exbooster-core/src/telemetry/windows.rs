use std::mem::{size_of, zeroed};
use std::net::Ipv4Addr;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;

use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;
use windows_sys::Win32::Foundation::CloseHandle;
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW,
    PdhGetFormattedCounterValue, PdhOpenQueryW, PDH_FMT_COUNTERVALUE, PDH_FMT_COUNTERVALUE_ITEM_W,
    PDH_FMT_DOUBLE, PDH_HCOUNTER, PDH_HQUERY,
};
use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

use crate::os::{adlx, native};
use crate::telemetry::{summarize, Benchmark, GpuSample, Sample};
use crate::{CoreError, Result};

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub struct Sampler {
    query: PDH_HQUERY,
    cpu_counter: PDH_HCOUNTER,
    gpu_counter: PDH_HCOUNTER,
    cpu_freq_counter: PDH_HCOUNTER,
    cpu_perf_counter: PDH_HCOUNTER,
    disk_read_counter: PDH_HCOUNTER,
    disk_write_counter: PDH_HCOUNTER,
    net_recv_counter: PDH_HCOUNTER,
    net_sent_counter: PDH_HCOUNTER,
    nvml: Option<Nvml>,
    adlx_available: bool,
    has_pdh: bool,
}

// SAFETY: PDH query/counter handles (PDH_HQUERY/PDH_HCOUNTER) and Nvml are opaque handles
// accessed exclusively under a Mutex<Option<Sampler>> in AppState.
unsafe impl Send for Sampler {}

impl Drop for Sampler {
    fn drop(&mut self) {
        if !self.query.is_null() {
            unsafe {
                PdhCloseQuery(self.query);
            }
        }
    }
}

impl Sampler {
    pub fn new() -> Result<Self> {
        let nvml = Nvml::init().ok();
        let mut query: PDH_HQUERY = null_mut();
        let mut cpu_counter: PDH_HCOUNTER = null_mut();
        let mut gpu_counter: PDH_HCOUNTER = null_mut();
        let mut cpu_freq_counter: PDH_HCOUNTER = null_mut();
        let mut cpu_perf_counter: PDH_HCOUNTER = null_mut();
        let mut disk_read_counter: PDH_HCOUNTER = null_mut();
        let mut disk_write_counter: PDH_HCOUNTER = null_mut();
        let mut net_recv_counter: PDH_HCOUNTER = null_mut();
        let mut net_sent_counter: PDH_HCOUNTER = null_mut();
        let mut has_pdh = false;

        unsafe {
            if PdhOpenQueryW(null(), 0, &mut query) == 0 && !query.is_null() {
                let cpu_path = to_wide(r"\Processor Information(_Total)\% Processor Utility");
                let gpu_path = to_wide(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
                let freq_path = to_wide(r"\Processor Information(_Total)\Processor Frequency");
                let perf_path = to_wide(r"\Processor Information(_Total)\% Processor Performance");
                let disk_r_path = to_wide(r"\PhysicalDisk(_Total)\Disk Read Bytes/sec");
                let disk_w_path = to_wide(r"\PhysicalDisk(_Total)\Disk Write Bytes/sec");
                let net_r_path = to_wide(r"\Network Interface(*)\Bytes Received/sec");
                let net_s_path = to_wide(r"\Network Interface(*)\Bytes Sent/sec");
                let c_ok = PdhAddEnglishCounterW(query, cpu_path.as_ptr(), 0, &mut cpu_counter) == 0;
                let _ = PdhAddEnglishCounterW(query, gpu_path.as_ptr(), 0, &mut gpu_counter);
                let _ = PdhAddEnglishCounterW(query, freq_path.as_ptr(), 0, &mut cpu_freq_counter);
                let _ = PdhAddEnglishCounterW(query, perf_path.as_ptr(), 0, &mut cpu_perf_counter);
                let _ = PdhAddEnglishCounterW(query, disk_r_path.as_ptr(), 0, &mut disk_read_counter);
                let _ = PdhAddEnglishCounterW(query, disk_w_path.as_ptr(), 0, &mut disk_write_counter);
                let _ = PdhAddEnglishCounterW(query, net_r_path.as_ptr(), 0, &mut net_recv_counter);
                let _ = PdhAddEnglishCounterW(query, net_s_path.as_ptr(), 0, &mut net_sent_counter);
                if c_ok {
                    let _ = PdhCollectQueryData(query);
                    has_pdh = true;
                }
            }
        }

        let adlx_available = unsafe { libloading::Library::new("amdadlx64.dll").is_ok() };

        Ok(Self {
            query,
            cpu_counter,
            gpu_counter,
            cpu_freq_counter,
            cpu_perf_counter,
            disk_read_counter,
            disk_write_counter,
            net_recv_counter,
            net_sent_counter,
            nvml,
            adlx_available,
            has_pdh,
        })
    }

    unsafe fn read_scalar(counter: PDH_HCOUNTER) -> Option<f64> {
        if counter.is_null() {
            return None;
        }
        let mut val: PDH_FMT_COUNTERVALUE = zeroed();
        if PdhGetFormattedCounterValue(counter, PDH_FMT_DOUBLE, null_mut(), &mut val) == 0 {
            Some(val.Anonymous.doubleValue.max(0.0))
        } else {
            None
        }
    }

    unsafe fn read_sum_array(counter: PDH_HCOUNTER) -> Option<f64> {
        if counter.is_null() {
            return None;
        }
        let mut buf_size = 0u32;
        let mut item_count = 0u32;
        let _ = PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            null_mut(),
        );
        if buf_size == 0 || item_count == 0 {
            return None;
        }
        let elem_size = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let cap = (buf_size as usize).div_ceil(elem_size);
        let mut items = vec![zeroed::<PDH_FMT_COUNTERVALUE_ITEM_W>(); cap];
        if PdhGetFormattedCounterArrayW(
            counter,
            PDH_FMT_DOUBLE,
            &mut buf_size,
            &mut item_count,
            items.as_mut_ptr(),
        ) == 0
        {
            let sum: f64 = items[..item_count as usize]
                .iter()
                .map(|it| it.FmtValue.Anonymous.doubleValue.max(0.0))
                .sum();
            Some(sum)
        } else {
            None
        }
    }

    fn pdh_metrics(&self) -> (f64, Option<f64>, Option<u32>, f64, f64, f64, f64) {
        if !self.has_pdh || self.query.is_null() {
            return (0.0, None, None, 0.0, 0.0, 0.0, 0.0);
        }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return (0.0, None, None, 0.0, 0.0, 0.0, 0.0);
            }
            let cpu = Self::read_scalar(self.cpu_counter).unwrap_or(0.0).clamp(0.0, 100.0);
            let gpu = Self::read_sum_array(self.gpu_counter).map(|s| s.clamp(0.0, 100.0));
            let base_freq = Self::read_scalar(self.cpu_freq_counter);
            let perf_pct = Self::read_scalar(self.cpu_perf_counter);
            let cpu_freq_mhz = match (base_freq, perf_pct) {
                (Some(f), Some(p)) if f > 0.0 && p > 0.0 => Some(((f * (p / 100.0)).round()) as u32),
                (Some(f), _) if f > 0.0 => Some(f.round() as u32),
                _ => None,
            };
            let to_mb_s = |b: f64| b / (1024.0 * 1024.0);
            let to_mbps = |b: f64| (b * 8.0) / 1_000_000.0;
            let disk_read_mbps = to_mb_s(Self::read_scalar(self.disk_read_counter).unwrap_or(0.0));
            let disk_write_mbps = to_mb_s(Self::read_scalar(self.disk_write_counter).unwrap_or(0.0));
            let net_recv_mbps = to_mbps(Self::read_sum_array(self.net_recv_counter).unwrap_or(0.0));
            let net_sent_mbps = to_mbps(Self::read_sum_array(self.net_sent_counter).unwrap_or(0.0));
            (cpu, gpu, cpu_freq_mhz, disk_read_mbps, disk_write_mbps, net_recv_mbps, net_sent_mbps)
        }
    }

    fn sample_gpus(&self, pdh_gpu_util: Option<f64>) -> Vec<GpuSample> {
        let mut gpus = Vec::new();

        // 1. NVML for NVIDIA GPUs
        if let Some(nvml) = &self.nvml {
            if let Ok(count) = nvml.device_count() {
                for idx in 0..count {
                    if let Ok(dev) = nvml.device_by_index(idx) {
                        let name = dev.name().unwrap_or_else(|_| format!("NVIDIA GPU #{idx}"));
                        let util_pct = dev
                            .utilization_rates()
                            .map(|u| u.gpu as f64)
                            .unwrap_or(0.0);
                        let temp_c = dev
                            .temperature(TemperatureSensor::Gpu)
                            .ok()
                            .map(|t| t as f64);
                        let mem_info = dev.memory_info().ok();
                        let vram_used_mb = mem_info.as_ref().map(|m| m.used / (1024 * 1024));
                        let vram_total_mb = mem_info.as_ref().map(|m| m.total / (1024 * 1024));
                        let clock_mhz = dev.clock_info(Clock::Graphics).ok();
                        let power_w = dev.power_usage().ok().map(|mw| mw as f64 / 1000.0);
                        let fan_pct = dev.fan_speed(0).ok();
                        gpus.push(GpuSample {
                            name,
                            util_pct,
                            temp_c,
                            vram_used_mb,
                            vram_total_mb,
                            clock_mhz,
                            power_w,
                            fan_pct,
                        });
                    }
                }
            }
        }

        // 2. ADLX for AMD GPUs
        if self.adlx_available {
            for m in adlx::sample_gpu_metrics() {
                gpus.push(GpuSample {
                    name: m.name,
                    util_pct: m.util_pct,
                    temp_c: m.temp_c,
                    vram_used_mb: m.vram_used_mb,
                    vram_total_mb: None,
                    clock_mhz: None,
                    power_w: None,
                    fan_pct: None,
                });
            }
        }

        // 3. PDH fallback for iGPU / other GPUs when vendor telemetry is absent
        if gpus.is_empty() {
            if let Some(util) = pdh_gpu_util {
                gpus.push(GpuSample {
                    name: "GPU (PDH 3D)".into(),
                    util_pct: util,
                    temp_c: None,
                    vram_used_mb: None,
                    vram_total_mb: None,
                    clock_mhz: None,
                    power_w: None,
                    fan_pct: None,
                });
            }
        }

        gpus
    }

    pub fn sample(&mut self, ping_ip: Ipv4Addr) -> Sample {
        let (
            cpu_pct,
            pdh_gpu,
            cpu_freq_mhz,
            disk_read_mbps,
            disk_write_mbps,
            net_recv_mbps,
            net_sent_mbps,
        ) = self.pdh_metrics();
        let gpu = self.sample_gpus(pdh_gpu);
        let (ram_used_mb, ram_total_mb, ram_available_mb, ram_commit_used_mb, ram_commit_total_mb) =
            memory_details_mb();
        let ping_ms = native::ping(ping_ip, 1000);
        let timer_res_ms = native::query_timer_resolution_ms().unwrap_or(15.6);
        let process_count = count_processes();
        let uptime_secs = native::uptime_secs();

        Sample {
            cpu_pct,
            gpu,
            ram_used_mb,
            ram_total_mb,
            ram_available_mb,
            ram_commit_used_mb,
            ram_commit_total_mb,
            cpu_freq_mhz,
            disk_read_mbps,
            disk_write_mbps,
            net_recv_mbps,
            net_sent_mbps,
            process_count,
            uptime_secs,
            ping_ms,
            timer_res_ms,
        }
    }
}

fn memory_details_mb() -> (u64, u64, u64, u64, u64) {
    unsafe {
        let mut status: MEMORYSTATUSEX = zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 {
            return (0, 0, 0, 0, 0);
        }
        let mib = 1024 * 1024;
        let total = status.ullTotalPhys / mib;
        let avail = status.ullAvailPhys / mib;
        let used = total.saturating_sub(avail);
        let commit_total = status.ullTotalPageFile / mib;
        let commit_avail = status.ullAvailPageFile / mib;
        let commit_used = commit_total.saturating_sub(commit_avail);
        (used, total, avail, commit_used, commit_total)
    }
}

pub fn count_processes() -> usize {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap == (-1isize as _) {
            return 0;
        }
        let mut entry: PROCESSENTRY32W = zeroed();
        entry.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut count = 0usize;
        if Process32FirstW(snap, &mut entry) != 0 {
            loop {
                count += 1;
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
        }
        CloseHandle(snap);
        count
    }
}

pub fn capture_benchmark(seconds: u64, ping_ip: Ipv4Addr) -> Result<Benchmark> {
    let mut sampler = Sampler::new()?;
    // Give PDH one brief interval before the first real sample
    thread::sleep(Duration::from_millis(250));

    let secs = seconds.max(1);
    let mut samples = Vec::with_capacity(secs as usize);
    for i in 0..secs {
        samples.push(sampler.sample(ping_ip));
        if i + 1 < secs {
            thread::sleep(Duration::from_secs(1));
        }
    }

    let mut pings = Vec::with_capacity(10);
    for i in 0..10 {
        pings.push(native::ping(ping_ip, 1000));
        if i + 1 < 10 {
            thread::sleep(Duration::from_millis(100));
        }
    }

    let proc_count = count_processes();
    if samples.is_empty() {
        return Err(CoreError::Command("no telemetry samples captured".into()));
    }
    Ok(summarize(&samples, &pings, proc_count))
}
