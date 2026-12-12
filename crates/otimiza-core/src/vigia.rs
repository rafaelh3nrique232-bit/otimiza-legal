//! Vigia: durante a partida, compara as leituras com os limites e, conforme o
//! modo escolhido pelo usuário para cada regra, corrige sozinho ou só avisa.
//! Ele olha o PC "por fora": nunca toca no processo do jogo.

use crate::config::{Config, ModoRegra};
use crate::detector::JogoDetectado;
use crate::diario::Diario;
use crate::medidor::{Metricas, ProcInfo};
use crate::motor::{self, Acao};
use crate::sistema::{Prioridade, Sistema};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Nivel {
    Info,
    Aviso,
    Corrigido,
}

#[derive(Debug, Clone, Serialize)]
pub struct Evento {
    pub hora: String,
    pub regra: String,
    pub nivel: Nivel,
    pub mensagem: String,
}

fn agora() -> String {
    chrono::Local::now().format("%H:%M:%S").to_string()
}

fn ev(regra: &str, nivel: Nivel, mensagem: String) -> Evento {
    Evento { hora: agora(), regra: regra.into(), nivel, mensagem }
}

const IGNORAR: &[&str] = &["system idle process", "idle", "memory compression"];

#[derive(Debug, Default)]
pub struct Vigia {
    segundos_acima: HashMap<u32, u32>,
    segundos_disco: HashMap<u32, u32>,
    tratados_disco: HashSet<u32>,
    tratados: HashSet<u32>,
    ultimo: HashMap<String, u64>,
    relogio: u64,
    /// Plano que o motor aplicou; se mudar no meio do jogo, a regra "plano_alterado" age.
    pub plano_esperado: Option<String>,
}

impl Vigia {
    pub fn novo(plano_esperado: Option<String>) -> Self {
        Vigia { plano_esperado, ..Default::default() }
    }

    /// Evita repetir o mesmo aviso sem parar.
    fn pode(&mut self, chave: &str, intervalo_s: u64) -> bool {
        match self.ultimo.get(chave) {
            Some(t) if self.relogio < t + intervalo_s => false,
            _ => {
                self.ultimo.insert(chave.to_string(), self.relogio);
                true
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn avaliar(
        &mut self,
        intervalo_s: u32,
        met: &Metricas,
        procs: &[ProcInfo],
        jogo: Option<&JogoDetectado>,
        cfg: &Config,
        sis: &mut dyn Sistema,
        diario: &mut Diario,
    ) -> Vec<Evento> {
        self.relogio += intervalo_s as u64;
        let mut eventos = Vec::new();
        let lim = &cfg.limites;
        let pid_jogo = jogo.map(|j| j.pid);
        let meu_pid = std::process::id();

        // --- App pesando em segundo plano ---
        let modo = cfg.modo("app_pesado");
        if modo != ModoRegra::Desligado {
            let mut vistos = HashSet::new();
            for p in procs {
                if Some(p.pid) == pid_jogo
                    || p.pid == meu_pid
                    || p.pid == 0
                    || cfg.protegido(&p.nome)
                    || IGNORAR.contains(&p.nome.to_lowercase().as_str())
                {
                    continue;
                }
                if p.cpu_pct <= lim.cpu_app_pct {
                    continue;
                }
                vistos.insert(p.pid);
                let s = self.segundos_acima.entry(p.pid).or_insert(0);
                *s += intervalo_s;
                if *s < lim.cpu_app_segundos || self.tratados.contains(&p.pid) {
                    continue;
                }
                self.tratados.insert(p.pid);
                let base = format!("{} usou {:.0}% da CPU por {}s", p.nome, p.cpu_pct, lim.cpu_app_segundos);
                if modo == ModoRegra::Corrigir {
                    let acao = Acao::Prioridade { pid: p.pid, processo: p.nome.clone(), nova: Prioridade::AbaixoDoNormal };
                    match motor::executar(&acao, sis) {
                        Ok(Some(m)) => {
                            diario.registrar(m);
                            eventos.push(ev("app_pesado", Nivel::Corrigido, format!("{base} — prioridade reduzida até o fim da partida")));
                        }
                        Ok(None) => eventos.push(ev("app_pesado", Nivel::Info, format!("{base}, mas já estava em prioridade baixa"))),
                        Err(e) => eventos.push(ev("app_pesado", Nivel::Aviso, format!("{base}; não foi possível mudar ({e})"))),
                    }
                } else {
                    eventos.push(ev("app_pesado", Nivel::Aviso, format!("{base}. Considere fechar.")));
                }
            }
            self.segundos_acima.retain(|pid, _| vistos.contains(pid));
        }

        // --- Disco disputado (atrasa o carregamento de texturas) ---
        let modo = cfg.modo("disco_disputado");
        if modo != ModoRegra::Desligado {
            let mut vistos = HashSet::new();
            for p in procs {
                if Some(p.pid) == pid_jogo || p.pid == meu_pid || p.pid == 0 || p.disco_mb_s <= lim.disco_mb_s {
                    continue;
                }
                vistos.insert(p.pid);
                let s = self.segundos_disco.entry(p.pid).or_insert(0);
                *s += intervalo_s;
                if *s < lim.disco_segundos || self.tratados_disco.contains(&p.pid) {
                    continue;
                }
                self.tratados_disco.insert(p.pid);
                let base = format!("{} está usando {:.0} MB/s do disco há {}s, disputando com o jogo", p.nome, p.disco_mb_s, lim.disco_segundos);
                if cfg.protegido(&p.nome) {
                    let extra = if p.nome.eq_ignore_ascii_case("msmpeng.exe") {
                        " (é o antivírus verificando arquivos; costuma passar sozinho)"
                    } else {
                        " (programa protegido: o app não mexe nele)"
                    };
                    eventos.push(ev("disco_disputado", Nivel::Aviso, format!("{base}{extra}.")));
                } else if modo == ModoRegra::Corrigir {
                    let acao = Acao::Prioridade { pid: p.pid, processo: p.nome.clone(), nova: Prioridade::Ociosa };
                    match motor::executar(&acao, sis) {
                        Ok(Some(m)) => {
                            diario.registrar(m);
                            eventos.push(ev("disco_disputado", Nivel::Corrigido, format!("{base} — prioridade baixada até o fim da partida.")));
                        }
                        Ok(None) => eventos.push(ev("disco_disputado", Nivel::Aviso, format!("{base}. Já estava em prioridade baixa; considere fechar."))),
                        Err(e) => eventos.push(ev("disco_disputado", Nivel::Aviso, format!("{base}; não foi possível mudar ({e})."))),
                    }
                } else {
                    eventos.push(ev("disco_disputado", Nivel::Aviso, format!("{base}. Considere fechar.")));
                }
            }
            self.segundos_disco.retain(|pid, _| vistos.contains(pid));
        }

        // --- RAM quase cheia ---
        let modo = cfg.modo("ram_cheia");
        if modo != ModoRegra::Desligado && met.ram_pct > lim.ram_pct && self.pode("ram_cheia", 120) {
            let maior = procs
                .iter()
                .filter(|p| Some(p.pid) != pid_jogo)
                .max_by_key(|p| p.ram_mb)
                .map(|p| format!(" Quem mais ocupa: {} ({} MB).", p.nome, p.ram_mb))
                .unwrap_or_default();
            let base = format!("RAM em {:.0}%.{maior}", met.ram_pct);
            if modo == ModoRegra::Corrigir && sis.admin() {
                match sis.limpar_memoria_espera() {
                    Ok(()) => eventos.push(ev("ram_cheia", Nivel::Corrigido, format!("{base} Memória em espera esvaziada."))),
                    Err(e) => eventos.push(ev("ram_cheia", Nivel::Aviso, format!("{base} Não deu para esvaziar: {e}"))),
                }
            } else if modo == ModoRegra::Corrigir {
                eventos.push(ev("ram_cheia", Nivel::Aviso, format!("{base} Abra como administrador para o app poder corrigir.")));
            } else {
                eventos.push(ev("ram_cheia", Nivel::Aviso, base));
            }
        }

        // --- Plano de energia trocado por outro programa ---
        let modo = cfg.modo("plano_alterado");
        if modo != ModoRegra::Desligado {
            if let Some(esperado) = self.plano_esperado.clone() {
                if let Ok(atual) = sis.plano_ativo() {
                    if !atual.eq_ignore_ascii_case(&esperado) && self.pode("plano_alterado", 30) {
                        if modo == ModoRegra::Corrigir {
                            match sis.definir_plano(&esperado) {
                                Ok(()) => eventos.push(ev("plano_alterado", Nivel::Corrigido, "O plano de energia foi trocado por outro programa — Alto desempenho reaplicado.".into())),
                                Err(e) => eventos.push(ev("plano_alterado", Nivel::Aviso, format!("O plano de energia foi trocado e não deu para reaplicar: {e}"))),
                            }
                        } else {
                            eventos.push(ev("plano_alterado", Nivel::Aviso, "O plano de energia foi trocado por outro programa.".into()));
                        }
                    }
                }
            }
        }

        // --- Notebook na bateria ---
        if cfg.modo("bateria") != ModoRegra::Desligado && sis.na_tomada() == Some(false) && self.pode("bateria", 300) {
            eventos.push(ev("bateria", Nivel::Aviso, "Notebook na bateria: o Windows limita o desempenho. Ligue na tomada para jogar melhor.".into()));
        }

        // --- Temperatura ---
        if cfg.modo("temperatura") != ModoRegra::Desligado {
            if let Some(t) = met.temperatura_max_c {
                if t > lim.temperatura_c && self.pode("temperatura", 180) {
                    eventos.push(ev("temperatura", Nivel::Aviso, format!("Temperatura chegou a {t:.0} °C. Limitar o FPS e checar a ventilação ajuda.")));
                }
            }
        }

        eventos
    }
}
