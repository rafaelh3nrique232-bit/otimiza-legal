//! Relatórios de partida: cada modo jogo vira uma sessão gravada em disco
//! (JSON para o app, CSV para abrir no Excel), e duas sessões podem ser
//! comparadas — uma de referência (sem otimizar) contra uma otimizada.
//! É assim que se descobre, com números, se as otimizações funcionam.

use crate::fps::Estatisticas;
use crate::medidor::Metricas;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Tipo {
    /// Com as otimizações do perfil aplicadas.
    Otimizada,
    /// Só medindo, sem mudar nada no PC (base de comparação).
    Referencia,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EstatFps {
    pub quadros: usize,
    pub fps_medio: f32,
    pub fps_1_low: f32,
    pub frametime_p99_ms: f32,
    pub travadas: usize,
    pub gpu_ocupada_pct: Option<f32>,
    pub gargalo: String,
}

impl From<&Estatisticas> for EstatFps {
    fn from(e: &Estatisticas) -> Self {
        EstatFps {
            quadros: e.quadros,
            fps_medio: e.fps_medio,
            fps_1_low: e.fps_1_low,
            frametime_p99_ms: e.frametime_p99_ms,
            travadas: e.travadas,
            gpu_ocupada_pct: e.gpu_ocupada_pct,
            gargalo: e.gargalo.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Amostra {
    /// Segundos desde o início da sessão.
    pub t: u32,
    pub cpu: f32,
    pub ram: f32,
    pub fps: Option<f32>,
    pub fps_1_low: Option<f32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sessao {
    pub id: String,
    pub jogo: String,
    pub tipo: Tipo,
    pub perfil: String,
    pub otimizacoes: Vec<String>,
    pub inicio: String,
    pub duracao_s: u32,
    pub fps: Option<EstatFps>,
    pub cpu_medio: f32,
    pub ram_medio: f32,
    pub temp_max: Option<f32>,
    pub eventos: Vec<String>,
    pub amostras: Vec<Amostra>,
}

/// Linha da lista de sessões (sem as amostras, para carregar rápido).
#[derive(Debug, Clone, Serialize)]
pub struct ResumoSessao {
    pub id: String,
    pub jogo: String,
    pub tipo: Tipo,
    pub perfil: String,
    pub inicio: String,
    pub duracao_s: u32,
    pub fps_medio: Option<f32>,
    pub fps_1_low: Option<f32>,
    pub travadas_min: Option<f32>,
    pub cpu_medio: f32,
}

impl Sessao {
    pub fn resumo(&self) -> ResumoSessao {
        ResumoSessao {
            id: self.id.clone(),
            jogo: self.jogo.clone(),
            tipo: self.tipo,
            perfil: self.perfil.clone(),
            inicio: self.inicio.clone(),
            duracao_s: self.duracao_s,
            fps_medio: self.fps.as_ref().map(|f| f.fps_medio),
            fps_1_low: self.fps.as_ref().map(|f| f.fps_1_low),
            travadas_min: self.travadas_por_minuto(),
            cpu_medio: self.cpu_medio,
        }
    }

    pub fn travadas_por_minuto(&self) -> Option<f32> {
        let f = self.fps.as_ref()?;
        let min = (self.duracao_s as f32 / 60.0).max(1.0 / 60.0);
        Some(f.travadas as f32 / min)
    }

    pub fn csv(&self) -> String {
        let mut s = String::from("segundos;cpu_pct;ram_pct;fps;fps_1_low\n");
        let f = |v: Option<f32>| v.map(|x| format!("{x:.1}").replace('.', ",")).unwrap_or_default();
        for a in &self.amostras {
            s.push_str(&format!(
                "{};{};{};{};{}\n",
                a.t,
                format!("{:.1}", a.cpu).replace('.', ","),
                format!("{:.1}", a.ram).replace('.', ","),
                f(a.fps),
                f(a.fps_1_low)
            ));
        }
        s
    }
}

/// Monta a sessão enquanto o jogo roda.
#[derive(Debug)]
pub struct Gravador {
    s: Sessao,
    cpu: f64,
    ram: f64,
    n: u32,
}

/// Uma amostra a cada 2 s; acima de ~2 h, guarda uma a cada 2 amostras para o arquivo não crescer demais.
const MAX_AMOSTRAS: usize = 3600;

impl Gravador {
    pub fn novo(jogo: &str, tipo: Tipo, perfil: &str, otimizacoes: Vec<String>) -> Self {
        let agora = chrono::Local::now();
        Gravador {
            s: Sessao {
                id: agora.format("%Y%m%d-%H%M%S").to_string(),
                jogo: jogo.to_string(),
                tipo,
                perfil: perfil.to_string(),
                otimizacoes,
                inicio: agora.format("%d/%m/%Y %H:%M").to_string(),
                duracao_s: 0,
                fps: None,
                cpu_medio: 0.0,
                ram_medio: 0.0,
                temp_max: None,
                eventos: vec![],
                amostras: vec![],
            },
            cpu: 0.0,
            ram: 0.0,
            n: 0,
        }
    }

    pub fn tipo(&self) -> Tipo {
        self.s.tipo
    }

    pub fn amostra(&mut self, t: u32, met: &Metricas, fps: Option<&Estatisticas>) {
        self.cpu += met.cpu_pct as f64;
        self.ram += met.ram_pct as f64;
        self.n += 1;
        self.s.duracao_s = t;
        if let Some(tc) = met.temperatura_max_c {
            self.s.temp_max = Some(self.s.temp_max.map_or(tc, |m| m.max(tc)));
        }
        let fps = fps.filter(|e| e.quadros > 0);
        if self.s.amostras.len() >= MAX_AMOSTRAS {
            // Afina pela metade e segue gravando.
            let mut i = 0;
            self.s.amostras.retain(|_| {
                i += 1;
                i % 2 == 0
            });
        }
        self.s.amostras.push(Amostra {
            t,
            cpu: met.cpu_pct,
            ram: met.ram_pct,
            fps: fps.map(|e| e.fps_medio),
            fps_1_low: fps.map(|e| e.fps_1_low),
        });
    }

    pub fn evento(&mut self, texto: String) {
        if self.s.eventos.len() < 500 {
            self.s.eventos.push(texto);
        }
    }

    pub fn finalizar(mut self, fps_sessao: Option<&Estatisticas>) -> Sessao {
        if self.n > 0 {
            self.s.cpu_medio = (self.cpu / self.n as f64) as f32;
            self.s.ram_medio = (self.ram / self.n as f64) as f32;
        }
        self.s.fps = fps_sessao.filter(|e| e.quadros > 0).map(EstatFps::from);
        self.s
    }
}

// ---------------------------------------------------------------------------
// Disco
// ---------------------------------------------------------------------------

fn seguro(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

pub fn salvar(dir: &Path, s: &Sessao) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let json = dir.join(format!("{}.json", s.id));
    std::fs::write(&json, serde_json::to_string(s).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    // CSV com ";" e vírgula decimal: abre direto no Excel em português.
    let _ = std::fs::write(dir.join(format!("{}.csv", s.id)), s.csv());
    Ok(json)
}

pub fn carregar(dir: &Path, id: &str) -> Option<Sessao> {
    if !seguro(id) {
        return None;
    }
    serde_json::from_str(&std::fs::read_to_string(dir.join(format!("{id}.json"))).ok()?).ok()
}

pub fn listar(dir: &Path) -> Vec<ResumoSessao> {
    let mut v: Vec<ResumoSessao> = std::fs::read_dir(dir)
        .map(|r| {
            r.flatten()
                .filter(|e| e.path().extension().map(|x| x == "json").unwrap_or(false))
                .filter_map(|e| serde_json::from_str::<Sessao>(&std::fs::read_to_string(e.path()).ok()?).ok())
                .map(|s| s.resumo())
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.id.cmp(&a.id));
    v
}

pub fn apagar(dir: &Path, id: &str) -> Result<(), String> {
    if !seguro(id) {
        return Err("sessão inválida".into());
    }
    for ext in ["json", "csv"] {
        let _ = std::fs::remove_file(dir.join(format!("{id}.{ext}")));
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Comparação
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct LinhaComparacao {
    pub metrica: String,
    pub referencia: String,
    pub otimizada: String,
    pub diferenca: String,
    /// `Some(true)` melhorou, `Some(false)` piorou, `None` empate ou neutro.
    pub melhorou: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Comparacao {
    pub linhas: Vec<LinhaComparacao>,
    pub veredito: String,
    pub avisos: Vec<String>,
}

fn br(v: f32, casas: usize) -> String {
    format!("{v:.casas$}").replace('.', ",")
}

/// Margem de variação normal entre duas partidas iguais. Abaixo disso é empate.
const MARGEM_PCT: f32 = 3.0;

fn linha(metrica: &str, a: f32, b: f32, maior_melhor: bool, casas: usize, sufixo: &str) -> (LinhaComparacao, f32) {
    let pct = if a.abs() > f32::EPSILON { (b - a) / a * 100.0 } else { 0.0 };
    let melhorou = if pct.abs() < MARGEM_PCT {
        None
    } else {
        Some((pct > 0.0) == maior_melhor)
    };
    let sinal = if pct >= 0.0 { "+" } else { "" };
    (
        LinhaComparacao {
            metrica: metrica.into(),
            referencia: format!("{}{sufixo}", br(a, casas)),
            otimizada: format!("{}{sufixo}", br(b, casas)),
            diferenca: format!("{sinal}{}%", br(pct, 1)),
            melhorou,
        },
        pct,
    )
}

pub fn comparar(referencia: &Sessao, otimizada: &Sessao) -> Comparacao {
    let mut avisos = Vec::new();
    if !referencia.jogo.eq_ignore_ascii_case(&otimizada.jogo) {
        avisos.push(format!("São jogos diferentes ({} × {}): a comparação não vale.", referencia.jogo, otimizada.jogo));
    }
    if referencia.duracao_s < 120 || otimizada.duracao_s < 120 {
        avisos.push("Alguma das partidas durou menos de 2 minutos: jogue pelo menos 5 minutos em cada para um resultado confiável.".into());
    }
    let mut linhas = Vec::new();
    let mut veredito = String::new();
    match (&referencia.fps, &otimizada.fps) {
        (Some(a), Some(b)) => {
            let (l1, d_fps) = linha("FPS médio", a.fps_medio, b.fps_medio, true, 0, "");
            let (l2, d_low) = linha("FPS 1% low (estabilidade)", a.fps_1_low, b.fps_1_low, true, 0, "");
            let (l3, _) = linha("Quadro mais lento (p99)", a.frametime_p99_ms, b.frametime_p99_ms, false, 1, " ms");
            let ta = referencia.travadas_por_minuto().unwrap_or(0.0);
            let tb = otimizada.travadas_por_minuto().unwrap_or(0.0);
            let mut l4 = linha("Travadas por minuto", ta, tb, false, 1, "").0;
            if ta < 0.5 && tb < 0.5 {
                l4.melhorou = None; // ambos praticamente sem travadas
            }
            linhas.extend([l1, l2, l3, l4]);
            veredito = if d_fps >= MARGEM_PCT || d_low >= 5.0 {
                format!(
                    "As otimizações ajudaram: FPS médio {}{}% e 1% low {}{}%.",
                    if d_fps >= 0.0 { "+" } else { "" },
                    br(d_fps, 1),
                    if d_low >= 0.0 { "+" } else { "" },
                    br(d_low, 1)
                )
            } else if d_fps <= -MARGEM_PCT || d_low <= -5.0 {
                "Ficou pior com as otimizações. Experimente o perfil Equilibrado ou desligue os itens avançados e meça de novo.".into()
            } else {
                "Diferença dentro da variação normal (±3%). Neste jogo e neste PC, o ganho das otimizações é pequeno.".into()
            };
        }
        _ => avisos.push("Alguma das partidas não tem FPS medido (o PresentMon precisa do app aberto como administrador).".into()),
    }
    linhas.push(linha("CPU média", referencia.cpu_medio, otimizada.cpu_medio, false, 0, "%").0);
    linhas.push(linha("RAM média", referencia.ram_medio, otimizada.ram_medio, false, 0, "%").0);
    if veredito.is_empty() {
        veredito = "Sem FPS nas duas partidas, só dá para comparar CPU e RAM.".into();
    }
    Comparacao { linhas, veredito, avisos }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::fps::{calcular, Quadro};

    fn sessao(tipo: Tipo, ms: f32, travadas: usize, dur: u32) -> Sessao {
        let mut q: Vec<Quadro> = (0..3000).map(|_| Quadro { ms, gpu_ms: None, cpu_ms: None }).collect();
        for i in 0..travadas {
            q[i * 10].ms = 60.0;
        }
        let mut g = Gravador::novo("CS2", tipo, "equilibrado", vec![]);
        for t in (0..dur).step_by(2) {
            g.amostra(t, &Metricas { cpu_pct: 40.0, ram_pct: 60.0, ..Default::default() }, Some(&calcular(&q[..100])));
        }
        g.finalizar(Some(&calcular(&q)))
    }

    #[test]
    fn compara_e_da_veredito_honesto() {
        let r = sessao(Tipo::Referencia, 10.0, 30, 300);
        let o = sessao(Tipo::Otimizada, 9.0, 5, 300);
        let c = comparar(&r, &o);
        assert!(c.avisos.is_empty(), "{:?}", c.avisos);
        assert!(c.veredito.starts_with("As otimizações ajudaram"), "{}", c.veredito);
        assert_eq!(c.linhas[0].melhorou, Some(true));
        assert_eq!(c.linhas[3].melhorou, Some(true), "travadas caíram");

        let igual = comparar(&r, &sessao(Tipo::Otimizada, 10.1, 30, 300));
        assert!(igual.veredito.contains("variação normal"), "{}", igual.veredito);
        assert_eq!(igual.linhas[0].melhorou, None);

        let pior = comparar(&r, &sessao(Tipo::Otimizada, 12.0, 30, 300));
        assert!(pior.veredito.starts_with("Ficou pior"));
    }

    #[test]
    fn avisa_quando_a_comparacao_nao_vale() {
        let mut o = sessao(Tipo::Otimizada, 9.0, 0, 60);
        o.jogo = "Valorant".into();
        let c = comparar(&sessao(Tipo::Referencia, 10.0, 0, 300), &o);
        assert_eq!(c.avisos.len(), 2);
    }

    #[test]
    fn salva_lista_carrega_e_apaga() {
        let dir = std::env::temp_dir().join(format!("otimiza-sessoes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let s = sessao(Tipo::Referencia, 10.0, 3, 120);
        salvar(&dir, &s).unwrap();
        let l = listar(&dir);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].fps_medio.map(|f| f.round()), Some(100.0));
        assert_eq!(carregar(&dir, &s.id).unwrap(), s);
        assert!(std::fs::read_to_string(dir.join(format!("{}.csv", s.id))).unwrap().starts_with("segundos;cpu_pct"));
        assert!(carregar(&dir, "../etc/passwd").is_none());
        apagar(&dir, &s.id).unwrap();
        assert!(listar(&dir).is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }
}
