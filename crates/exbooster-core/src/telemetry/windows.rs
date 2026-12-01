use std::mem::{size_of, zeroed};
use std::net::Ipv4Addr;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::Duration;

use nvml_wrapper::enum_wrappers::device::TemperatureSensor;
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
    nvml: Option<Nvml>,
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
        let mut has_pdh = false;

        unsafe {
            if PdhOpenQueryW(null(), 0, &mut query) == 0 && !query.is_null() {
                let cpu_path = to_wide(r"\Processor Information(_Total)\% Processor Utility");
                let gpu_path = to_wide(r"\GPU Engine(*engtype_3D)\Utilization Percentage");
                let c_ok = PdhAddEnglishCounterW(query, cpu_path.as_ptr(), 0, &mut cpu_counter) == 0;
                let _ = PdhAddEnglishCounterW(query, gpu_path.as_ptr(), 0, &mut gpu_counter);
                if c_ok {
                    let _ = PdhCollectQueryData(query);
                    has_pdh = true;
                }
            }
        }

        Ok(Self {
            query,
            cpu_counter,
            gpu_counter,
            nvml,
            has_pdh,
        })
    }

    fn pdh_cpu_and_gpu(&self) -> (f64, Option<f64>) {
        if !self.has_pdh || self.query.is_null() {
            return (0.0, None);
        }
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return (0.0, None);
            }
            let mut val: PDH_FMT_COUNTERVALUE = zeroed();
            let cpu = if !self.cpu_counter.is_null()
                && PdhGetFormattedCounterValue(self.cpu_counter, PDH_FMT_DOUBLE, null_mut(), &mut val)
                    == 0
            {
                val.Anonymous.doubleValue.clamp(0.0, 100.0)
            } else {
                0.0
            };

            let gpu = if !self.gpu_counter.is_null() {
                let mut buf_size = 0u32;
                let mut item_count = 0u32;
                let _ = PdhGetFormattedCounterArrayW(
                    self.gpu_counter,
                    PDH_FMT_DOUBLE,
                    &mut buf_size,
                    &mut item_count,
                    null_mut(),
                );
                if buf_size > 0 && item_count > 0 {
                    let elem_size = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
                    let cap = (buf_size as usize + elem_size - 1) / elem_size;
                    let mut items = vec![zeroed::<PDH_FMT_COUNTERVALUE_ITEM_W>(); cap];
                    if PdhGetFormattedCounterArrayW(
                        self.gpu_counter,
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
                        Some(sum.clamp(0.0, 100.0))
                    } else {
                        None
                    }
                } else {
                    None
                }
            } else {
                None
            };

            (cpu, gpu)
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
                        let vram_used_mb = dev
                            .memory_info()
                            .ok()
                            .map(|m| m.used / (1024 * 1024));
                        gpus.push(GpuSample {
                            name,
                            util_pct,
                            temp_c,
                            vram_used_mb,
                        });
                    }
                }
            }
        }

        // 2. ADLX for AMD GPUs
        for m in adlx::sample_gpu_metrics() {
            gpus.push(GpuSample {
                name: m.name,
                util_pct: m.util_pct,
                temp_c: m.temp_c,
                vram_used_mb: m.vram_used_mb,
            });
        }

        // 3. PDH fallback for iGPU / other GPUs when vendor telemetry is absent
        if gpus.is_empty() {
            if let Some(util) = pdh_gpu_util {
                gpus.push(GpuSample {
                    name: "GPU (PDH 3D)".into(),
                    util_pct: util,
                    temp_c: None,
                    vram_used_mb: None,
                });
            }
        }

        gpus
    }

    pub fn sample(&mut self, ping_ip: Ipv4Addr) -> Sample {
        let (cpu_pct, pdh_gpu) = self.pdh_cpu_and_gpu();
        let gpu = self.sample_gpus(pdh_gpu);
        let (ram_used_mb, ram_total_mb) = memory_mb();
        let ping_ms = native::ping(ping_ip, 1000);
        let timer_res_ms = native::query_timer_resolution_ms().unwrap_or(15.6);

        Sample {
            cpu_pct,
            gpu,
            ram_used_mb,
            ram_total_mb,
            ping_ms,
            timer_res_ms,
        }
    }
}

fn memory_mb() -> (u64, u64) {
    unsafe {
        let mut status: MEMORYSTATUSEX = zeroed();
        status.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        if GlobalMemoryStatusEx(&mut status) == 0 {
            return (0, 0);
        }
        let total = status.ullTotalPhys / (1024 * 1024);
        let avail = status.ullAvailPhys / (1024 * 1024);
        (total.saturating_sub(avail), total)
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
