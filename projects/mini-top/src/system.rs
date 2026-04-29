//! 用 `sysinfo` 抓取实时数据。
//!
//! sysinfo 的所有 refresh_* 都是阻塞 syscall，
//! 在第 15 章里我们把这一块放到独立 OS 线程，避免阻塞 tokio worker。

use std::time::Instant;

use sysinfo::{ProcessesToUpdate, System};

#[derive(Debug, Clone)]
pub struct ProcInfo {
    pub pid: u32,
    pub user: String,
    pub cpu: f32,
    pub mem: u64,
    pub mem_percent: f32,
    pub command: String,
}

#[derive(Debug, Clone)]
pub struct Sample {
    pub cpu_global: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    pub processes: Vec<ProcInfo>,
    #[allow(dead_code)]
    pub captured_at: Instant,
}

pub struct Sampler {
    sys: System,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sys = System::new_all();
        sys.refresh_all();
        Self { sys }
    }

    pub fn sample(&mut self) -> Sample {
        self.sys.refresh_cpu_all();
        self.sys.refresh_memory();
        self.sys.refresh_processes(ProcessesToUpdate::All, true);

        let cpu_global = self.sys.global_cpu_usage();
        let mem_total = self.sys.total_memory();
        let mem_used = self.sys.used_memory();

        let mut procs: Vec<ProcInfo> = self
            .sys
            .processes()
            .iter()
            .map(|(pid, p)| {
                let mem = p.memory();
                let mem_percent = if mem_total > 0 {
                    mem as f32 / mem_total as f32 * 100.0
                } else {
                    0.0
                };
                ProcInfo {
                    pid: pid.as_u32(),
                    user: p
                        .user_id()
                        .map(|u| u.to_string())
                        .unwrap_or_else(|| "-".to_string()),
                    cpu: p.cpu_usage(),
                    mem,
                    mem_percent,
                    command: p.name().to_string_lossy().to_string(),
                }
            })
            .collect();

        // 默认按 CPU 倒序
        procs.sort_by(|a, b| {
            b.cpu
                .partial_cmp(&a.cpu)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        Sample {
            cpu_global,
            mem_total,
            mem_used,
            processes: procs,
            captured_at: Instant::now(),
        }
    }
}
