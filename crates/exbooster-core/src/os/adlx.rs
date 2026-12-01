use std::ffi::{c_char, c_void, CStr};
use std::ptr::null_mut;

use libloading::Library;

use crate::{CoreError, Result};

// Verified against GPUOpen-LibrariesAndSDKs/ADLX (ADLXDefines.h, ADLX.h, ISystem.h, I3DSettings.h, IPerformanceMonitoring.h)
const ADLX_OK: i32 = 0;
const ADLX_ALREADY_INITIALIZED: i32 = 2;
const ADLX_NOT_SUPPORTED: i32 = 12;
// ADLX_MAKE_FULL_VER(1, 0, 0, 0) for forward-compatible initialization across ADLX 1.x / 2.x runtimes
const ADLX_MIN_FULL_VER: u64 = 1u64 << 48;

type AdlxInitializeFn = unsafe extern "C" fn(version: u64, pp_system: *mut *mut IAdlxSystem) -> i32;
type AdlxTerminateFn = unsafe extern "C" fn() -> i32;

#[repr(C)]
struct IAdlxInterfaceVtbl {
    acquire: unsafe extern "system" fn(*mut c_void) -> i32,
    release: unsafe extern "system" fn(*mut c_void) -> i32,
    query_interface: unsafe extern "system" fn(*mut c_void, *const u16, *mut *mut c_void) -> i32,
}

#[repr(C)]
struct IAdlxSystemVtbl {
    get_hybrid_graphics_type: *const c_void,
    get_gpus: unsafe extern "system" fn(*mut IAdlxSystem, *mut *mut IAdlxGpuList) -> i32,
    query_interface: *const c_void,
    get_displays_services: *const c_void,
    get_desktops_services: *const c_void,
    get_gpus_changed_handling: *const c_void,
    enable_log: *const c_void,
    get_3d_settings_services:
        unsafe extern "system" fn(*mut IAdlxSystem, *mut *mut IAdlx3DSettingsServices) -> i32,
    get_gpu_tuning_services: *const c_void,
    get_performance_monitoring_services: unsafe extern "system" fn(
        *mut IAdlxSystem,
        *mut *mut IAdlxPerformanceMonitoringServices,
    ) -> i32,
    total_system_ram: *const c_void,
    get_i2c: *const c_void,
}

#[repr(C)]
struct IAdlxSystem {
    vtbl: *const IAdlxSystemVtbl,
}

#[repr(C)]
struct IAdlxGpuListVtbl {
    base: IAdlxInterfaceVtbl,
    size: unsafe extern "system" fn(*mut IAdlxGpuList) -> u32,
    empty: *const c_void,
    begin: *const c_void,
    end: *const c_void,
    at: unsafe extern "system" fn(*mut IAdlxGpuList, u32, *mut *mut IAdlxGpu) -> i32,
}

#[repr(C)]
struct IAdlxGpuList {
    vtbl: *const IAdlxGpuListVtbl,
}

#[repr(C)]
struct IAdlxGpuVtbl {
    base: IAdlxInterfaceVtbl,
    vendor_id: unsafe extern "system" fn(*mut IAdlxGpu, *mut *const c_char) -> i32,
    asic_family_type: *const c_void,
    gpu_type: *const c_void,
    is_external: *const c_void,
    name: unsafe extern "system" fn(*mut IAdlxGpu, *mut *const c_char) -> i32,
}

#[repr(C)]
struct IAdlxGpu {
    vtbl: *const IAdlxGpuVtbl,
}

#[repr(C)]
struct IAdlx3DSettingsServicesVtbl {
    base: IAdlxInterfaceVtbl,
    get_anti_lag: *const c_void,
    get_chill: unsafe extern "system" fn(
        *mut IAdlx3DSettingsServices,
        *mut IAdlxGpu,
        *mut *mut IAdlx3DChill,
    ) -> i32,
    get_boost: *const c_void,
    get_image_sharpening: *const c_void,
    get_enhanced_sync: *const c_void,
    get_wait_for_vertical_refresh: *const c_void,
    get_frame_rate_target_control: *const c_void,
    get_anti_aliasing: *const c_void,
    get_morphological_anti_aliasing: *const c_void,
    get_anisotropic_filtering: *const c_void,
    get_tessellation: *const c_void,
    get_radeon_super_resolution: *const c_void,
    get_reset_shader_cache: unsafe extern "system" fn(
        *mut IAdlx3DSettingsServices,
        *mut IAdlxGpu,
        *mut *mut IAdlx3DResetShaderCache,
    ) -> i32,
}

#[repr(C)]
struct IAdlx3DSettingsServices {
    vtbl: *const IAdlx3DSettingsServicesVtbl,
}

#[repr(C)]
struct IAdlx3DChillVtbl {
    base: IAdlxInterfaceVtbl,
    is_supported: unsafe extern "system" fn(*mut IAdlx3DChill, *mut u8) -> i32,
    is_enabled: unsafe extern "system" fn(*mut IAdlx3DChill, *mut u8) -> i32,
    get_fps_range: *const c_void,
    get_min_fps: *const c_void,
    get_max_fps: *const c_void,
    set_enabled: unsafe extern "system" fn(*mut IAdlx3DChill, u8) -> i32,
}

#[repr(C)]
struct IAdlx3DChill {
    vtbl: *const IAdlx3DChillVtbl,
}

#[repr(C)]
struct IAdlx3DResetShaderCacheVtbl {
    base: IAdlxInterfaceVtbl,
    is_supported: unsafe extern "system" fn(*mut IAdlx3DResetShaderCache, *mut u8) -> i32,
    reset_shader_cache: unsafe extern "system" fn(*mut IAdlx3DResetShaderCache) -> i32,
}

#[repr(C)]
struct IAdlx3DResetShaderCache {
    vtbl: *const IAdlx3DResetShaderCacheVtbl,
}

#[repr(C)]
struct IAdlxPerformanceMonitoringServicesVtbl {
    base: IAdlxInterfaceVtbl,
    get_sampling_interval_range: *const c_void,
    set_sampling_interval: *const c_void,
    get_sampling_interval: *const c_void,
    get_max_history_size_range: *const c_void,
    set_max_history_size: *const c_void,
    get_max_history_size: *const c_void,
    clear_history: *const c_void,
    get_current_history_size: *const c_void,
    start_tracking: *const c_void,
    stop_tracking: *const c_void,
    get_all_metrics_history: *const c_void,
    get_gpu_metrics_history: *const c_void,
    get_system_metrics_history: *const c_void,
    get_fps_history: *const c_void,
    get_current_all_metrics: *const c_void,
    get_current_gpu_metrics: unsafe extern "system" fn(
        *mut IAdlxPerformanceMonitoringServices,
        *mut IAdlxGpu,
        *mut *mut IAdlxGpuMetrics,
    ) -> i32,
}

#[repr(C)]
struct IAdlxPerformanceMonitoringServices {
    vtbl: *const IAdlxPerformanceMonitoringServicesVtbl,
}

#[repr(C)]
struct IAdlxGpuMetricsVtbl {
    base: IAdlxInterfaceVtbl,
    time_stamp: *const c_void,
    gpu_usage: unsafe extern "system" fn(*mut IAdlxGpuMetrics, *mut f64) -> i32,
    gpu_clock_speed: *const c_void,
    gpu_vram_clock_speed: *const c_void,
    gpu_temperature: unsafe extern "system" fn(*mut IAdlxGpuMetrics, *mut f64) -> i32,
    gpu_hotspot_temperature: *const c_void,
    gpu_power: *const c_void,
    gpu_total_board_power: *const c_void,
    gpu_fan_speed: *const c_void,
    gpu_vram: unsafe extern "system" fn(*mut IAdlxGpuMetrics, *mut i32) -> i32,
}

#[repr(C)]
struct IAdlxGpuMetrics {
    vtbl: *const IAdlxGpuMetricsVtbl,
}

struct ComPtr<T>(*mut T);

impl<T> Drop for ComPtr<T> {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let iface = &*(self.0.cast::<*const IAdlxInterfaceVtbl>());
                ((*(*iface)).release)(self.0.cast::<c_void>());
            }
        }
    }
}

struct AdlxSession {
    _lib: Library,
    terminate: Option<AdlxTerminateFn>,
    system: *mut IAdlxSystem,
}

impl Drop for AdlxSession {
    fn drop(&mut self) {
        if let Some(term) = self.terminate {
            unsafe {
                term();
            }
        }
    }
}

impl AdlxSession {
    fn open() -> Result<Self> {
        unsafe {
            let lib = Library::new("amdadlx64.dll")
                .map_err(|e| CoreError::NotFound(format!("amdadlx64.dll unavailable: {e}")))?;
            let init: AdlxInitializeFn = *lib
                .get::<AdlxInitializeFn>(b"ADLXInitialize\0")
                .map_err(|e| CoreError::Command(format!("ADLXInitialize missing: {e}")))?;
            let term: AdlxTerminateFn = *lib
                .get::<AdlxTerminateFn>(b"ADLXTerminate\0")
                .map_err(|e| CoreError::Command(format!("ADLXTerminate missing: {e}")))?;

            let mut system: *mut IAdlxSystem = null_mut();
            let res = init(ADLX_MIN_FULL_VER, &mut system);
            if (res != ADLX_OK && res != ADLX_ALREADY_INITIALIZED) || system.is_null() {
                return Err(CoreError::NotFound(format!(
                    "ADLXInitialize returned {res}"
                )));
            }

            Ok(Self {
                _lib: lib,
                terminate: if res == ADLX_OK { Some(term) } else { None },
                system,
            })
        }
    }

    fn amd_gpus(&self) -> Result<(ComPtr<IAdlxGpuList>, Vec<ComPtr<IAdlxGpu>>)> {
        unsafe {
            let mut list: *mut IAdlxGpuList = null_mut();
            let res = ((*(*self.system).vtbl).get_gpus)(self.system, &mut list);
            if res != ADLX_OK || list.is_null() {
                return Err(CoreError::Command(format!("ADLX GetGPUs failed: {res}")));
            }
            let list_guard = ComPtr(list);
            let count = ((*(*list).vtbl).size)(list);
            let mut gpus = Vec::new();
            for i in 0..count {
                let mut gpu: *mut IAdlxGpu = null_mut();
                if ((*(*list).vtbl).at)(list, i, &mut gpu) == ADLX_OK && !gpu.is_null() {
                    let gpu_guard = ComPtr(gpu);
                    let mut vendor_ptr: *const c_char = std::ptr::null();
                    if ((*(*gpu).vtbl).vendor_id)(gpu, &mut vendor_ptr) == ADLX_OK
                        && !vendor_ptr.is_null()
                    {
                        let vendor = CStr::from_ptr(vendor_ptr).to_string_lossy();
                        if vendor.contains("1002") {
                            gpus.push(gpu_guard);
                        }
                    }
                }
            }
            if gpus.is_empty() {
                return Err(CoreError::NotFound("no AMD GPU found via ADLX".into()));
            }
            Ok((list_guard, gpus))
        }
    }
}

pub fn chill_get() -> Result<Option<bool>> {
    let session = AdlxSession::open()?;
    let (_list, gpus) = session.amd_gpus()?;
    unsafe {
        let mut svc: *mut IAdlx3DSettingsServices = null_mut();
        let res = ((*(*session.system).vtbl).get_3d_settings_services)(session.system, &mut svc);
        if res != ADLX_OK || svc.is_null() {
            return Err(CoreError::Command(format!(
                "ADLX Get3DSettingsServices failed: {res}"
            )));
        }
        let _svc = ComPtr(svc);

        for gpu in &gpus {
            let mut chill: *mut IAdlx3DChill = null_mut();
            let res = ((*(*svc).vtbl).get_chill)(svc, gpu.0, &mut chill);
            if res == ADLX_NOT_SUPPORTED || chill.is_null() {
                continue;
            }
            if res != ADLX_OK {
                return Err(CoreError::Command(format!("ADLX GetChill failed: {res}")));
            }
            let _chill = ComPtr(chill);
            let mut supported = 0u8;
            if ((*(*chill).vtbl).is_supported)(chill, &mut supported) != ADLX_OK || supported == 0 {
                continue;
            }
            let mut enabled = 0u8;
            let res = ((*(*chill).vtbl).is_enabled)(chill, &mut enabled);
            if res != ADLX_OK {
                return Err(CoreError::Command(format!(
                    "ADLX Chill IsEnabled failed: {res}"
                )));
            }
            return Ok(Some(enabled != 0));
        }
        Ok(None)
    }
}

pub fn chill_set(on: bool) -> Result<()> {
    let session = AdlxSession::open()?;
    let (_list, gpus) = session.amd_gpus()?;
    unsafe {
        let mut svc: *mut IAdlx3DSettingsServices = null_mut();
        let res = ((*(*session.system).vtbl).get_3d_settings_services)(session.system, &mut svc);
        if res != ADLX_OK || svc.is_null() {
            return Err(CoreError::Command(format!(
                "ADLX Get3DSettingsServices failed: {res}"
            )));
        }
        let _svc = ComPtr(svc);

        let mut any_set = false;
        for gpu in &gpus {
            let mut chill: *mut IAdlx3DChill = null_mut();
            let res = ((*(*svc).vtbl).get_chill)(svc, gpu.0, &mut chill);
            if res == ADLX_NOT_SUPPORTED || chill.is_null() {
                continue;
            }
            if res != ADLX_OK {
                return Err(CoreError::Command(format!("ADLX GetChill failed: {res}")));
            }
            let _chill = ComPtr(chill);
            let mut supported = 0u8;
            if ((*(*chill).vtbl).is_supported)(chill, &mut supported) == ADLX_OK && supported != 0 {
                let res = ((*(*chill).vtbl).set_enabled)(chill, u8::from(on));
                if res != ADLX_OK {
                    return Err(CoreError::Command(format!(
                        "ADLX Chill SetEnabled failed: {res}"
                    )));
                }
                any_set = true;
            }
        }
        if !any_set {
            return Err(CoreError::NotFound(
                "ADLX Radeon Chill is not supported on this GPU".into(),
            ));
        }
        Ok(())
    }
}

pub fn reset_shader_cache() -> Result<String> {
    let session = AdlxSession::open()?;
    let (_list, gpus) = session.amd_gpus()?;
    unsafe {
        let mut svc: *mut IAdlx3DSettingsServices = null_mut();
        let res = ((*(*session.system).vtbl).get_3d_settings_services)(session.system, &mut svc);
        if res != ADLX_OK || svc.is_null() {
            return Err(CoreError::Command(format!(
                "ADLX Get3DSettingsServices failed: {res}"
            )));
        }
        let _svc = ComPtr(svc);

        let mut count = 0usize;
        for gpu in &gpus {
            let mut reset: *mut IAdlx3DResetShaderCache = null_mut();
            let res = ((*(*svc).vtbl).get_reset_shader_cache)(svc, gpu.0, &mut reset);
            if res == ADLX_NOT_SUPPORTED || reset.is_null() {
                continue;
            }
            if res != ADLX_OK {
                return Err(CoreError::Command(format!(
                    "ADLX GetResetShaderCache failed: {res}"
                )));
            }
            let _reset = ComPtr(reset);
            let mut supported = 0u8;
            if ((*(*reset).vtbl).is_supported)(reset, &mut supported) == ADLX_OK && supported != 0 {
                let res = ((*(*reset).vtbl).reset_shader_cache)(reset);
                if res != ADLX_OK {
                    return Err(CoreError::Command(format!(
                        "ADLX ResetShaderCache failed: {res}"
                    )));
                }
                count += 1;
            }
        }
        if count == 0 {
            return Err(CoreError::NotFound(
                "ADLX ResetShaderCache not supported on AMD GPU".into(),
            ));
        }
        Ok(format!("Reset AMD shader cache on {count} GPU(s)"))
    }
}

pub struct AdlxGpuMetric {
    pub name: String,
    pub util_pct: f64,
    pub temp_c: Option<f64>,
    pub vram_used_mb: Option<u64>,
}

pub fn sample_gpu_metrics() -> Vec<AdlxGpuMetric> {
    let Ok(session) = AdlxSession::open() else {
        return Vec::new();
    };
    let Ok((_list, gpus)) = session.amd_gpus() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    unsafe {
        let mut perf: *mut IAdlxPerformanceMonitoringServices = null_mut();
        if ((*(*session.system).vtbl).get_performance_monitoring_services)(session.system, &mut perf)
            != ADLX_OK
            || perf.is_null()
        {
            return out;
        }
        let _perf = ComPtr(perf);

        for gpu in &gpus {
            let mut name_ptr: *const c_char = std::ptr::null();
            let name = if ((*(*gpu.0).vtbl).name)(gpu.0, &mut name_ptr) == ADLX_OK
                && !name_ptr.is_null()
            {
                CStr::from_ptr(name_ptr).to_string_lossy().into_owned()
            } else {
                "AMD GPU".to_string()
            };

            let mut metrics: *mut IAdlxGpuMetrics = null_mut();
            if ((*(*perf).vtbl).get_current_gpu_metrics)(perf, gpu.0, &mut metrics) != ADLX_OK
                || metrics.is_null()
            {
                continue;
            }
            let _m = ComPtr(metrics);

            let mut usage = 0.0f64;
            if ((*(*metrics).vtbl).gpu_usage)(metrics, &mut usage) != ADLX_OK {
                usage = 0.0;
            }
            let mut temp = 0.0f64;
            let temp_c = if ((*(*metrics).vtbl).gpu_temperature)(metrics, &mut temp) == ADLX_OK {
                Some(temp)
            } else {
                None
            };
            let mut vram = 0i32;
            let vram_used_mb = if ((*(*metrics).vtbl).gpu_vram)(metrics, &mut vram) == ADLX_OK
                && vram >= 0
            {
                Some(vram as u64)
            } else {
                None
            };

            out.push(AdlxGpuMetric {
                name,
                util_pct: usage,
                temp_c,
                vram_used_mb,
            });
        }
    }
    out
}
