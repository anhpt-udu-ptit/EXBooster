use serde::{Deserialize, Deserializer, Serialize};

use crate::os::OsContext;
use crate::Result;

fn null_as_default<'de, D, T>(deserializer: D) -> std::result::Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Default + Deserialize<'de>,
{
    Ok(Option::<T>::deserialize(deserializer)?.unwrap_or_default())
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct RawCpu {
    pub name: Option<String>,
    pub manufacturer: Option<String>,
    pub number_of_cores: Option<u32>,
    pub number_of_logical_processors: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct RawGpu {
    pub name: Option<String>,
    pub adapter_compatibility: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
pub struct RawDisk {
    pub friendly_name: Option<String>,
    pub media_type: Option<u16>,
    pub bus_type: Option<u16>,
    pub size: Option<u64>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RawHardware {
    #[serde(deserialize_with = "null_as_default")]
    pub cpus: Vec<RawCpu>,
    #[serde(deserialize_with = "null_as_default")]
    pub gpus: Vec<RawGpu>,
    #[serde(deserialize_with = "null_as_default")]
    pub total_memory_bytes: u64,
    #[serde(deserialize_with = "null_as_default")]
    pub chassis_types: Vec<u16>,
    #[serde(deserialize_with = "null_as_default")]
    pub has_battery: bool,
    #[serde(deserialize_with = "null_as_default")]
    pub disks: Vec<RawDisk>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum FormFactor {
    Laptop,
    Desktop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum CpuVendor {
    Intel,
    Amd,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuInfo {
    pub vendor: CpuVendor,
    pub model: String,
    pub cores: u32,
    pub threads: u32,
    pub intel_hybrid: bool,
    pub amd_x3d: bool,
    pub amd_multi_ccd: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GpuInfo {
    pub vendor: GpuVendor,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum DiskKind {
    Nvme,
    Ssd,
    Hdd,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskInfo {
    pub name: String,
    pub kind: DiskKind,
    pub size_bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareProfile {
    pub form_factor: FormFactor,
    pub cpu: CpuInfo,
    pub gpus: Vec<GpuInfo>,
    pub total_memory_bytes: u64,
    pub disks: Vec<DiskInfo>,
}

const LAPTOP_CHASSIS: &[u16] = &[8, 9, 10, 11, 12, 14, 18, 21, 30, 31, 32];
const DESKTOP_CHASSIS: &[u16] = &[3, 4, 5, 6, 7, 13, 15, 16, 35, 36];

fn classify_form_factor(chassis_types: &[u16], has_battery: bool) -> FormFactor {
    if chassis_types.iter().any(|c| LAPTOP_CHASSIS.contains(c)) {
        return FormFactor::Laptop;
    }
    if chassis_types.iter().any(|c| DESKTOP_CHASSIS.contains(c)) {
        return FormFactor::Desktop;
    }
    if has_battery {
        FormFactor::Laptop
    } else {
        FormFactor::Desktop
    }
}

fn classify_cpu(cpus: &[RawCpu]) -> CpuInfo {
    let Some(first) = cpus.first() else {
        return CpuInfo {
            vendor: CpuVendor::Other,
            model: String::new(),
            cores: 0,
            threads: 0,
            intel_hybrid: false,
            amd_x3d: false,
            amd_multi_ccd: false,
        };
    };

    let model = first.name.clone().unwrap_or_default().trim().to_string();
    let manufacturer = first.manufacturer.as_deref().unwrap_or("");
    let mfg_upper = manufacturer.to_uppercase();
    let model_upper = model.to_uppercase();

    let vendor = if mfg_upper.contains("INTEL") || model_upper.contains("INTEL") {
        CpuVendor::Intel
    } else if mfg_upper.contains("AMD") || model_upper.contains("AMD") {
        CpuVendor::Amd
    } else {
        CpuVendor::Other
    };

    let cores = first.number_of_cores.unwrap_or(0);
    let threads = first.number_of_logical_processors.unwrap_or(0);

    // shortcut: heuristic from name/thread counts, upgrade to GetSystemCpuSetInformation EfficiencyClass if misdetected
    let intel_hybrid = vendor == CpuVendor::Intel
        && (model_upper.contains("CORE ULTRA")
            || model_upper.contains("CORE(TM) ULTRA")
            || (cores > 0 && threads > cores && threads < 2 * cores));

    let amd_x3d = vendor == CpuVendor::Amd && model_upper.contains("X3D");

    // shortcut: heuristic from core count, upgrade to topology CCD count if misdetected
    let amd_multi_ccd = vendor == CpuVendor::Amd && cores > 8;

    CpuInfo {
        vendor,
        model,
        cores,
        threads,
        intel_hybrid,
        amd_x3d,
        amd_multi_ccd,
    }
}

fn classify_gpu_vendor(name: &str, compat: &str) -> GpuVendor {
    let combined = format!("{name} {compat}").to_uppercase();
    if combined.contains("NVIDIA") {
        GpuVendor::Nvidia
    } else if combined.contains("AMD")
        || combined.contains("ADVANCED MICRO")
        || combined.contains("RADEON")
    {
        GpuVendor::Amd
    } else if combined.contains("INTEL") {
        GpuVendor::Intel
    } else {
        GpuVendor::Other
    }
}

fn classify_disk_kind(bus_type: Option<u16>, media_type: Option<u16>) -> DiskKind {
    if bus_type == Some(17) {
        return DiskKind::Nvme;
    }
    match media_type {
        Some(4) => DiskKind::Ssd,
        Some(3) => DiskKind::Hdd,
        _ => DiskKind::Unknown,
    }
}

pub fn classify(raw: &RawHardware) -> HardwareProfile {
    let form_factor = classify_form_factor(&raw.chassis_types, raw.has_battery);
    let cpu = classify_cpu(&raw.cpus);
    let gpus = raw
        .gpus
        .iter()
        .map(|g| {
            let name = g.name.clone().unwrap_or_default().trim().to_string();
            let compat = g.adapter_compatibility.as_deref().unwrap_or("");
            GpuInfo {
                vendor: classify_gpu_vendor(&name, compat),
                name,
            }
        })
        .collect();
    let disks = raw
        .disks
        .iter()
        .map(|d| DiskInfo {
            name: d.friendly_name.clone().unwrap_or_default().trim().to_string(),
            kind: classify_disk_kind(d.bus_type, d.media_type),
            size_bytes: d.size.unwrap_or(0),
        })
        .collect();

    HardwareProfile {
        form_factor,
        cpu,
        gpus,
        total_memory_bytes: raw.total_memory_bytes,
        disks,
    }
}

pub fn detect(os: &dyn OsContext) -> Result<HardwareProfile> {
    Ok(classify(&os.query_hardware()?))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cpu(name: &str, mfg: &str, cores: u32, threads: u32) -> RawCpu {
        RawCpu {
            name: Some(name.into()),
            manufacturer: Some(mfg.into()),
            number_of_cores: Some(cores),
            number_of_logical_processors: Some(threads),
        }
    }

    #[test]
    fn parses_powershell_json_with_null_and_array() {
        let json = r#"{
            "cpus":[{"Name":"Intel(R) Core(TM) i7-12700H","Manufacturer":"GenuineIntel","NumberOfCores":14,"NumberOfLogicalProcessors":20}],
            "gpus":[{"Name":"NVIDIA GeForce RTX 3060 Laptop GPU","AdapterCompatibility":null}],
            "total_memory_bytes":17179869184,
            "chassis_types":[10],
            "has_battery":true,
            "disks":[{"FriendlyName":"Samsung SSD 980","MediaType":4,"BusType":17,"Size":1000204886016}]
        }"#;
        let raw: RawHardware = serde_json::from_str(json).expect("valid raw hardware json");
        let prof = classify(&raw);
        assert_eq!(prof.form_factor, FormFactor::Laptop);
        assert_eq!(prof.cpu.vendor, CpuVendor::Intel);
        assert!(prof.cpu.intel_hybrid);
        assert_eq!(prof.gpus[0].vendor, GpuVendor::Nvidia);
        assert_eq!(prof.disks[0].kind, DiskKind::Nvme);
    }

    #[test]
    fn laptop_intel_12700h_is_laptop_and_hybrid() {
        let raw = RawHardware {
            cpus: vec![cpu("12th Gen Intel(R) Core(TM) i7-12700H", "GenuineIntel", 14, 20)],
            chassis_types: vec![10],
            has_battery: true,
            ..Default::default()
        };
        let p = classify(&raw);
        assert_eq!(p.form_factor, FormFactor::Laptop);
        assert!(p.cpu.intel_hybrid);
    }

    #[test]
    fn core_ultra_9_285k_is_hybrid() {
        let raw = RawHardware {
            cpus: vec![cpu("Intel(R) Core(TM) Ultra 9 285K", "GenuineIntel", 24, 24)],
            chassis_types: vec![3],
            ..Default::default()
        };
        let p = classify(&raw);
        assert!(p.cpu.intel_hybrid);
    }

    #[test]
    fn i7_9700k_is_not_hybrid() {
        let raw = RawHardware {
            cpus: vec![cpu("Intel(R) Core(TM) i7-9700K CPU @ 3.60GHz", "GenuineIntel", 8, 8)],
            chassis_types: vec![3],
            ..Default::default()
        };
        let p = classify(&raw);
        assert!(!p.cpu.intel_hybrid);
    }

    #[test]
    fn ryzen_9_7950x3d_is_x3d_and_multi_ccd() {
        let raw = RawHardware {
            cpus: vec![cpu("AMD Ryzen 9 7950X3D 16-Core Processor", "AuthenticAMD", 16, 32)],
            chassis_types: vec![3],
            ..Default::default()
        };
        let p = classify(&raw);
        assert_eq!(p.cpu.vendor, CpuVendor::Amd);
        assert!(p.cpu.amd_x3d);
        assert!(p.cpu.amd_multi_ccd);
    }

    #[test]
    fn ryzen_7_7800x3d_is_x3d_and_single_ccd() {
        let raw = RawHardware {
            cpus: vec![cpu("AMD Ryzen 7 7800X3D 8-Core Processor", "AuthenticAMD", 8, 16)],
            chassis_types: vec![3],
            ..Default::default()
        };
        let p = classify(&raw);
        assert_eq!(p.cpu.vendor, CpuVendor::Amd);
        assert!(p.cpu.amd_x3d);
        assert!(!p.cpu.amd_multi_ccd);
    }

    #[test]
    fn desktop_chassis_with_ups_battery_is_still_desktop() {
        let raw = RawHardware {
            chassis_types: vec![3],
            has_battery: true,
            ..Default::default()
        };
        assert_eq!(classify(&raw).form_factor, FormFactor::Desktop);
    }

    #[test]
    fn empty_chassis_with_battery_falls_back_to_laptop() {
        let raw = RawHardware {
            chassis_types: vec![],
            has_battery: true,
            ..Default::default()
        };
        assert_eq!(classify(&raw).form_factor, FormFactor::Laptop);
    }

    #[test]
    fn gpu_vendors_map_correctly() {
        let raw = RawHardware {
            gpus: vec![
                RawGpu {
                    name: Some("NVIDIA GeForce RTX 4070".into()),
                    adapter_compatibility: None,
                },
                RawGpu {
                    name: Some("AMD Radeon RX 7800 XT".into()),
                    adapter_compatibility: None,
                },
                RawGpu {
                    name: Some("Intel(R) UHD Graphics".into()),
                    adapter_compatibility: None,
                },
            ],
            ..Default::default()
        };
        let p = classify(&raw);
        assert_eq!(p.gpus[0].vendor, GpuVendor::Nvidia);
        assert_eq!(p.gpus[1].vendor, GpuVendor::Amd);
        assert_eq!(p.gpus[2].vendor, GpuVendor::Intel);
    }

    #[test]
    fn disk_bus_type_17_is_nvme() {
        let raw = RawHardware {
            disks: vec![RawDisk {
                friendly_name: Some("WD_BLACK SN850X".into()),
                media_type: Some(4),
                bus_type: Some(17),
                size: Some(2_000_000_000_000),
            }],
            ..Default::default()
        };
        assert_eq!(classify(&raw).disks[0].kind, DiskKind::Nvme);
    }
}
