use serde::{Deserialize, Serialize};
use sysinfo::System;

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ResourceProfile {
    Efficiency,
    Balanced,
    Performance,
}

impl ResourceProfile {
    pub fn parse(value: &str) -> Self {
        match value {
            "performance" => Self::Performance,
            "balanced" => Self::Balanced,
            _ => Self::Efficiency,
        }
    }

    fn memory_fraction(self) -> f64 {
        match self {\n            Self::Efficiency => 0.60,\n            Self::Balanced => 0.70,\n            Self::Performance => 0.80,\n        }
    }

    fn cpu_fraction(self) -> f64 {
        match self {\n            Self::Efficiency => 0.50,\n            Self::Balanced => 0.75,\n            Self::Performance => 1.0,\n        }
    }

    fn label(self) -> &'static str {
        match self {\n            Self::Efficiency => "Efficiency",\n            Self::Balanced => "Balanced",\n            Self::Performance => "Performance",\n        }
    }
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResourceStatus {
    pub profile: String,
    pub recommended_profile: String,
    pub total_memory_bytes: u64,
    pub available_memory_bytes: u64,
    pub safe_memory_budget_bytes: u64,
    pub logical_processors: usize,
    pub suggested_cpu_threads: usize,
    pub cpu_limit_percent: u8,
    pub memory_limit_percent: u8,
    pub guidance: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkloadEstimate {
    pub workload: String,
    pub estimated_memory_bytes: u64,
    pub safe_memory_budget_bytes: u64,
    pub available_memory_bytes: u64,
    pub likely_to_fit: bool,
    pub assumptions: String,
    pub guidance: String,
}

fn recommended(total_memory: u64, logical_processors: usize) -> ResourceProfile {
    if total_memory < 8 * 1024_u64.pow(3) || logical_processors <= 2 {
        ResourceProfile::Efficiency
    } else if total_memory >= 24 * 1024_u64.pow(3) && logical_processors >= 8 {
        ResourceProfile::Performance
    } else {
        ResourceProfile::Balanced
    }
}

fn budget(total: u64, available: u64, profile: ResourceProfile) -> u64 {
    let by_total = (total as f64 * profile.memory_fraction()) as u64;
    let by_available = (available as f64 * 0.75) as u64;
    by_total.min(by_available)
}

pub fn inspect(profile_name: &str) -> ResourceStatus {
    let mut system = System::new();
    system.refresh_memory();
    system.refresh_cpu_all();
    let total = system.total_memory();
    let available = system.available_memory();
    let logical = system.cpus().len().max(1);
    let profile = ResourceProfile::parse(profile_name);
    let recommended = recommended(total, logical);
    let cpu_limit = (profile.cpu_fraction() * 100.0) as u8;
    let threads = ((logical as f64 * profile.cpu_fraction()).ceil() as usize).clamp(1, logical);
    ResourceStatus {
        profile: profile.label().to_owned(),
        recommended_profile: recommended.label().to_owned(),
        total_memory_bytes: total,
        available_memory_bytes: available,
        safe_memory_budget_bytes: budget(total, available, profile),
        logical_processors: logical,
        suggested_cpu_threads: threads,
        cpu_limit_percent: cpu_limit,
        memory_limit_percent: (profile.memory_fraction() * 100.0) as u8,
        guidance: "Limits are planning targets, not operating-system-enforced caps. Sia will not terminate other processes.".to_owned(),
    }
}

pub fn estimate(\n    profile_name: &str,\n    workload: &str,\n    model_size_gb: f64,\n) -> Result<WorkloadEstimate, String> {
    if !model_size_gb.is_finite() || model_size_gb <= 0.0 || model_size_gb > 4096.0 {
        return Err("Enter a model size greater than 0 and no more than 4096 GB.".to_owned());
    }
    let normalized = workload.to_ascii_lowercase();
    let (multiplier, overhead_gb, label, assumptions) = match normalized.as_str() {
        "training" => (4.5, 1.0, "Training", "Approximation: 4.5× model file size for weights, gradients, optimizer/runtime state, plus 1 GB for activations and application overhead. Actual needs vary substantially by architecture, sequence length, batch size, and optimizer."),
        "inference" => (1.35, 0.5, "Inference", "Approximation: 1.35× model file size for loaded weights and runtime overhead, plus 0.5 GB for application/context overhead. KV cache and context length can increase actual usage."),
        _ => return Err("Workload must be inference or training.".to_owned()),
    };
    let mut system = System::new();
    system.refresh_memory();
    let total = system.total_memory();
    let available = system.available_memory();
    let profile = ResourceProfile::parse(profile_name);
    let safe_budget = budget(total, available, profile);
    let estimated = ((model_size_gb * multiplier + overhead_gb) * 1024_f64.powi(3)) as u64;
    let fits = estimated <= safe_budget;
    let guidance = if fits {
        "The estimate is within the current conservative budget, but this is not a guarantee. Close other applications and retain checkpoints.".to_owned()
    } else {
        "The estimate exceeds the current safe budget. Choose a smaller/quantized model, reduce workload settings, or free memory before proceeding.".to_owned()
    };
    Ok(WorkloadEstimate {
        workload: label.to_owned(),
        estimated_memory_bytes: estimated,
        safe_memory_budget_bytes: safe_budget,
        available_memory_bytes: available,
        likely_to_fit: fits,
        assumptions: assumptions.to_owned(),
        guidance,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn profiles_have_increasing_resource_targets() {
        assert!(\n            ResourceProfile::Efficiency.memory_fraction()\n                < ResourceProfile::Balanced.memory_fraction()\n        );
        assert!(\n            ResourceProfile::Balanced.cpu_fraction() < ResourceProfile::Performance.cpu_fraction()\n        );
    }

    #[test]
    fn memory_budget_never_exceeds_total_or_available_reserve() {
        let result = budget(\n            16 * 1024_u64.pow(3),\n            4 * 1024_u64.pow(3),\n            ResourceProfile::Performance,\n        );
        assert!(result <= 16 * 1024_u64.pow(3));
        assert!(result <= 3 * 1024_u64.pow(3));
    }

    #[test]
    fn invalid_estimates_are_rejected() {
        assert!(estimate("balanced", "inference", 0.0).is_err());
        assert!(estimate("balanced", "unknown", 1.0).is_err());
    }
}
