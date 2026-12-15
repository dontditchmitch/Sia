use serde::Serialize;
use sysinfo::{Disks, System};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiskSnapshot {
    pub name: String,
    pub mount_point: String,
    pub total_bytes: u64,
    pub available_bytes: u64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CpuFeatures {
    pub sse2: Option<bool>,
    pub avx: Option<bool>,
    pub avx2: Option<bool>,
    pub avx512f: Option<bool>,
    pub neon: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SystemSnapshot {
    pub operating_system: String,
    pub os_version: Option<String>,
    pub kernel_version: Option<String>,
    pub architecture: String,
    pub cpu_name: String,
    pub cpu_vendor: String,
    pub logical_processors: usize,
    pub physical_cores: Option<usize>,
    pub cpu_features: CpuFeatures,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub used_memory_bytes: u64,
    pub disks: Vec<DiskSnapshot>,
    pub gpu_status: String,
    pub gpu_note: String,
}

fn detect_cpu_features() -> CpuFeatures {
    #[cfg(target_arch = "x86_64")]
    {
        CpuFeatures {
            sse2: Some(std::is_x86_feature_detected!("sse2")),
            avx: Some(std::is_x86_feature_detected!("avx")),
            avx2: Some(std::is_x86_feature_detected!("avx2")),
            avx512f: Some(std::is_x86_feature_detected!("avx512f")),
            neon: None,
        }
    }
    #[cfg(target_arch = "x86")]
    {
        CpuFeatures {
            sse2: Some(std::is_x86_feature_detected!("sse2")),
            avx: Some(std::is_x86_feature_detected!("avx")),
            avx2: Some(std::is_x86_feature_detected!("avx2")),
            avx512f: Some(std::is_x86_feature_detected!("avx512f")),
            neon: None,
        }
    }
    #[cfg(target_arch = "aarch64")]
    {
        CpuFeatures {
            sse2: None,
            avx: None,
            avx2: None,
            avx512f: None,
            neon: Some(std::arch::is_aarch64_feature_detected!("neon")),
        }
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")))]
    {
        CpuFeatures {
            sse2: None,
            avx: None,
            avx2: None,
            avx512f: None,
            neon: None,
        }
    }
}

/// Collects a point-in-time snapshot. Memory and disk values are reported in bytes.
pub fn inspect() -> SystemSnapshot {
    let mut system = System::new_all();
    system.refresh_all();

    let cpus = system.cpus();
    let first_cpu = cpus.first();
    let cpu_name = first_cpu
        .map(|cpu| cpu.brand().trim().to_owned())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "Unknown CPU".to_owned());
    let cpu_vendor = first_cpu
        .map(|cpu| cpu.vendor_id().trim().to_owned())
        .filter(|vendor| !vendor.is_empty())
        .unwrap_or_else(|| "Unknown".to_owned());

    let disks = Disks::new_with_refreshed_list()
        .iter()
        .map(|disk| DiskSnapshot {
            name: disk.name().to_string_lossy().into_owned(),
            mount_point: disk.mount_point().to_string_lossy().into_owned(),
            total_bytes: disk.total_space(),
            available_bytes: disk.available_space(),
        })
        .collect();

    SystemSnapshot {
        operating_system: System::name().unwrap_or_else(|| std::env::consts::OS.to_owned()),
        os_version: System::os_version(),
        kernel_version: System::kernel_version(),
        architecture: std::env::consts::ARCH.to_owned(),
        cpu_name,
        cpu_vendor,
        logical_processors: cpus.len(),
        physical_cores: system.physical_core_count(),
        cpu_features: detect_cpu_features(),
        total_memory_bytes: system.total_memory(),
        available_memory_bytes: system.available_memory(),
        used_memory_bytes: system.used_memory(),
        disks,
        gpu_status: "not_detected".to_owned(),
        gpu_note:
            "GPU enumeration is not implemented in this release. No GPU capability is assumed."
                .to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshot_reports_host_and_memory_without_panicking() {
        let snapshot = inspect();
        assert!(!snapshot.operating_system.is_empty());
        assert!(!snapshot.architecture.is_empty());
        assert!(snapshot.logical_processors > 0);
        assert!(snapshot.total_memory_bytes > 0);
        assert!(snapshot.available_memory_bytes <= snapshot.total_memory_bytes);
    }

    #[test]
    fn unsupported_cpu_features_are_explicitly_unknown() {
        let features = detect_cpu_features();
        #[cfg(not(any(target_arch = "x86_64", target_arch = "x86", target_arch = "aarch64")))]
        assert!(features.sse2.is_none() && features.neon.is_none());
        #[cfg(target_arch = "aarch64")]
        assert!(features.avx.is_none());
        #[cfg(any(target_arch = "x86_64", target_arch = "x86"))]
        assert!(features.neon.is_none());
    }
}
