// Sem janela de console no Windows (em release).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod medicao;

use medicao::Medicao;
use otimiza_core::catalogo::{self, InfoOtimizacao, InfoRegra, Preset};
use otimiza_core::config::Config;
use otimiza_core::detector::{self, JogoDetectado};
use otimiza_core::diario::Diario;
use otimiza_core::jogo::{self as analise, AjustesJogos, Ambiente, AnaliseJogo};
use otimiza_core::medidor::{self, Medidor, Metricas, ProcInfo};
use otimiza_core::fps::Estatisticas;
use otimiza_core::motor::{self, Contexto, ItemPrevia, ItemResultado, Mudanca};
use otimiza_core::registro::Log;
use otimiza_core::sessao::{self, Comparacao, Gravador, ResumoSessao, Sessao, Tipo};
use otimiza_core::sistema::{self, Sistema};
use otimiza_core::vigia::{Evento, Vigia};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};

/// Intervalo de leitura do vigia. 2 s mantém o custo abaixo de 0,5% de CPU.
const INTERVALO_S: u32 = 2;
const MAX_HISTORICO: usize = 100;

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RegistroHist {
    quando: String,
    titulo: String,
    linhas: Vec<String>,
}

struct Nucleo {
    cfg: Config,
    cfg_path: PathBuf,
    hist_path: PathBuf,
    sis: Box<dyn Sistema>,
    diario: Diario,
    ajustes: AjustesJogos,
    medidor: Medidor,
    vigia: Option<Vigia>,
    ativo: bool,
    sessao_automatica: bool,
    /// Jogo que o usuário tirou do modo jogo na mão: não reaplicar sozinho para ele.
    ignorar_pid: Option<u32>,
    jogo: Option<JogoDetectado>,
    resultados: Vec<ItemResultado>,
    eventos: VecDeque<Evento>,
    historico: Vec<RegistroHist>,
    log: Log,
    medicao: Medicao,
    gravador: Option<Gravador>,
    inicio: Option<Instant>,
    sessoes_dir: PathBuf,
}

#[derive(Clone, Serialize)]
struct EstadoUi {
    versao: &'static str,
    cfg: Config,
    perfil_equivalente: Option<&'static str>,
    catalogo: &'static [InfoOtimizacao],
    regras: &'static [InfoRegra],
    presets: &'static [Preset],
    metricas: Metricas,
    jogo: Option<JogoDetectado>,
    ativo: bool,
    admin: bool,
    simulado: bool,
    pendentes: usize,
    resultados: Vec<ItemResultado>,
    eventos: Vec<Evento>,
    historico: Vec<RegistroHist>,
    /// FPS dos últimos segundos (se estiver medindo).
    fps: Option<Estatisticas>,
    fps_status: String,
    /// Tipo da sessão em andamento: otimizada ou referência.
    sessao_tipo: Option<Tipo>,
    pasta_logs: String,
}

fn agora() -> String {
    chrono::Local::now().format("%d/%m %H:%M").to_string()
}

impl Nucleo {
    fn novo(dir: PathBuf) -> Nucleo {
        let cfg_path = dir.join("config.toml");
        let hist_path = dir.join("historico.json");
        let historico = std::fs::read_to_string(&hist_path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        let log = Log::novo(dir.join("logs").join("otimiza-legal.log"));
        let mut n = Nucleo {
            log,
            medicao: Medicao::default(),
            gravador: None,
            inicio: None,
            sessoes_dir: dir.join("sessoes"),
            cfg: Config::carregar(&cfg_path),
            cfg_path,
            hist_path,
            sis: sistema::nativo(),
            diario: Diario::abrir(dir.join("diario.json")),
            ajustes: AjustesJogos::abrir(dir.join("ajustes_jogos.json")),
            medidor: Medidor::novo(),
            vigia: None,
            ativo: false,
            sessao_automatica: false,
            ignorar_pid: None,
            jogo: None,
            resultados: vec![],
            eventos: VecDeque::new(),
            historico,
        };
        n.log.info(&format!(
            "Otimiza Legal {} iniciado (administrador: {}, simulação: {})",
            env!("CARGO_PKG_VERSION"),
            if n.sis.admin() { "sim" } else { "não" },
            if n.sis.simulado() { "sim" } else { "não" }
        ));
        // Sobrou algo no diário? O app (ou o PC) fechou no meio de uma partida: desfaz tudo.
        if n.diario.pendentes() > 0 {
            let linhas = n.diario.reverter_tudo(n.sis.as_mut());
            n.log.aviso(&format!("Recuperação após fechamento inesperado:\n{}", linhas.join("\n")));
            n.registrar("Recuperação: o app fechou no meio de uma partida e desfez tudo", linhas);
        }
        n.medidor.atualizar();
        n
    }

    fn registrar(&mut self, titulo: &str, linhas: Vec<String>) {
        self.historico.insert(0, RegistroHist { quando: agora(), titulo: titulo.into(), linhas });
        self.historico.truncate(MAX_HISTORICO);
        if let Ok(t) = serde_json::to_string_pretty(&self.historico) {
            let _ = std::fs::write(&self.hist_path, t);
        }
    }

    fn jogo_cfg(&self) -> Option<otimiza_core::config::Jogo> {
        let j = self.jogo.as_ref()?;
        self.cfg.jogos.iter().find(|g| g.exe.eq_ignore_ascii_case(&j.exe)).cloned()
    }

    fn ids(&self) -> Vec<&'static str> {
        self.cfg.ligadas_para(self.jogo_cfg().as_ref())
    }

    fn previa(&mut self) -> Vec<ItemPrevia> {
        let procs = self.medidor.processos();
        let met = self.medidor.metricas();
        let ids = self.ids();
        let ctx = Contexto { jogo: self.jogo.as_ref(), processos: &procs, cfg: &self.cfg, ram_livre_pct: met.ram_livre_pct };
        motor::previa(&ids, self.sis.as_ref(), &ctx)
    }

    fn entrar(&mut self, automatico: bool) {
        self.iniciar_sessao(Tipo::Otimizada, automatico);
    }

    /// Liga o modo jogo. Na sessão de referência nada é alterado: só mede, para comparar depois.
    fn iniciar_sessao(&mut self, tipo: Tipo, automatico: bool) {
        if self.ativo {
            return;
        }
        let procs = self.medidor.processos();
        let met = self.medidor.metricas();
        let ids = if tipo == Tipo::Otimizada { self.ids() } else { vec![] };
        let ctx = Contexto { jogo: self.jogo.as_ref(), processos: &procs, cfg: &self.cfg, ram_livre_pct: met.ram_livre_pct };
        self.resultados = motor::aplicar(&ids, self.sis.as_mut(), &ctx, &mut self.diario);
        let mudou_plano = self.diario.mudancas().iter().any(|m| matches!(m, Mudanca::Plano { .. } | Mudanca::PlanoTemporario { .. }));
        let usa_plano = ids.iter().any(|i| *i == "plano_energia" || *i == "plano_maximo");
        let esperado = if mudou_plano || usa_plano { self.sis.plano_ativo().ok() } else { None };
        self.vigia = (tipo == Tipo::Otimizada).then(|| Vigia::novo(esperado));
        self.ativo = true;
        self.sessao_automatica = automatico;
        self.eventos.clear();

        let alvo = self.jogo.as_ref().map(|j| j.nome.clone()).unwrap_or_else(|| "sem jogo detectado".into());
        let perfil = self.jogo_cfg().filter(|j| !j.perfil.is_empty()).map(|j| j.perfil).unwrap_or_else(|| self.cfg.perfil.clone());
        let mut g = Gravador::novo(&alvo, tipo, &perfil, ids.iter().map(|s| s.to_string()).collect());
        let linhas: Vec<String> = self.resultados.iter().map(|r| format!("{}: {:?} — {}", r.nome, r.status, r.detalhe).to_lowercase()).collect();
        for l in &linhas {
            g.evento(l.clone());
        }
        self.gravador = Some(g);
        self.inicio = Some(Instant::now());

        let medindo = match self.jogo.as_ref().map(|j| j.pid) {
            Some(pid) => self.medicao.iniciar(pid, self.sis.admin()),
            None => "sem jogo detectado: FPS não será medido".into(),
        };
        let modo = if automatico { "automático" } else { "manual" };
        let titulo = match tipo {
            Tipo::Otimizada => format!("Modo jogo ligado ({modo}, perfil {perfil}) — {alvo}"),
            Tipo::Referencia => format!("Medição de referência, sem otimizar — {alvo}"),
        };
        self.log.info(&format!("{titulo}\n{}\n{medindo}", linhas.join("\n")));
        self.registrar(&titulo, linhas);
    }

    fn sair(&mut self, motivo: &str) {
        let linhas = self.diario.reverter_tudo(self.sis.as_mut());
        self.medicao.parar();
        if self.ativo || !linhas.is_empty() {
            let mut l = linhas;
            if let Some(g) = self.gravador.take() {
                let tipo = g.tipo();
                let s = g.finalizar(self.medicao.sessao().as_ref());
                let resumo = match &s.fps {
                    Some(f) => format!(
                        "partida de {} min: FPS médio {:.0}, 1% low {:.0}, {} travadas",
                        s.duracao_s / 60,
                        f.fps_medio,
                        f.fps_1_low,
                        f.travadas
                    ),
                    None => format!("partida de {} min, sem FPS medido ({})", s.duracao_s / 60, self.medicao.status()),
                };
                match sessao::salvar(&self.sessoes_dir, &s) {
                    Ok(p) => self.log.info(&format!("Sessão {:?} salva em {}: {resumo}", tipo, p.display())),
                    Err(e) => self.log.aviso(&format!("não foi possível salvar a sessão: {e}")),
                }
                l.insert(0, resumo);
            }
            l.extend(self.eventos.iter().map(|e| format!("[vigia {}] {}", e.hora, e.mensagem)));
            self.log.info(&format!("Modo jogo desligado — {motivo}\n{}", l.join("\n")));
            self.registrar(&format!("Modo jogo desligado — {motivo}"), l);
        }
        self.ativo = false;
        self.vigia = None;
        self.inicio = None;
        self.resultados.clear();
    }

    /// Uma rodada do laço: mede, detecta, liga/desliga sozinho e roda o vigia.
    fn tick(&mut self) -> Vec<Evento> {
        self.medidor.atualizar();
        let procs = self.medidor.processos();
        self.jogo = detector::detectar(&procs, &self.cfg.jogos);
        self.aprender_caminho();
        let pid = self.jogo.as_ref().map(|j| j.pid);
        if self.ignorar_pid.is_some() && self.ignorar_pid != pid {
            self.ignorar_pid = None;
        }
        if self.cfg.automatico {
            if pid.is_some() && !self.ativo && self.ignorar_pid.is_none() {
                self.entrar(true);
            } else if pid.is_none() && self.ativo && self.sessao_automatica {
                self.sair("o jogo fechou");
            }
        }
        let mut novos = Vec::new();
        if self.ativo {
            let met = self.medidor.metricas();
            if let Some(v) = self.vigia.as_mut() {
                novos = v.avaliar(INTERVALO_S, &met, &procs, self.jogo.as_ref(), &self.cfg, self.sis.as_mut(), &mut self.diario);
            }
            let t = self.inicio.map(|i| i.elapsed().as_secs() as u32).unwrap_or(0);
            let fps = self.medicao.agora();
            if let Some(g) = self.gravador.as_mut() {
                g.amostra(t, &met, fps.as_ref());
                for e in &novos {
                    g.evento(format!("[{}] {}", e.hora, e.mensagem));
                }
            }
            for e in &novos {
                self.log.info(&format!("vigia ({}): {}", e.regra, e.mensagem));
                self.eventos.push_front(e.clone());
            }
            self.eventos.truncate(50);
        }
        novos
    }

    /// Guarda o caminho do .exe do jogo na primeira vez que ele abre (usado pela análise da pasta).
    fn aprender_caminho(&mut self) {
        let Some(j) = self.jogo.clone() else { return };
        let Some(caminho) = j.caminho else { return };
        let mut mudou = false;
        for g in self.cfg.jogos.iter_mut() {
            if g.exe.eq_ignore_ascii_case(&j.exe) && g.caminho != caminho {
                g.caminho = caminho.clone();
                mudou = true;
            }
        }
        if mudou {
            let _ = self.cfg.salvar(&self.cfg_path);
        }
    }

    /// Informações do PC para a análise da pasta do jogo.
    fn ambiente(&self) -> Ambiente {
        let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        let docs = std::env::var_os("USERPROFILE").map(|u| PathBuf::from(u).join("Documents").join("My Games"));
        let caches = [
            ("DirectX", "D3DSCache"),
            ("NVIDIA DirectX", r"NVIDIA\DXCache"),
            ("NVIDIA OpenGL/Vulkan", r"NVIDIA\GLCache"),
            ("AMD DirectX", r"AMD\DxCache"),
            ("AMD DXC", r"AMD\DxcCache"),
            ("AMD Vulkan", r"AMD\VkCache"),
            ("Intel", r"Intel\ShaderCache"),
        ];
        Ambiente {
            discos: medidor::discos(),
            gpu: analise::detectar_gpu(self.sis.as_ref()),
            ram_total_mb: self.medidor.metricas().ram_total_mb,
            bases_config: local.iter().cloned().chain(docs).collect(),
            caches_shader: local
                .map(|l| caches.iter().map(|(n, p)| (n.to_string(), p.split('\\').fold(l.clone(), |acc, c| acc.join(c)))).collect())
                .unwrap_or_default(),
            hags: analise::ler_hags(self.sis.as_ref()),
        }
    }

    fn estado(&self) -> EstadoUi {
        EstadoUi {
            versao: env!("CARGO_PKG_VERSION"),
            cfg: self.cfg.clone(),
            perfil_equivalente: self.cfg.preset_equivalente(),
            catalogo: catalogo::OTIMIZACOES,
            regras: catalogo::REGRAS,
            presets: catalogo::PRESETS,
            metricas: self.medidor.metricas(),
            jogo: self.jogo.clone(),
            ativo: self.ativo,
            admin: self.sis.admin(),
            simulado: self.sis.simulado(),
            pendentes: self.diario.pendentes(),
            resultados: self.resultados.clone(),
            eventos: self.eventos.iter().cloned().collect(),
            historico: self.historico.clone(),
            fps: if self.ativo { self.medicao.agora() } else { None },
            fps_status: if self.ativo { self.medicao.status() } else { String::new() },
            sessao_tipo: self.gravador.as_ref().map(|g| g.tipo()),
            pasta_logs: self.log.caminho().and_then(|p| p.parent()).map(|p| p.display().to_string()).unwrap_or_default(),
        }
    }
}

type Compartilhado = Arc<Mutex<Nucleo>>;

fn trava(c: &Compartilhado) -> MutexGuard<'_, Nucleo> {
    c.lock().unwrap_or_else(|e| e.into_inner())
}

#[tauri::command]
fn estado(st: State<Compartilhado>) -> EstadoUi {
    trava(&st).estado()
}

#[tauri::command]
fn salvar_config(st: State<Compartilhado>, cfg: Config) -> Result<EstadoUi, String> {
    let mut n = trava(&st);
    n.cfg = cfg.normalizada();
    n.cfg.salvar(&n.cfg_path)?;
    Ok(n.estado())
}

#[tauri::command]
fn aplicar_preset(st: State<Compartilhado>, id: String) -> Result<EstadoUi, String> {
    let mut n = trava(&st);
    n.cfg.aplicar_preset(&id);
    n.cfg.salvar(&n.cfg_path)?;
    Ok(n.estado())
}

#[tauri::command]
fn previa(st: State<Compartilhado>) -> Vec<ItemPrevia> {
    trava(&st).previa()
}

#[tauri::command]
fn entrar_em_campo(st: State<Compartilhado>) -> EstadoUi {
    let mut n = trava(&st);
    n.ignorar_pid = None;
    n.entrar(false);
    n.estado()
}

#[tauri::command]
fn sair_do_modo_jogo(st: State<Compartilhado>) -> EstadoUi {
    let mut n = trava(&st);
    n.ignorar_pid = n.jogo.as_ref().map(|j| j.pid);
    n.sair("pelo botão");
    n.estado()
}

#[tauri::command]
fn medir_referencia(st: State<Compartilhado>) -> EstadoUi {
    let mut n = trava(&st);
    n.ignorar_pid = None;
    n.iniciar_sessao(Tipo::Referencia, false);
    n.estado()
}

#[tauri::command]
fn listar_sessoes(st: State<Compartilhado>) -> Vec<ResumoSessao> {
    sessao::listar(&trava(&st).sessoes_dir)
}

#[tauri::command]
fn ver_sessao(st: State<Compartilhado>, id: String) -> Result<Sessao, String> {
    sessao::carregar(&trava(&st).sessoes_dir, &id).ok_or_else(|| "sessão não encontrada".into())
}

#[tauri::command]
fn comparar_sessoes(st: State<Compartilhado>, referencia: String, otimizada: String) -> Result<Comparacao, String> {
    let n = trava(&st);
    let a = sessao::carregar(&n.sessoes_dir, &referencia).ok_or("sessão de referência não encontrada")?;
    let b = sessao::carregar(&n.sessoes_dir, &otimizada).ok_or("sessão otimizada não encontrada")?;
    let c = sessao::comparar(&a, &b);
    n.log.info(&format!("Comparação {} × {}: {}", a.id, b.id, c.veredito));
    Ok(c)
}

#[tauri::command]
fn apagar_sessao(st: State<Compartilhado>, id: String) -> Result<Vec<ResumoSessao>, String> {
    let n = trava(&st);
    sessao::apagar(&n.sessoes_dir, &id)?;
    Ok(sessao::listar(&n.sessoes_dir))
}

#[tauri::command]
fn ler_log(st: State<Compartilhado>) -> Vec<String> {
    trava(&st).log.ultimas(200)
}

#[tauri::command]
fn abrir_pasta_logs(st: State<Compartilhado>) -> Result<(), String> {
    let n = trava(&st);
    let pasta = n.log.caminho().and_then(|p| p.parent()).ok_or("pasta de logs indisponível")?.to_path_buf();
    let programa = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    std::process::Command::new(programa).arg(&pasta).spawn().map(|_| ()).map_err(|e| e.to_string())
}

#[tauri::command]
fn processos(st: State<Compartilhado>) -> Vec<ProcInfo> {
    let n = trava(&st);
    let mut v = n.medidor.processos();
    v.retain(|p| p.pid != 0 && !n.cfg.protegido(&p.nome));
    v.sort_by(|a, b| b.cpu_pct.total_cmp(&a.cpu_pct).then(b.ram_mb.cmp(&a.ram_mb)));
    v.dedup_by(|a, b| a.nome.eq_ignore_ascii_case(&b.nome));
    v.truncate(40);
    v
}

#[tauri::command]
fn limpar_historico(st: State<Compartilhado>) -> EstadoUi {
    let mut n = trava(&st);
    n.historico.clear();
    let _ = std::fs::remove_file(&n.hist_path);
    n.estado()
}

#[tauri::command]
fn reabrir_como_admin(app: AppHandle, st: State<Compartilhado>) -> Result<(), String> {
    {
        let mut n = trava(&st);
        n.sair("reabrindo como administrador");
        n.sis.reabrir_como_admin()?;
    }
    app.exit(0);
    Ok(())
}

fn nome_do_jogo(n: &Nucleo, exe: &Path) -> String {
    let arq = exe.file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    n.cfg
        .jogos
        .iter()
        .find(|g| g.exe.eq_ignore_ascii_case(&arq))
        .map(|g| g.nome.clone())
        .unwrap_or_else(|| exe.file_stem().map(|f| f.to_string_lossy().to_string()).unwrap_or_default())
}

#[tauri::command]
async fn analisar_jogo(st: State<'_, Compartilhado>, exe: String) -> Result<AnaliseJogo, String> {
    let exe = PathBuf::from(exe);
    if !exe.is_file() {
        return Err("arquivo do jogo não encontrado; escolha o .exe de novo".into());
    }
    // Pega o necessário com a trava e solta antes da parte pesada (ler pastas).
    let (nome, amb, ajustes) = {
        let n = trava(&st);
        (nome_do_jogo(&n, &exe), n.ambiente(), n.ajustes.clone())
    };
    tauri::async_runtime::spawn_blocking(move || analise::analisar(&nome, &exe, &amb, &ajustes))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
async fn aplicar_streaming(st: State<'_, Compartilhado>, exe: String, pool_mb: u32) -> Result<AnaliseJogo, String> {
    let exe_p = PathBuf::from(&exe);
    {
        let mut n = trava(&st);
        let nome = nome_do_jogo(&n, &exe_p);
        let amb = n.ambiente();
        let a = analise::analisar(&nome, &exe_p, &amb, &n.ajustes);
        let s = a.streaming.ok_or("este jogo não tem ajuste de streaming")?;
        if let Some(motivo) = s.bloqueado {
            return Err(motivo);
        }
        analise::aplicar_streaming(&exe_p, Path::new(&s.ini), pool_mb, &mut n.ajustes)?;
        n.registrar(
            &format!("Streaming de texturas ajustado — {nome}"),
            vec![format!("r.Streaming.PoolSize={pool_mb} e r.Streaming.LimitPoolSizeToVRAM=1 em {}", s.ini), "conteúdo original guardado para desfazer".into()],
        );
    }
    analisar_jogo(st, exe).await
}

#[tauri::command]
async fn desfazer_ajustes_jogo(st: State<'_, Compartilhado>, exe: String) -> Result<AnaliseJogo, String> {
    {
        let mut n = trava(&st);
        let exe_p = PathBuf::from(&exe);
        let nome = nome_do_jogo(&n, &exe_p);
        let chave = analise::chave_jogo(&exe_p);
        let Nucleo { ajustes, sis, .. } = &mut *n;
        let linhas = ajustes.desfazer(&chave, sis.as_mut());
        n.registrar(&format!("Ajustes do jogo desfeitos — {nome}"), linhas);
    }
    analisar_jogo(st, exe).await
}

#[tauri::command]
async fn escolher_exe(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog()
        .file()
        .set_title("Escolha o executável do jogo")
        .add_filter("Executável", &["exe"])
        .blocking_pick_file()
        .and_then(|f| f.into_path().ok())
        .map(|p| p.to_string_lossy().to_string())
}

fn mostrar(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            estado,
            salvar_config,
            aplicar_preset,
            previa,
            entrar_em_campo,
            sair_do_modo_jogo,
            processos,
            limpar_historico,
            reabrir_como_admin,
            analisar_jogo,
            aplicar_streaming,
            desfazer_ajustes_jogo,
            escolher_exe,
            medir_referencia,
            listar_sessoes,
            ver_sessao,
            comparar_sessoes,
            apagar_sessao,
            ler_log,
            abrir_pasta_logs
        ])
        .setup(|app| {
            let dir = app.path().app_config_dir().unwrap_or_else(|_| std::env::temp_dir().join("OtimizaLegal"));
            let _ = std::fs::create_dir_all(&dir);
            let nucleo: Compartilhado = Arc::new(Mutex::new(Nucleo::novo(dir)));
            app.manage(nucleo.clone());

            // Bandeja do sistema.
            let abrir = MenuItem::with_id(app, "abrir", "Abrir Otimiza Legal", true, None::<&str>)?;
            let desfazer = MenuItem::with_id(app, "desfazer", "Desfazer tudo agora", true, None::<&str>)?;
            let sair = MenuItem::with_id(app, "sair", "Sair (desfaz tudo antes)", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&abrir, &desfazer, &sair])?;
            let mut tray = TrayIconBuilder::with_id("principal")
                .tooltip("Otimiza Legal")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, ev| {
                    let st = app.state::<Compartilhado>();
                    match ev.id.as_ref() {
                        "abrir" => mostrar(app),
                        "desfazer" => {
                            let mut n = trava(&st);
                            n.ignorar_pid = n.jogo.as_ref().map(|j| j.pid);
                            n.sair("pela bandeja");
                            let _ = app.emit("estado", n.estado());
                        }
                        "sair" => app.exit(0),
                        _ => {}
                    }
                })
                .on_tray_icon_event(|tray, ev| {
                    if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = ev {
                        mostrar(tray.app_handle());
                    }
                });
            if let Some(icone) = app.default_window_icon() {
                tray = tray.icon(icone.clone());
            }
            tray.build(app)?;

            // Laço do vigia em segundo plano.
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(Duration::from_secs(INTERVALO_S as u64));
                let (novos, est) = {
                    let mut n = trava(&nucleo);
                    let novos = n.tick();
                    (novos, n.estado())
                };
                let _ = handle.emit("estado", est);
                if !novos.is_empty() {
                    let _ = handle.emit("eventos", novos);
                }
            });
            Ok(())
        })
        .on_window_event(|janela, ev| {
            // Fechar a janela só esconde: o app segue na bandeja cuidando da partida.
            if let WindowEvent::CloseRequested { api, .. } = ev {
                let _ = janela.hide();
                api.prevent_close();
            }
        })
        .build(tauri::generate_context!())
        .expect("erro ao iniciar o Otimiza Legal")
        .run(|app, ev| {
            if let RunEvent::Exit = ev {
                // Nunca sair deixando o PC alterado.
                if let Some(st) = app.try_state::<Compartilhado>() {
                    trava(&st).sair("o app foi fechado");
                }
            }
        });
}
