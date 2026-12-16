//! Medição de FPS a partir do CSV do PresentMon (Intel, código aberto, MIT).
//!
//! O PresentMon lê os quadros pelo rastreamento de eventos do Windows (ETW),
//! de fora do jogo: nada é injetado. Aqui só interpretamos o CSV que ele emite.
//! O leitor acha as colunas pelo nome, então funciona com as métricas v1 e v2.

use serde::Serialize;
use std::collections::VecDeque;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Quadro {
    /// Tempo entre este quadro e o anterior (ms).
    pub ms: f32,
    /// Quanto do quadro a GPU trabalhou (ms), se disponível.
    pub gpu_ms: Option<f32>,
    /// Quanto do quadro a CPU trabalhou (ms), se disponível.
    pub cpu_ms: Option<f32>,
}

/// Interpreta as linhas do CSV, achando as colunas pelo cabeçalho.
#[derive(Debug, Default)]
pub struct LeitorCsv {
    col_ms: Option<usize>,
    col_gpu: Option<usize>,
    col_cpu: Option<usize>,
}

const COLS_MS: &[&str] = &["MsBetweenPresents", "FrameTime", "MsBetweenAppStart"];
const COLS_GPU: &[&str] = &["MsGPUBusy", "GPUBusy", "MsGPUActive"];
const COLS_CPU: &[&str] = &["MsCPUBusy", "CPUBusy"];

fn achar(cab: &[&str], nomes: &[&str]) -> Option<usize> {
    nomes.iter().find_map(|n| cab.iter().position(|c| c.trim().eq_ignore_ascii_case(n)))
}

fn num(campos: &[&str], i: Option<usize>) -> Option<f32> {
    campos.get(i?)?.trim().parse::<f32>().ok().filter(|v| v.is_finite() && *v >= 0.0)
}

impl LeitorCsv {
    pub fn pronto(&self) -> bool {
        self.col_ms.is_some()
    }

    /// Recebe uma linha do CSV. Devolve um quadro quando a linha é de dados.
    pub fn linha(&mut self, l: &str) -> Option<Quadro> {
        let campos: Vec<&str> = l.trim_end().split(',').collect();
        if let Some(i) = achar(&campos, COLS_MS) {
            // Cabeçalho (pode reaparecer se o PresentMon reiniciar a sessão).
            self.col_ms = Some(i);
            self.col_gpu = achar(&campos, COLS_GPU);
            self.col_cpu = achar(&campos, COLS_CPU);
            return None;
        }
        let ms = num(&campos, self.col_ms)?;
        if ms <= 0.0 || ms > 5000.0 {
            return None;
        }
        Some(Quadro { ms, gpu_ms: num(&campos, self.col_gpu), cpu_ms: num(&campos, self.col_cpu) })
    }
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
pub struct Estatisticas {
    pub quadros: usize,
    pub fps_medio: f32,
    /// FPS do 1% de quadros mais lentos (quanto maior, mais estável).
    pub fps_1_low: f32,
    pub frametime_p99_ms: f32,
    /// Quadros que demoraram muito mais que o normal (travadinhas perceptíveis).
    pub travadas: usize,
    /// % do tempo em que a GPU estava ocupada (perto de 100% = limitado pela placa de vídeo).
    pub gpu_ocupada_pct: Option<f32>,
    /// "gpu", "cpu" ou "" quando não dá para saber.
    pub gargalo: String,
}

fn percentil(ordenado: &[f32], p: f32) -> f32 {
    if ordenado.is_empty() {
        return 0.0;
    }
    let i = ((ordenado.len() - 1) as f32 * p).round() as usize;
    ordenado[i.min(ordenado.len() - 1)]
}

/// Travada: quadro > 2,5× a mediana e > 25 ms (abaixo disso o olho quase não percebe).
pub fn eh_travada(ms: f32, mediana: f32) -> bool {
    ms > mediana * 2.5 && ms > 25.0
}

pub fn calcular(quadros: &[Quadro]) -> Estatisticas {
    if quadros.is_empty() {
        return Estatisticas::default();
    }
    let mut ord: Vec<f32> = quadros.iter().map(|q| q.ms).collect();
    ord.sort_by(|a, b| a.total_cmp(b));
    let total: f32 = ord.iter().sum();
    let mediana = percentil(&ord, 0.5);
    let p99 = percentil(&ord, 0.99);
    let travadas = quadros.iter().filter(|q| eh_travada(q.ms, mediana)).count();
    // 1% low = FPS médio do 1% de quadros mais lentos (como CapFrameX e reviews fazem).
    let n_lentos = ord.len().div_ceil(100);
    let ms_lentos: f32 = ord[ord.len() - n_lentos..].iter().sum::<f32>() / n_lentos as f32;
    let com_gpu: Vec<&Quadro> = quadros.iter().filter(|q| q.gpu_ms.is_some()).collect();
    let gpu_ocupada_pct = if com_gpu.len() * 2 >= quadros.len() {
        let g: f32 = com_gpu.iter().map(|q| q.gpu_ms.unwrap_or(0.0)).sum();
        let t: f32 = com_gpu.iter().map(|q| q.ms).sum();
        (t > 0.0).then(|| (g / t * 100.0).min(100.0))
    } else {
        None
    };
    let gargalo = match gpu_ocupada_pct {
        Some(g) if g >= 90.0 => "gpu",
        Some(g) if g < 75.0 => "cpu",
        _ => "",
    };
    Estatisticas {
        quadros: quadros.len(),
        fps_medio: quadros.len() as f32 * 1000.0 / total,
        fps_1_low: if ms_lentos > 0.0 { 1000.0 / ms_lentos } else { 0.0 },
        frametime_p99_ms: p99,
        travadas,
        gpu_ocupada_pct,
        gargalo: gargalo.into(),
    }
}

/// Guarda os quadros: os últimos segundos (para o painel ao vivo) e a sessão inteira.
#[derive(Debug, Default)]
pub struct ColetorFps {
    pub leitor: LeitorCsv,
    janela: VecDeque<Quadro>,
    janela_ms: f32,
    sessao: Vec<Quadro>,
    /// Mensagem para o usuário ("medindo", "precisa de administrador"...).
    pub status: String,
}

const JANELA_MS: f32 = 3000.0;
/// Limite de quadros guardados por sessão (~4 h a 144 FPS), para não crescer sem fim.
const MAX_SESSAO: usize = 2_000_000;

impl ColetorFps {
    pub fn novo() -> Self {
        Self::default()
    }

    pub fn linha(&mut self, l: &str) {
        if let Some(q) = self.leitor.linha(l) {
            self.janela.push_back(q);
            self.janela_ms += q.ms;
            while self.janela_ms > JANELA_MS && self.janela.len() > 1 {
                if let Some(v) = self.janela.pop_front() {
                    self.janela_ms -= v.ms;
                }
            }
            if self.sessao.len() < MAX_SESSAO {
                self.sessao.push(q);
            }
        }
    }

    /// Estatísticas dos últimos ~3 segundos.
    pub fn agora(&self) -> Estatisticas {
        let v: Vec<Quadro> = self.janela.iter().copied().collect();
        calcular(&v)
    }

    pub fn sessao(&self) -> Estatisticas {
        calcular(&self.sessao)
    }

    pub fn tem_dados(&self) -> bool {
        !self.sessao.is_empty()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    const CAB: &str = "Application,ProcessID,SwapChainAddress,PresentRuntime,SyncInterval,PresentFlags,AllowsTearing,PresentMode,CPUStartTime,MsBetweenSimulationStart,MsBetweenPresents,MsBetweenDisplayChange,MsInPresentAPI,MsRenderPresentLatency,MsUntilDisplayed,MsPCLatency,MsCPUBusy,MsCPUWait,MsGPULatency,MsGPUTime,MsGPUBusy,MsGPUWait,MsAnimationError,AnimationTime,MsFlipDelay,MsAllInputToPhotonLatency,MsClickToPhotonLatency";

    fn linha(ms: f32, gpu: f32) -> String {
        format!("cs2.exe,1234,0x1,DXGI,0,0,1,Hardware: Independent Flip,1.0,NA,{ms},{ms},0.1,1.0,2.0,NA,3.0,0.1,0.2,{gpu},{gpu},0.1,0.0,1.0,NA,NA,NA")
    }

    #[test]
    fn le_csv_pelo_nome_da_coluna() {
        let mut l = LeitorCsv::default();
        assert!(l.linha(CAB).is_none());
        assert!(l.pronto());
        let q = l.linha(&linha(6.944, 6.5)).unwrap();
        assert!((q.ms - 6.944).abs() < 1e-3);
        assert_eq!(q.gpu_ms, Some(6.5));
        assert_eq!(q.cpu_ms, Some(3.0));
        // Linha antes do cabeçalho ou lixo: ignora.
        assert!(LeitorCsv::default().linha(&linha(5.0, 5.0)).is_none());
        assert!(l.linha("texto qualquer").is_none());
    }

    #[test]
    fn estatisticas_de_fps_e_travadas() {
        // 990 quadros a 144 FPS e 10 travadas de 50 ms.
        let mut v: Vec<Quadro> = (0..990).map(|_| Quadro { ms: 1000.0 / 144.0, gpu_ms: Some(6.8), cpu_ms: Some(3.0) }).collect();
        for i in 0..10 {
            v.insert(i * 90, Quadro { ms: 50.0, gpu_ms: Some(6.8), cpu_ms: Some(40.0) });
        }
        let e = calcular(&v);
        assert_eq!(e.quadros, 1000);
        assert_eq!(e.travadas, 10);
        assert!(e.fps_medio > 120.0 && e.fps_medio < 144.0, "{}", e.fps_medio);
        assert!(e.fps_1_low < 30.0, "1% low deve refletir as travadas: {}", e.fps_1_low);
        assert_eq!(e.gargalo, "gpu");
    }

    #[test]
    fn gargalo_cpu_quando_gpu_fica_ociosa() {
        let v: Vec<Quadro> = (0..100).map(|_| Quadro { ms: 10.0, gpu_ms: Some(4.0), cpu_ms: Some(9.5) }).collect();
        let e = calcular(&v);
        assert_eq!(e.gargalo, "cpu");
        assert!((e.fps_medio - 100.0).abs() < 0.01);
        assert_eq!(e.travadas, 0);
    }

    #[test]
    fn janela_ao_vivo_guarda_so_os_ultimos_segundos() {
        let mut c = ColetorFps::novo();
        c.linha(CAB);
        for _ in 0..1000 {
            c.linha(&linha(10.0, 9.5));
        }
        assert_eq!(c.sessao().quadros, 1000);
        let a = c.agora();
        assert!(a.quadros <= 301 && a.quadros >= 299, "{}", a.quadros);
        assert!((a.fps_medio - 100.0).abs() < 0.5);
    }
}
