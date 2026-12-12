//! Leitura de CPU, RAM, processos e temperatura. Só lê, nunca altera nada.

use serde::Serialize;
use crate::jogo::InfoDisco;
use std::time::Instant;
use sysinfo::{Components, DiskKind, Disks, ProcessRefreshKind, ProcessesToUpdate, RefreshKind, System, UpdateKind};

#[derive(Debug, Clone, Serialize)]
pub struct ProcInfo {
    pub pid: u32,
    pub nome: String,
    pub exe: Option<String>,
    /// % da CPU total (0–100), já dividido pelo número de núcleos.
    pub cpu_pct: f32,
    pub ram_mb: u64,
    /// Leitura + gravação em disco desde a última leitura, em MB/s.
    pub disco_mb_s: f32,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Metricas {
    pub cpu_pct: f32,
    pub ram_pct: f32,
    pub ram_livre_pct: f32,
    pub ram_usada_mb: u64,
    pub ram_total_mb: u64,
    pub processos: usize,
    pub temperatura_max_c: Option<f32>,
}

pub struct Medidor {
    sys: System,
    comps: Components,
    nucleos: f32,
    contador: u64,
    ultima: Instant,
    intervalo_s: f32,
}

impl Default for Medidor {
    fn default() -> Self {
        Self::novo()
    }
}

impl Medidor {
    pub fn novo() -> Self {
        let mut sys = System::new_with_specifics(RefreshKind::nothing());
        sys.refresh_cpu_usage();
        let nucleos = sys.cpus().len().max(1) as f32;
        Medidor { sys, comps: Components::new_with_refreshed_list(), nucleos, contador: 0, ultima: Instant::now(), intervalo_s: 1.0 }
    }

    /// Atualiza as leituras. Barato: só CPU, memória e lista de processos.
    pub fn atualizar(&mut self) {
        self.sys.refresh_cpu_usage();
        self.sys.refresh_memory();
        self.sys.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing().with_cpu().with_memory().with_disk_usage().with_exe(UpdateKind::OnlyIfNotSet),
        );
        let agora = Instant::now();
        self.intervalo_s = agora.duration_since(self.ultima).as_secs_f32().max(0.1);
        self.ultima = agora;
        // Sensores de temperatura são mais caros: a cada 5 leituras.
        if self.contador.is_multiple_of(5) {
            self.comps.refresh(true);
        }
        self.contador += 1;
    }

    pub fn metricas(&self) -> Metricas {
        let total = self.sys.total_memory().max(1);
        let disponivel = self.sys.available_memory();
        let usada = total.saturating_sub(disponivel);
        let temperatura_max_c = self
            .comps
            .iter()
            .filter_map(|c| c.temperature())
            .filter(|t| t.is_finite() && *t > 0.0)
            .fold(None, |m: Option<f32>, t| Some(m.map_or(t, |x| x.max(t))));
        Metricas {
            cpu_pct: self.sys.global_cpu_usage(),
            ram_pct: usada as f32 * 100.0 / total as f32,
            ram_livre_pct: disponivel as f32 * 100.0 / total as f32,
            ram_usada_mb: usada / 1_048_576,
            ram_total_mb: total / 1_048_576,
            processos: self.sys.processes().len(),
            temperatura_max_c,
        }
    }

    pub fn processos(&self) -> Vec<ProcInfo> {
        self.sys
            .processes()
            .iter()
            .map(|(pid, p)| ProcInfo {
                pid: pid.as_u32(),
                nome: p.name().to_string_lossy().to_string(),
                exe: p.exe().map(|e| e.to_string_lossy().to_string()),
                cpu_pct: p.cpu_usage() / self.nucleos,
                ram_mb: p.memory() / 1_048_576,
                disco_mb_s: {
                    let d = p.disk_usage();
                    (d.read_bytes + d.written_bytes) as f32 / 1_048_576.0 / self.intervalo_s
                },
            })
            .collect()
    }
}

/// Discos do PC, com tipo (SSD/HD) e espaço. Lido na hora, só quando a análise pede.
pub fn discos() -> Vec<InfoDisco> {
    Disks::new_with_refreshed_list()
        .iter()
        .map(|d| InfoDisco {
            ponto: d.mount_point().to_string_lossy().to_string(),
            ssd: match d.kind() {
                DiskKind::SSD => Some(true),
                DiskKind::HDD => Some(false),
                _ => None,
            },
            livre_mb: d.available_space() / 1_048_576,
            total_mb: d.total_space() / 1_048_576,
        })
        .collect()
}
