//! Detecta se algum jogo da lista está aberto, olhando só o nome do processo.

use crate::config::Jogo;
use crate::medidor::ProcInfo;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct JogoDetectado {
    pub nome: String,
    pub exe: String,
    pub pid: u32,
    pub caminho: Option<String>,
    pub perfil: String,
}

pub fn detectar(processos: &[ProcInfo], jogos: &[Jogo]) -> Option<JogoDetectado> {
    // Se houver mais de um, fica com o que mais usa CPU (o que está em primeiro plano, na prática).
    processos
        .iter()
        .filter_map(|p| {
            let n = p.nome.to_lowercase();
            jogos.iter().find(|j| j.exe.to_lowercase() == n).map(|j| (p, j))
        })
        .max_by(|a, b| a.0.cpu_pct.total_cmp(&b.0.cpu_pct))
        .map(|(p, j)| JogoDetectado {
            nome: j.nome.clone(),
            exe: j.exe.clone(),
            pid: p.pid,
            caminho: p.exe.clone(),
            perfil: j.perfil.clone(),
        })
}

#[cfg(test)]
mod testes {
    use super::*;

    fn p(pid: u32, nome: &str, cpu: f32) -> ProcInfo {
        ProcInfo { pid, nome: nome.into(), exe: Some(format!("C:\\Jogos\\{nome}")), cpu_pct: cpu, ram_mb: 100, disco_mb_s: 0.0 }
    }

    #[test]
    fn acha_jogo_sem_diferenciar_maiusculas() {
        let jogos = vec![Jogo { nome: "CS2".into(), exe: "cs2.exe".into(), perfil: String::new(), caminho: String::new() }];
        let procs = vec![p(1, "chrome.exe", 5.0), p(2, "CS2.EXE", 30.0)];
        let j = detectar(&procs, &jogos).unwrap();
        assert_eq!(j.pid, 2);
        assert_eq!(j.caminho.as_deref(), Some("C:\\Jogos\\CS2.EXE"));
        assert!(detectar(&procs[..1], &jogos).is_none());
    }
}
