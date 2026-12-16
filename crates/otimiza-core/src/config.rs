//! Configuração do usuário, salva em TOML (arquivo de texto que dá para ler e editar).

use crate::catalogo::{self, PRESETS, REGRAS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ModoRegra {
    Corrigir,
    Avisar,
    Desligado,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limites {
    /// % da CPU total que um app em segundo plano pode usar...
    pub cpu_app_pct: f32,
    /// ...por quantos segundos seguidos antes do vigia agir.
    pub cpu_app_segundos: u32,
    pub ram_pct: f32,
    pub temperatura_c: f32,
    /// A otimização "memória em espera" só age com RAM livre abaixo disso.
    pub ram_livre_min_pct: f32,
    /// MB/s de disco que outro programa pode usar durante o jogo...
    pub disco_mb_s: f32,
    /// ...por quantos segundos seguidos antes do vigia agir.
    pub disco_segundos: u32,
}

impl Default for Limites {
    fn default() -> Self {
        Limites {
            cpu_app_pct: 10.0,
            cpu_app_segundos: 15,
            ram_pct: 90.0,
            temperatura_c: 90.0,
            ram_livre_min_pct: 15.0,
            disco_mb_s: 40.0,
            disco_segundos: 10,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Jogo {
    pub nome: String,
    /// Nome do executável, ex.: "cs2.exe". Comparação sem diferenciar maiúsculas.
    pub exe: String,
    /// Perfil próprio deste jogo; vazio = usa o perfil geral.
    #[serde(default)]
    pub perfil: String,
    /// Caminho completo do .exe (aprendido quando o jogo abre, ou escolhido pelo usuário).
    #[serde(default)]
    pub caminho: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Id de um preset, ou "personalizado".
    pub perfil: String,
    /// Liga/desliga de cada otimização (vale quando perfil = "personalizado").
    pub otimizacoes: BTreeMap<String, bool>,
    pub vigia: BTreeMap<String, ModoRegra>,
    pub limites: Limites,
    /// Aplica sozinho quando um jogo da lista abre e reverte quando fecha.
    pub automatico: bool,
    pub jogos: Vec<Jogo>,
    /// Apps que podem ter a prioridade reduzida durante o jogo.
    pub apps_segundo_plano: Vec<String>,
    /// Processos que nunca são tocados, por nenhum módulo nem pelo vigia.
    pub protegidos: Vec<String>,
    /// Apps que podem ser congelados durante o jogo (modo Turbo). Começa vazio: o usuário escolhe.
    pub apps_congelar: Vec<String>,
}

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// Processos que ficam protegidos sempre, mesmo que o usuário apague da lista.
pub const PROTEGIDOS_FIXOS: &[&str] = &[
    // Anti-cheats: nunca mexer.
    "vgc.exe", "vgtray.exe", "easyanticheat.exe", "easyanticheat_eos.exe", "beservice.exe",
    "beservice_x64.exe", "faceit.exe", "faceitservice.exe", "gameguard.exe", "ricochet.exe",
    // Sistema e segurança.
    "system", "registry", "smss.exe", "csrss.exe", "wininit.exe", "winlogon.exe", "services.exe",
    "lsass.exe", "svchost.exe", "dwm.exe", "explorer.exe", "msmpeng.exe", "nissrv.exe",
    "securityhealthservice.exe", "audiodg.exe", "fontdrvhost.exe",
    // O próprio app.
    "otimiza-legal.exe",
];

impl Default for Config {
    fn default() -> Self {
        let mut c = Config {
            perfil: "equilibrado".into(),
            otimizacoes: BTreeMap::new(),
            vigia: REGRAS
                .iter()
                .map(|r| {
                    let m = if r.padrao == "corrigir" { ModoRegra::Corrigir } else { ModoRegra::Avisar };
                    (r.id.to_string(), m)
                })
                .collect(),
            limites: Limites::default(),
            automatico: true,
            jogos: vec![
                jogo("Counter-Strike 2", "cs2.exe"),
                jogo("Valorant", "VALORANT-Win64-Shipping.exe"),
                jogo("Fortnite", "FortniteClient-Win64-Shipping.exe"),
                jogo("League of Legends", "League of Legends.exe"),
                jogo("Apex Legends", "r5apex.exe"),
                jogo("GTA V", "GTA5.exe"),
                jogo("Roblox", "RobloxPlayerBeta.exe"),
                jogo("Minecraft (Bedrock)", "Minecraft.Windows.exe"),
                jogo("Elden Ring", "eldenring.exe"),
                jogo("Rocket League", "RocketLeague.exe"),
            ],
            apps_segundo_plano: s(&[
                "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe",
                "OneDrive.exe", "Dropbox.exe", "GoogleDriveFS.exe", "ms-teams.exe", "Teams.exe",
                "EpicGamesLauncher.exe", "EADesktop.exe", "Battle.net.exe",
            ]),
            protegidos: s(&["Discord.exe", "obs64.exe", "Spotify.exe", "steam.exe", "steamwebhelper.exe"]),
            apps_congelar: Vec::new(),
        };
        c.aplicar_preset("equilibrado");
        c
    }
}

fn jogo(nome: &str, exe: &str) -> Jogo {
    Jogo { nome: nome.into(), exe: exe.into(), perfil: String::new(), caminho: String::new() }
}

impl Config {
    pub fn carregar(caminho: &Path) -> Config {
        match std::fs::read_to_string(caminho) {
            Ok(txt) => toml::from_str::<Config>(&txt).map(|c| c.normalizada()).unwrap_or_default(),
            Err(_) => Config::default(),
        }
    }

    pub fn salvar(&self, caminho: &Path) -> Result<(), String> {
        if let Some(p) = caminho.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let txt = toml::to_string_pretty(self).map_err(|e| e.to_string())?;
        let tmp = caminho.with_extension("toml.tmp");
        std::fs::write(&tmp, txt).map_err(|e| e.to_string())?;
        std::fs::rename(&tmp, caminho).map_err(|e| e.to_string())
    }

    /// Garante que toda otimização e regra do catálogo tenha um valor.
    pub fn normalizada(mut self) -> Config {
        for o in catalogo::OTIMIZACOES {
            self.otimizacoes.entry(o.id.to_string()).or_insert(false);
        }
        for r in REGRAS {
            self.vigia.entry(r.id.to_string()).or_insert(ModoRegra::Avisar);
            if !r.pode_corrigir && self.vigia[r.id] == ModoRegra::Corrigir {
                self.vigia.insert(r.id.to_string(), ModoRegra::Avisar);
            }
        }
        if self.perfil != "personalizado" {
            if catalogo::preset(&self.perfil).is_none() {
                self.perfil = "personalizado".into();
            } else {
                let p = self.perfil.clone();
                self.aplicar_preset(&p);
            }
        }
        self
    }

    pub fn aplicar_preset(&mut self, id: &str) {
        if let Some(p) = catalogo::preset(id) {
            for o in catalogo::OTIMIZACOES {
                self.otimizacoes.insert(o.id.to_string(), p.otimizacoes.contains(&o.id));
            }
            self.perfil = id.to_string();
        }
    }

    /// Otimizações ligadas para um jogo, respeitando o perfil próprio dele, se houver.
    pub fn ligadas_para(&self, jogo: Option<&Jogo>) -> Vec<&'static str> {
        if let Some(p) = jogo.and_then(|j| catalogo::preset(&j.perfil)) {
            return p.otimizacoes.to_vec();
        }
        catalogo::OTIMIZACOES
            .iter()
            .filter(|o| o.disponivel && self.otimizacoes.get(o.id).copied().unwrap_or(false))
            .map(|o| o.id)
            .collect()
    }

    pub fn protegido(&self, nome_exe: &str) -> bool {
        let n = nome_exe.to_lowercase();
        PROTEGIDOS_FIXOS.contains(&n.as_str()) || self.protegidos.iter().any(|p| p.to_lowercase() == n)
    }

    pub fn modo(&self, regra: &str) -> ModoRegra {
        self.vigia.get(regra).copied().unwrap_or(ModoRegra::Desligado)
    }

    /// Qual preset bate exatamente com as otimizações ligadas (para mostrar na interface).
    pub fn preset_equivalente(&self) -> Option<&'static str> {
        PRESETS.iter().find(|p| {
            catalogo::OTIMIZACOES.iter().all(|o| {
                p.otimizacoes.contains(&o.id) == self.otimizacoes.get(o.id).copied().unwrap_or(false)
            })
        }).map(|p| p.id)
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ida_e_volta_em_toml() {
        let mut c = Config::default();
        c.otimizacoes.insert("rede_nagle".into(), true);
        c.perfil = "personalizado".into();
        let txt = toml::to_string_pretty(&c).unwrap();
        let lido: Config = toml::from_str::<Config>(&txt).unwrap().normalizada();
        assert_eq!(c, lido);
    }

    #[test]
    fn arquivo_antigo_ou_incompleto_nao_quebra() {
        let c: Config = toml::from_str::<Config>("automatico = false").unwrap().normalizada();
        assert!(!c.automatico);
        assert_eq!(c.otimizacoes.len(), catalogo::OTIMIZACOES.len());
    }

    #[test]
    fn anticheat_sempre_protegido() {
        let mut c = Config::default();
        c.protegidos.clear();
        assert!(c.protegido("VGC.exe"));
        assert!(c.protegido("EasyAntiCheat.exe"));
        assert!(!c.protegido("chrome.exe"));
    }

    #[test]
    fn perfil_por_jogo_tem_prioridade() {
        let c = Config::default();
        let j = Jogo { nome: "X".into(), exe: "x.exe".into(), perfil: "leve".into(), caminho: String::new() };
        assert_eq!(c.ligadas_para(Some(&j)), catalogo::preset("leve").unwrap().otimizacoes.to_vec());
    }
}
