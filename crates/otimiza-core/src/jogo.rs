//! Análise da pasta do jogo (v0.2).
//!
//! Olha a pasta e o PC para achar o que causa texturas atrasadas (disco lento,
//! pouco espaço, pouca VRAM, cache de shaders) e, só em jogos Unreal SEM
//! anti-cheat, oferece um ajuste de streaming de texturas no Engine.ini do
//! usuário — com o conteúdo original guardado para desfazer.
//!
//! Regras: nunca altera arquivos dentro da pasta de instalação, nunca mexe em
//! jogo com anti-cheat, e todo ajuste é opcional e reversível.

use crate::motor::{self, Mudanca};
use crate::sistema::{Raiz, Sistema};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

// ---------------------------------------------------------------------------
// Tipos
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "tipo", rename_all = "lowercase")]
pub enum Motor {
    Unreal { projeto: String, raiz: PathBuf },
    Unity,
    Source2,
    Desconhecido,
}

impl Motor {
    pub fn nome(&self) -> String {
        match self {
            Motor::Unreal { projeto, .. } => format!("Unreal Engine (projeto {projeto})"),
            Motor::Unity => "Unity".into(),
            Motor::Source2 => "Source 2".into(),
            Motor::Desconhecido => "não identificado".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct InfoDisco {
    /// Ponto de montagem, ex.: "C:\\".
    pub ponto: String,
    /// `Some(true)` SSD, `Some(false)` HD, `None` desconhecido.
    pub ssd: Option<bool>,
    pub livre_mb: u64,
    pub total_mb: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Gpu {
    pub nome: String,
    pub vram_mb: u64,
}

/// Tudo o que a análise precisa saber do PC. Montado pelo app; nos testes, à mão.
#[derive(Debug, Clone, Default)]
pub struct Ambiente {
    pub discos: Vec<InfoDisco>,
    pub gpu: Option<Gpu>,
    pub ram_total_mb: u64,
    /// Onde jogos Unreal guardam a config do usuário: %LOCALAPPDATA% e Documentos\My Games.
    pub bases_config: Vec<PathBuf>,
    /// Pastas de cache de shaders do driver (nome amigável, caminho).
    pub caches_shader: Vec<(String, PathBuf)>,
    /// Agendamento de GPU acelerado por hardware.
    pub hags: Option<bool>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusVerif {
    Ok,
    Atencao,
    Problema,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct Verificacao {
    pub id: &'static str,
    pub titulo: &'static str,
    pub status: StatusVerif,
    pub texto: String,
    pub dica: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct StreamingUnreal {
    /// Caminho do Engine.ini do usuário (vazio se não encontrado).
    pub ini: String,
    pub ini_existe: bool,
    pub pool_atual_mb: Option<u32>,
    pub pool_sugerido_mb: Option<u32>,
    pub ajustado_pelo_app: bool,
    /// Motivo de não poder aplicar (anti-cheat, jogo nunca aberto...).
    pub bloqueado: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AnaliseJogo {
    pub nome: String,
    pub exe: String,
    pub pasta: String,
    pub motor: String,
    pub anticheat: Option<String>,
    pub verificacoes: Vec<Verificacao>,
    pub streaming: Option<StreamingUnreal>,
    pub ajustes_ativos: usize,
}

// ---------------------------------------------------------------------------
// Detecção
// ---------------------------------------------------------------------------

fn nome_min(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default()
}

/// Projeto Unreal a partir de uma pasta `.../<Projeto>/Binaries/<Plataforma>`.
fn unreal_de_pasta_bin(dir: &Path) -> Option<Motor> {
    let plat = nome_min(dir);
    if !matches!(plat.as_str(), "win64" | "wingdk" | "win32") {
        return None;
    }
    let bin = dir.parent()?;
    if nome_min(bin) != "binaries" {
        return None;
    }
    let proj = bin.parent()?;
    let projeto = proj.file_name()?.to_string_lossy().to_string();
    if projeto.eq_ignore_ascii_case("engine") {
        return None;
    }
    Some(Motor::Unreal { projeto, raiz: proj.parent().unwrap_or(proj).to_path_buf() })
}

pub fn detectar_motor(exe: &Path) -> Motor {
    let Some(dir) = exe.parent() else { return Motor::Desconhecido };
    if let Some(m) = unreal_de_pasta_bin(dir) {
        return m;
    }
    // Lançador na raiz de um jogo Unreal: procura <Projeto>/Binaries/Win64/*-Shipping.exe.
    if let Ok(itens) = std::fs::read_dir(dir) {
        for it in itens.flatten().take(200) {
            let win64 = it.path().join("Binaries").join("Win64");
            let tem_shipping = std::fs::read_dir(&win64)
                .map(|r| r.flatten().any(|f| nome_min(&f.path()).ends_with("-shipping.exe")))
                .unwrap_or(false);
            if tem_shipping {
                if let Some(m) = unreal_de_pasta_bin(&win64) {
                    return m;
                }
            }
        }
    }
    let stem = exe.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    if dir.join("UnityPlayer.dll").exists() || dir.join(format!("{stem}_Data")).is_dir() {
        return Motor::Unity;
    }
    let comps: Vec<String> = dir.components().map(|c| c.as_os_str().to_string_lossy().to_lowercase()).collect();
    if comps.ends_with(&["game".into(), "bin".into(), "win64".into()]) || dir.join("engine2.dll").exists() {
        return Motor::Source2;
    }
    Motor::Desconhecido
}

/// Pasta raiz do jogo (para procurar anti-cheat e mostrar ao usuário).
pub fn raiz_do_jogo(exe: &Path, motor: &Motor) -> PathBuf {
    match motor {
        Motor::Unreal { raiz, .. } => raiz.clone(),
        Motor::Source2 => exe.ancestors().nth(4).unwrap_or(exe).to_path_buf(),
        _ => exe.parent().unwrap_or(exe).to_path_buf(),
    }
}

const SINAIS_ANTICHEAT: &[(&str, &str)] = &[
    ("easyanticheat", "Easy Anti-Cheat"),
    ("easyanticheat_eos", "Easy Anti-Cheat"),
    ("start_protected_game.exe", "Easy Anti-Cheat"),
    ("battleye", "BattlEye"),
    ("gameguard", "nProtect GameGuard"),
    ("xigncode", "XIGNCODE3"),
    ("anticheatexpert", "ACE (Anti-Cheat Expert)"),
    ("equ8", "EQU8"),
    ("mhypbase.dll", "mhyprot"),
    ("faceit", "FACEIT"),
];

/// Procura sinais de anti-cheat na pasta do jogo (até 2 níveis). Na dúvida, protege.
pub fn detectar_anticheat(exe: &Path, raiz: &Path) -> Option<String> {
    let caminho = exe.to_string_lossy().to_lowercase().replace('/', "\\");
    if caminho.contains("\\riot games\\") || nome_min(exe).starts_with("valorant") {
        return Some("Riot Vanguard".into());
    }
    if caminho.contains("\\call of duty") {
        return Some("Ricochet (Call of Duty)".into());
    }
    let mut pastas = vec![(raiz.to_path_buf(), 0u8)];
    if let Some(d) = exe.parent() {
        pastas.push((d.to_path_buf(), 1));
    }
    let mut vistos = 0;
    while let Some((p, nivel)) = pastas.pop() {
        let Ok(itens) = std::fs::read_dir(&p) else { continue };
        for it in itens.flatten() {
            vistos += 1;
            if vistos > 3000 {
                return None;
            }
            let n = nome_min(&it.path());
            if let Some((_, ac)) = SINAIS_ANTICHEAT.iter().find(|(s, _)| n == *s) {
                return Some(ac.to_string());
            }
            if nivel < 2 && it.file_type().map(|t| t.is_dir()).unwrap_or(false) {
                pastas.push((it.path(), nivel + 1));
            }
        }
    }
    None
}

const CLASSE_VIDEO: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";

/// Placa de vídeo com mais memória, lida do registro (não precisa de administrador).
pub fn detectar_gpu(sis: &dyn Sistema) -> Option<Gpu> {
    let mut melhor: Option<Gpu> = None;
    for sub in sis.subchaves(Raiz::Maquina, CLASSE_VIDEO).ok()? {
        if !sub.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let ch = format!("{CLASSE_VIDEO}\\{sub}");
        let nome = match sis.ler_registro(Raiz::Maquina, &ch, "DriverDesc").ok().flatten() {
            Some(crate::sistema::ValorReg::Texto(t)) => t,
            _ => continue,
        };
        if nome.to_lowercase().contains("basic display") || nome.to_lowercase().contains("remote") {
            continue;
        }
        let bytes = ["HardwareInformation.qwMemorySize", "HardwareInformation.MemorySize"]
            .iter()
            .find_map(|v| sis.ler_registro(Raiz::Maquina, &ch, v).ok().flatten().and_then(|x| x.como_numero()))
            .unwrap_or(0);
        let g = Gpu { nome, vram_mb: bytes / 1_048_576 };
        if melhor.as_ref().map(|m| g.vram_mb > m.vram_mb).unwrap_or(true) {
            melhor = Some(g);
        }
    }
    melhor
}

pub fn ler_hags(sis: &dyn Sistema) -> Option<bool> {
    let v = sis.ler_registro(Raiz::Maquina, r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers", "HwSchMode").ok()??;
    v.como_numero().map(|n| n == 2)
}

/// Tamanho de uma pasta em bytes (para no máximo `limite` arquivos, para não pesar).
pub fn tamanho_pasta(p: &Path, limite: usize) -> u64 {
    let mut total = 0u64;
    let mut pilha = vec![p.to_path_buf()];
    let mut contados = 0usize;
    while let Some(d) = pilha.pop() {
        let Ok(itens) = std::fs::read_dir(&d) else { continue };
        for it in itens.flatten() {
            contados += 1;
            if contados > limite {
                return total;
            }
            match it.file_type() {
                Ok(t) if t.is_dir() => pilha.push(it.path()),
                Ok(t) if t.is_file() => total += it.metadata().map(|m| m.len()).unwrap_or(0),
                _ => {}
            }
        }
    }
    total
}

/// Pasta de pré-cache de shaders da Steam para este jogo, se ele estiver na Steam.
pub fn shadercache_steam(exe: &Path) -> Option<PathBuf> {
    let anc: Vec<&Path> = exe.ancestors().collect();
    let i = anc.iter().position(|p| nome_min(p) == "common" && p.parent().map(|q| nome_min(q) == "steamapps").unwrap_or(false))?;
    let installdir = nome_min(anc.get(i.checked_sub(1)?)?);
    let steamapps = anc[i].parent()?;
    for it in std::fs::read_dir(steamapps).ok()?.flatten() {
        let n = nome_min(&it.path());
        if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
            continue;
        }
        let Ok(txt) = std::fs::read_to_string(it.path()) else { continue };
        let campo = |k: &str| {
            txt.lines().find_map(|l| {
                let p: Vec<&str> = l.split('"').collect();
                (p.len() >= 4 && p[1].eq_ignore_ascii_case(k)).then(|| p[3].to_string())
            })
        };
        if campo("installdir").map(|d| d.to_lowercase() == installdir).unwrap_or(false) {
            return campo("appid").map(|id| steamapps.join("shadercache").join(id));
        }
    }
    None
}

// ---------------------------------------------------------------------------
// INI (Unreal)
// ---------------------------------------------------------------------------

/// Lê `chave` dentro de `[secao]`. Se repetida, vale a última (como no Unreal).
pub fn ler_ini(txt: &str, secao: &str, chave: &str) -> Option<String> {
    let mut atual = String::new();
    let mut achado = None;
    for l in txt.lines() {
        let t = l.trim();
        if t.starts_with('[') && t.ends_with(']') {
            atual = t[1..t.len() - 1].trim().to_lowercase();
        } else if atual == secao.to_lowercase() {
            if let Some((k, v)) = t.split_once('=') {
                if k.trim().eq_ignore_ascii_case(chave) {
                    achado = Some(v.trim().to_string());
                }
            }
        }
    }
    achado
}

/// Define `chave=valor` em `[secao]`, preservando todo o resto do arquivo.
pub fn definir_ini(txt: &str, secao: &str, chave: &str, valor: &str) -> String {
    let nl = if txt.contains("\r\n") { "\r\n" } else { "\n" };
    let mut linhas: Vec<String> = txt.lines().map(|l| l.to_string()).collect();
    let linha_nova = format!("{chave}={valor}");
    let sec = secao.to_lowercase();
    let mut ini_sec: Option<usize> = None;
    let mut fim_sec = linhas.len();
    for (i, l) in linhas.iter().enumerate() {
        let t = l.trim();
        if t.starts_with('[') && t.ends_with(']') {
            if ini_sec.is_some() {
                fim_sec = i;
                break;
            }
            if t[1..t.len() - 1].trim().to_lowercase() == sec {
                ini_sec = Some(i);
            }
        }
    }
    match ini_sec {
        Some(ini) => {
            let iguais: Vec<usize> = (ini + 1..fim_sec)
                .filter(|&i| linhas[i].split_once('=').map(|(k, _)| k.trim().eq_ignore_ascii_case(chave)).unwrap_or(false))
                .collect();
            if let Some(&primeira) = iguais.first() {
                linhas[primeira] = linha_nova;
                for &i in iguais.iter().skip(1).rev() {
                    linhas.remove(i);
                }
            } else {
                // Depois da última linha não vazia da seção.
                let mut pos = fim_sec;
                while pos > ini + 1 && linhas[pos - 1].trim().is_empty() {
                    pos -= 1;
                }
                linhas.insert(pos, linha_nova);
            }
        }
        None => {
            if linhas.last().map(|l| !l.trim().is_empty()).unwrap_or(false) {
                linhas.push(String::new());
            }
            linhas.push(format!("[{secao}]"));
            linhas.push(linha_nova);
        }
    }
    let mut s = linhas.join(nl);
    s.push_str(nl);
    s
}

/// Pool de streaming sugerido: metade da VRAM, em múltiplos de 256 MB, entre 1 e 8 GB.
pub fn sugerir_pool_mb(vram_mb: u64) -> Option<u32> {
    if vram_mb < 1024 {
        return None;
    }
    let meia = (vram_mb / 2) / 256 * 256;
    Some(meia.clamp(1024, 8192) as u32)
}

const PASTAS_PLATAFORMA: &[&str] = &["Windows", "WindowsNoEditor", "WindowsClient", "WinGDK"];

/// Acha o Engine.ini do usuário. Devolve (caminho, existe).
pub fn achar_engine_ini(projeto: &str, bases: &[PathBuf]) -> Option<(PathBuf, bool)> {
    let mut pasta_existente = None;
    for b in bases {
        let cfg = b.join(projeto).join("Saved").join("Config");
        for p in PASTAS_PLATAFORMA {
            let d = cfg.join(p);
            let ini = d.join("Engine.ini");
            if ini.is_file() {
                return Some((ini, true));
            }
            if d.is_dir() && pasta_existente.is_none() {
                pasta_existente = Some(ini);
            }
        }
    }
    pasta_existente.map(|p| (p, false))
}

// ---------------------------------------------------------------------------
// Ajustes persistentes por jogo (não são desfeitos ao sair do modo jogo)
// ---------------------------------------------------------------------------

#[derive(Debug, Default, Clone)]
pub struct AjustesJogos {
    caminho: Option<PathBuf>,
    por_jogo: BTreeMap<String, Vec<Mudanca>>,
}

/// Caminho normalizado para comparação: no Windows, `C:\\A/b` e `c:\\a\\B` são o mesmo arquivo.
pub fn normalizar(caminho: &str) -> String {
    caminho.replace('/', "\\").to_lowercase()
}

pub fn chave_jogo(exe: &Path) -> String {
    normalizar(&exe.to_string_lossy())
}

impl AjustesJogos {
    pub fn em_memoria() -> Self {
        Self::default()
    }

    pub fn abrir(caminho: PathBuf) -> Self {
        let por_jogo = std::fs::read_to_string(&caminho).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        AjustesJogos { caminho: Some(caminho), por_jogo }
    }

    fn salvar(&self) {
        let Some(c) = &self.caminho else { return };
        if let Ok(t) = serde_json::to_string_pretty(&self.por_jogo) {
            let tmp = c.with_extension("json.tmp");
            if std::fs::write(&tmp, t).is_ok() {
                let _ = std::fs::rename(&tmp, c);
            }
        }
    }

    pub fn quantos(&self, chave: &str) -> usize {
        self.por_jogo.get(chave).map(|v| v.len()).unwrap_or(0)
    }

    pub fn tem_arquivo(&self, chave: &str, caminho: &str) -> bool {
        self.por_jogo
            .get(chave)
            .map(|v| v.iter().any(|m| matches!(m, Mudanca::Arquivo { caminho: c, .. } if normalizar(c) == normalizar(caminho))))
            .unwrap_or(false)
    }

    pub fn registrar(&mut self, chave: &str, m: Mudanca) {
        self.por_jogo.entry(chave.to_string()).or_default().push(m);
        self.salvar();
    }

    pub fn desfazer(&mut self, chave: &str, sis: &mut dyn Sistema) -> Vec<String> {
        let Some(lista) = self.por_jogo.remove(chave) else { return vec![] };
        let mut linhas = Vec::new();
        let mut falhas = Vec::new();
        for m in lista.into_iter().rev() {
            match motor::reverter(&m, sis) {
                Ok(()) => linhas.push(motor::descrever_mudanca(&m)),
                Err(e) => {
                    linhas.push(format!("falhou ao desfazer: {} — {e}", motor::descrever_mudanca(&m)));
                    falhas.push(m);
                }
            }
        }
        if !falhas.is_empty() {
            falhas.reverse();
            self.por_jogo.insert(chave.to_string(), falhas);
        }
        self.salvar();
        linhas
    }
}

/// Aplica o ajuste de streaming no Engine.ini (guardando o conteúdo original uma única vez).
pub fn aplicar_streaming(exe: &Path, ini: &Path, pool_mb: u32, ajustes: &mut AjustesJogos) -> Result<(), String> {
    if !(512..=16384).contains(&pool_mb) {
        return Err("escolha um valor entre 512 e 16384 MB".into());
    }
    let pasta = ini.parent().ok_or("caminho inválido")?;
    if !pasta.is_dir() {
        return Err("pasta de configuração não encontrada: abra o jogo uma vez antes".into());
    }
    let anterior = std::fs::read_to_string(ini).ok();
    let base = anterior.clone().unwrap_or_default();
    let novo = definir_ini(&base, "SystemSettings", "r.Streaming.PoolSize", &pool_mb.to_string());
    let novo = definir_ini(&novo, "SystemSettings", "r.Streaming.LimitPoolSizeToVRAM", "1");
    let chave = chave_jogo(exe);
    let caminho = ini.to_string_lossy().to_string();
    if !ajustes.tem_arquivo(&chave, &caminho) {
        ajustes.registrar(&chave, Mudanca::Arquivo { caminho: caminho.clone(), anterior });
    }
    std::fs::write(ini, novo).map_err(|e| format!("não foi possível gravar o Engine.ini: {e}"))
}

// ---------------------------------------------------------------------------
// Análise
// ---------------------------------------------------------------------------

fn gb(mb: u64) -> String {
    format!("{:.1} GB", mb as f64 / 1024.0).replace('.', ",")
}

fn disco_do(exe: &Path, discos: &[InfoDisco]) -> Option<InfoDisco> {
    let c = exe.to_string_lossy().to_lowercase();
    discos
        .iter()
        .filter(|d| c.starts_with(&d.ponto.to_lowercase()))
        .max_by_key(|d| d.ponto.len())
        .cloned()
}

fn v(id: &'static str, titulo: &'static str, status: StatusVerif, texto: String, dica: Option<&str>) -> Verificacao {
    Verificacao { id, titulo, status, texto, dica: dica.map(|d| d.to_string()) }
}

pub fn analisar(nome: &str, exe: &Path, amb: &Ambiente, ajustes: &AjustesJogos) -> AnaliseJogo {
    use StatusVerif::*;
    let motor = detectar_motor(exe);
    let raiz = raiz_do_jogo(exe, &motor);
    let anticheat = detectar_anticheat(exe, &raiz);
    let mut vs = Vec::new();

    // 1. Disco
    let disco = disco_do(exe, &amb.discos);
    match disco.as_ref().and_then(|d| d.ssd) {
        Some(false) => vs.push(v("disco", "Disco do jogo", Problema,
            "O jogo está instalado num HD. É a causa mais comum de texturas atrasadas.".into(),
            Some("Mover o jogo para um SSD é o que mais ajuda. Na Steam: botão direito no jogo → Propriedades → Arquivos instalados → Mover pasta de instalação."))),
        Some(true) => vs.push(v("disco", "Disco do jogo", Ok, "O jogo está num SSD.".into(), None)),
        None => vs.push(v("disco", "Disco do jogo", Info, "Não foi possível saber se o disco é SSD ou HD.".into(), None)),
    }

    // 2. Espaço livre
    if let Some(d) = &disco {
        let pct = if d.total_mb > 0 { d.livre_mb as f64 * 100.0 / d.total_mb as f64 } else { 100.0 };
        let txt = format!("{} livres em {} ({:.0}%).", gb(d.livre_mb), d.ponto, pct);
        if pct < 10.0 || d.livre_mb < 15 * 1024 {
            vs.push(v("espaco", "Espaço livre", Atencao, txt,
                Some("Com o disco quase cheio, o Windows, o cache de shaders e o streaming de texturas ficam mais lentos. Deixe pelo menos 15% livre.")));
        } else {
            vs.push(v("espaco", "Espaço livre", Ok, txt, None));
        }
    }

    // 3. Memória de vídeo
    match &amb.gpu {
        Some(g) if g.vram_mb > 0 && g.vram_mb <= 4096 => vs.push(v("vram", "Memória de vídeo", Atencao,
            format!("{} com {} de VRAM.", g.nome, gb(g.vram_mb)),
            Some("Com 4 GB ou menos, texturas no Alto ou Ultra não cabem e ficam sendo trocadas. Use texturas no Médio ou Baixo no jogo."))),
        Some(g) if g.vram_mb > 0 => vs.push(v("vram", "Memória de vídeo", Ok, format!("{} com {} de VRAM.", g.nome, gb(g.vram_mb)), None)),
        Some(g) => vs.push(v("vram", "Memória de vídeo", Info, format!("{} (VRAM não informada pelo driver).", g.nome), None)),
        None => vs.push(v("vram", "Memória de vídeo", Info, "Placa de vídeo não identificada.".into(), None)),
    }

    // 4. RAM
    if amb.ram_total_mb > 0 {
        let txt = format!("{} de RAM.", gb(amb.ram_total_mb));
        if amb.ram_total_mb < 12 * 1024 {
            vs.push(v("ram", "Memória RAM", Atencao, txt,
                Some("Com menos de 16 GB, jogos recentes buscam mais coisas no disco durante a partida. Feche o navegador antes de jogar.")));
        } else {
            vs.push(v("ram", "Memória RAM", Ok, txt, None));
        }
    }

    // 5. Anti-cheat
    match &anticheat {
        Some(ac) => vs.push(v("anticheat", "Proteção anti-cheat", Info,
            format!("Protegido por {ac}. O Otimiza Legal não mexe em nenhum arquivo deste jogo, só no Windows."), None)),
        None => vs.push(v("anticheat", "Proteção anti-cheat", Info, "Nenhum anti-cheat encontrado na pasta do jogo.".into(), None)),
    }

    // 6. Motor
    vs.push(v("motor", "Motor do jogo", Info, motor.nome(), None));

    // 7. Cache de shaders do driver
    let caches: Vec<(String, u64)> = amb
        .caches_shader
        .iter()
        .filter(|(_, p)| p.is_dir())
        .map(|(n, p)| (n.clone(), tamanho_pasta(p, 200_000)))
        .collect();
    if !caches.is_empty() {
        let total_mb: u64 = caches.iter().map(|(_, b)| b).sum::<u64>() / 1_048_576;
        let lista = caches.iter().map(|(n, b)| format!("{n}: {} MB", b / 1_048_576)).collect::<Vec<_>>().join(" · ");
        let status = if total_mb < 50 { Info } else { Ok };
        vs.push(v("shaders", "Cache de shaders", status, format!("{total_mb} MB no total ({lista})."),
            Some("Não limpe esse cache (na Limpeza de Disco, desmarque \"Cache de sombreador DirectX\"). Depois de atualizar o driver de vídeo, as primeiras partidas recompilam os shaders e podem travar um pouco: é normal.")));
    }

    // 8. Pré-cache da Steam
    if let Some(sc) = shadercache_steam(exe) {
        let mb = tamanho_pasta(&sc, 100_000) / 1_048_576;
        if mb > 0 {
            vs.push(v("steam_shader", "Pré-cache de shaders da Steam", Ok, format!("{mb} MB baixados para este jogo."), None));
        } else {
            vs.push(v("steam_shader", "Pré-cache de shaders da Steam", Atencao, "Nenhum pré-cache de shaders para este jogo.".into(),
                Some("Ligue em Steam → Configurações → Downloads → Pré-cache de shaders. A Steam baixa shaders prontos e o jogo trava menos nas primeiras partidas.")));
        }
    }

    // 9. HAGS
    match amb.hags {
        Some(true) => vs.push(v("hags", "Agendamento de GPU por hardware", Ok, "Ligado.".into(), None)),
        Some(false) => vs.push(v("hags", "Agendamento de GPU por hardware", Info, "Desligado.".into(),
            Some("Em placas recentes pode reduzir travadinhas. Para testar: Configurações → Sistema → Tela → Elementos gráficos → Alterar configurações gráficas padrão. Exige reiniciar; compare ligado e desligado."))),
        None => {}
    }

    // 10. Streaming de texturas (Unreal)
    let chave = chave_jogo(exe);
    let streaming = match &motor {
        Motor::Unreal { projeto, .. } => {
            let achado = achar_engine_ini(projeto, &amb.bases_config);
            let (ini, existe) = achado.clone().map(|(p, e)| (p.to_string_lossy().to_string(), e)).unwrap_or_default();
            let pool_atual_mb = if existe {
                std::fs::read_to_string(&ini).ok().and_then(|t| ler_ini(&t, "SystemSettings", "r.Streaming.PoolSize")).and_then(|v| v.parse().ok())
            } else {
                None
            };
            let bloqueado = if let Some(ac) = &anticheat {
                Some(format!("Bloqueado: o jogo usa {ac}. Mexer em arquivos dele pode causar banimento."))
            } else if achado.is_none() {
                Some("Configuração do jogo não encontrada. Abra o jogo uma vez, feche e analise de novo.".into())
            } else {
                None
            };
            Some(StreamingUnreal {
                ajustado_pelo_app: !ini.is_empty() && ajustes.tem_arquivo(&chave, &ini),
                ini,
                ini_existe: existe,
                pool_atual_mb,
                pool_sugerido_mb: amb.gpu.as_ref().and_then(|g| sugerir_pool_mb(g.vram_mb)),
                bloqueado,
            })
        }
        _ => {
            vs.push(v("streaming", "Streaming de texturas", Info,
                "Este motor não tem um ajuste de streaming seguro por arquivo. Valem os ajustes do Windows e as dicas acima.".into(), None));
            None
        }
    };

    AnaliseJogo {
        nome: nome.to_string(),
        exe: exe.to_string_lossy().to_string(),
        pasta: raiz.to_string_lossy().to_string(),
        motor: motor.nome(),
        anticheat,
        verificacoes: vs,
        streaming,
        ajustes_ativos: ajustes.quantos(&chave),
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    use crate::sistema::simulado::Simulado;
    use crate::sistema::ValorReg;
    use std::fs;

    fn tmp(nome: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("otimiza-jogo-{}-{nome}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn arq(p: &Path) {
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, b"x").unwrap();
    }

    #[test]
    fn detecta_unreal_unity_e_source2() {
        let d = tmp("motores");
        let ue = d.join("Hogwarts/Phoenix/Binaries/Win64/HogwartsLegacy-Win64-Shipping.exe");
        arq(&ue);
        assert!(matches!(detectar_motor(&ue), Motor::Unreal { ref projeto, .. } if projeto == "Phoenix"));
        // Lançador na raiz também acha o projeto.
        let lanc = d.join("Hogwarts/HogwartsLegacy.exe");
        arq(&lanc);
        assert!(matches!(detectar_motor(&lanc), Motor::Unreal { ref projeto, .. } if projeto == "Phoenix"));

        let un = d.join("Cuphead/Cuphead.exe");
        arq(&un);
        arq(&d.join("Cuphead/UnityPlayer.dll"));
        assert_eq!(detectar_motor(&un), Motor::Unity);

        let s2 = d.join("Counter-Strike Global Offensive/game/bin/win64/cs2.exe");
        arq(&s2);
        assert_eq!(detectar_motor(&s2), Motor::Source2);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn detecta_anticheat_pela_pasta() {
        let d = tmp("ac");
        let exe = d.join("Fortnite/FortniteGame/Binaries/Win64/FortniteClient-Win64-Shipping.exe");
        arq(&exe);
        arq(&d.join("Fortnite/FortniteGame/Binaries/Win64/EasyAntiCheat/x.bin"));
        let m = detectar_motor(&exe);
        assert_eq!(detectar_anticheat(&exe, &raiz_do_jogo(&exe, &m)).as_deref(), Some("Easy Anti-Cheat"));
        assert_eq!(detectar_anticheat(Path::new("C:\\Riot Games\\VALORANT\\live\\VALORANT.exe"), Path::new("C:\\")).as_deref(), Some("Riot Vanguard"));
        let livre = d.join("Livre/Livre.exe");
        arq(&livre);
        assert_eq!(detectar_anticheat(&livre, &d.join("Livre")), None);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn ini_preserva_o_resto_e_troca_so_a_chave() {
        let txt = "[Core.System]\r\nPaths=../x\r\n\r\n[SystemSettings]\r\nr.Foo=1\r\nr.Streaming.PoolSize=1000\r\nr.streaming.poolsize=2000\r\n\r\n[Outra]\r\na=b\r\n";
        assert_eq!(ler_ini(txt, "SystemSettings", "r.Streaming.PoolSize").as_deref(), Some("2000"));
        let novo = definir_ini(txt, "SystemSettings", "r.Streaming.PoolSize", "4096");
        assert_eq!(ler_ini(&novo, "SystemSettings", "r.Streaming.PoolSize").as_deref(), Some("4096"));
        assert_eq!(novo.matches("PoolSize").count() + novo.matches("poolsize").count(), 1);
        assert!(novo.contains("r.Foo=1\r\n") && novo.contains("[Outra]\r\na=b\r\n") && novo.contains("Paths=../x"));
        // Seção inexistente é criada no fim.
        let vazio = definir_ini("", "SystemSettings", "r.Streaming.PoolSize", "3072");
        assert_eq!(vazio, "[SystemSettings]\nr.Streaming.PoolSize=3072\n");
        // Chave nova entra dentro da seção certa, não em outra.
        let s = definir_ini("[SystemSettings]\nr.A=1\n\n[B]\nx=1\n", "SystemSettings", "r.Novo", "5");
        assert_eq!(s, "[SystemSettings]\nr.A=1\nr.Novo=5\n\n[B]\nx=1\n");
    }

    #[test]
    fn caminho_com_barras_misturadas_e_o_mesmo_arquivo() {
        assert_eq!(normalizar("C:\\Users\\A/Saved/Engine.ini"), normalizar("c:\\users\\a\\saved\\ENGINE.INI"));
        let mut aj = AjustesJogos::em_memoria();
        aj.registrar("x", Mudanca::Arquivo { caminho: "C:\\L\\Proj/Saved/Engine.ini".into(), anterior: None });
        assert!(aj.tem_arquivo("x", "C:\\L\\Proj\\Saved\\Engine.ini"));
    }

    #[test]
    fn pool_sugerido() {
        assert_eq!(sugerir_pool_mb(8192), Some(4096));
        assert_eq!(sugerir_pool_mb(6144), Some(3072));
        assert_eq!(sugerir_pool_mb(2048), Some(1024));
        assert_eq!(sugerir_pool_mb(24576), Some(8192));
        assert_eq!(sugerir_pool_mb(0), None);
    }

    #[test]
    fn streaming_aplica_e_desfaz_voltando_o_arquivo_original() {
        let d = tmp("stream");
        let exe = d.join("Jogo/MeuProj/Binaries/Win64/MeuProj-Win64-Shipping.exe");
        arq(&exe);
        let local = d.join("LocalAppData");
        let ini = local.join("MeuProj/Saved/Config/Windows/Engine.ini");
        fs::create_dir_all(ini.parent().unwrap()).unwrap();
        let original = "[SystemSettings]\nr.ViewDistanceScale=1\n";
        fs::write(&ini, original).unwrap();

        let amb = Ambiente {
            bases_config: vec![local.clone()],
            gpu: Some(Gpu { nome: "GPU X".into(), vram_mb: 8192 }),
            discos: vec![InfoDisco { ponto: d.to_string_lossy().to_string(), ssd: Some(false), livre_mb: 5000, total_mb: 100_000 }],
            ram_total_mb: 8192,
            ..Default::default()
        };
        let mut aj = AjustesJogos::em_memoria();
        let a = analisar("Meu Jogo", &exe, &amb, &aj);
        let st = a.streaming.clone().unwrap();
        assert!(st.bloqueado.is_none() && st.ini_existe && st.pool_atual_mb.is_none());
        assert_eq!(st.pool_sugerido_mb, Some(4096));
        let status = |id: &str| a.verificacoes.iter().find(|x| x.id == id).unwrap().status;
        assert_eq!(status("disco"), StatusVerif::Problema);
        assert_eq!(status("espaco"), StatusVerif::Atencao);
        assert_eq!(status("ram"), StatusVerif::Atencao);

        aplicar_streaming(&exe, &ini, 4096, &mut aj).unwrap();
        aplicar_streaming(&exe, &ini, 3072, &mut aj).unwrap(); // segunda vez não perde o original
        let txt = fs::read_to_string(&ini).unwrap();
        assert_eq!(ler_ini(&txt, "SystemSettings", "r.Streaming.PoolSize").as_deref(), Some("3072"));
        assert!(txt.contains("r.ViewDistanceScale=1"));
        assert!(analisar("Meu Jogo", &exe, &amb, &aj).streaming.unwrap().ajustado_pelo_app);

        let mut sis = Simulado::novo();
        aj.desfazer(&chave_jogo(&exe), &mut sis);
        assert_eq!(fs::read_to_string(&ini).unwrap(), original);
        assert_eq!(aj.quantos(&chave_jogo(&exe)), 0);
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn streaming_bloqueado_com_anticheat() {
        let d = tmp("bloq");
        let exe = d.join("J/Proj/Binaries/Win64/Proj-Win64-Shipping.exe");
        arq(&exe);
        arq(&d.join("J/BattlEye/BEClient_x64.dll"));
        let local = d.join("L");
        fs::create_dir_all(local.join("Proj/Saved/Config/Windows")).unwrap();
        let amb = Ambiente { bases_config: vec![local], ..Default::default() };
        let a = analisar("J", &exe, &amb, &AjustesJogos::em_memoria());
        assert_eq!(a.anticheat.as_deref(), Some("BattlEye"));
        assert!(a.streaming.unwrap().bloqueado.unwrap().contains("BattlEye"));
        let _ = fs::remove_dir_all(d);
    }

    #[test]
    fn gpu_pelo_registro() {
        let mut s = Simulado::novo();
        let k = |sub: &str| format!("{CLASSE_VIDEO}\\{sub}").to_lowercase();
        s.registro.insert((Raiz::Maquina, k("0000"), "driverdesc".into()), ValorReg::Texto("Intel UHD".into()));
        s.registro.insert((Raiz::Maquina, k("0000"), "hardwareinformation.memorysize".into()), ValorReg::Binario(vec![0, 0, 0, 0x40]));
        s.registro.insert((Raiz::Maquina, k("0001"), "driverdesc".into()), ValorReg::Texto("NVIDIA GeForce RTX 3060".into()));
        s.registro.insert((Raiz::Maquina, k("0001"), "hardwareinformation.qwmemorysize".into()), ValorReg::Qword(12 * 1024 * 1_048_576));
        let g = detectar_gpu(&s).unwrap();
        assert_eq!(g.nome, "NVIDIA GeForce RTX 3060");
        assert_eq!(g.vram_mb, 12288);
    }

    #[test]
    fn acha_shadercache_da_steam() {
        let d = tmp("steam");
        let sa = d.join("steamapps");
        let exe = sa.join("common/Meu Jogo/bin/jogo.exe");
        arq(&exe);
        fs::write(sa.join("appmanifest_123.acf"), "\"AppState\"\n{\n\t\"appid\"\t\t\"123\"\n\t\"installdir\"\t\t\"Meu Jogo\"\n}\n").unwrap();
        assert_eq!(shadercache_steam(&exe), Some(sa.join("shadercache").join("123")));
        let _ = fs::remove_dir_all(d);
    }
}
