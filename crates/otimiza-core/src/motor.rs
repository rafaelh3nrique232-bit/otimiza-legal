//! Motor: transforma cada otimização ligada em ações, executa guardando o
//! estado anterior (Mudança) e sabe desfazer cada mudança.
//!
//! Fluxo: planejar() -> [Acao] -> executar() -> Option<Mudanca> -> diário.
//! A prévia usa o mesmo planejamento, só que sem executar nada.

use crate::catalogo;
use crate::config::Config;
use crate::detector::JogoDetectado;
use crate::diario::Diario;
use crate::medidor::ProcInfo;
use crate::sistema::{Prioridade, Raiz, Sistema, ValorReg};
use serde::{Deserialize, Serialize};

pub const PLANO_ALTO_DESEMPENHO: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
/// Modelo do plano "Desempenho Máximo" (escondido no Windows; precisa ser duplicado para usar).
pub const PLANO_MAXIMO_BASE: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const SERVICOS_EXTRAS: &[&str] = &["SysMain", "DiagTrack", "BITS", "MapsBroker"];
const DX_GLOBAL: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";
const IFEO: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options";
const INTERFACES: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
const SERVICOS_ATUALIZACAO: &[&str] = &["wuauserv", "UsoSvc", "DoSvc"];

pub struct Contexto<'a> {
    pub jogo: Option<&'a JogoDetectado>,
    pub processos: &'a [ProcInfo],
    pub cfg: &'a Config,
    pub ram_livre_pct: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Acao {
    Registro { raiz: Raiz, caminho: String, nome: String, valor: ValorReg },
    Plano { guid: String },
    Prioridade { pid: u32, processo: String, nova: Prioridade },
    PararServico { nome: String },
    LimparMemoria,
    PlanoMaximo,
    Suspender { pid: u32, processo: String },
}

/// Registro do que foi alterado, com o valor anterior — é o que permite desfazer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "tipo")]
pub enum Mudanca {
    Registro { raiz: Raiz, caminho: String, nome: String, anterior: Option<ValorReg> },
    Plano { anterior: String },
    Prioridade { pid: u32, processo: String, anterior: Prioridade },
    Servico { nome: String },
    /// Plano de energia trocado durante o jogo; `criado` = plano temporário que será apagado.
    PlanoTemporario { anterior: String, criado: Option<String> },
    Suspenso { pid: u32, processo: String },
    /// Arquivo de configuração de um jogo. `anterior` = conteúdo original (None = não existia).
    Arquivo { caminho: String, anterior: Option<String> },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Aplicado,
    Parcial,
    Nada,
    Pulado,
    Erro,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemResultado {
    pub id: String,
    pub nome: String,
    pub status: Status,
    pub detalhe: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ItemPrevia {
    pub id: String,
    pub nome: String,
    pub linhas: Vec<String>,
    /// Motivo de não aplicar (ex.: precisa de administrador).
    pub aviso: Option<String>,
}

fn nome_plano(guid: &str) -> &'static str {
    match guid {
        "381b4222-f694-41f0-9685-ff5bb260df2e" => "Equilibrado",
        "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c" => "Alto desempenho",
        "a1841308-3541-4fab-bc81-f71556f20b4a" => "Economia de energia",
        "e9a42b02-d5df-448d-aa00-03f14749eb61" => "Desempenho máximo",
        _ => "personalizado",
    }
}

/// Liga/atualiza uma opção dentro do texto "Chave=valor;Chave2=valor;" do DirectX, mantendo as outras.
pub fn definir_opcao_dx(atual: &str, chave: &str, valor: &str) -> String {
    let mut partes: Vec<(String, String)> = atual
        .split(';')
        .filter(|p| !p.trim().is_empty())
        .map(|p| match p.split_once('=') {
            Some((k, v)) => (k.trim().to_string(), v.trim().to_string()),
            None => (p.trim().to_string(), String::new()),
        })
        .collect();
    match partes.iter_mut().find(|(k, _)| k.eq_ignore_ascii_case(chave)) {
        Some(p) => p.1 = valor.to_string(),
        None => partes.push((chave.to_string(), valor.to_string())),
    }
    partes.iter().map(|(k, v)| format!("{k}={v};")).collect()
}

/// "Desempenho máximo" substitui o "Alto desempenho" quando os dois estão ligados.
pub fn resolver_conflitos<'a>(ids: &[&'a str]) -> Vec<&'a str> {
    let maximo = ids.contains(&"plano_maximo");
    ids.iter().copied().filter(|id| !(maximo && *id == "plano_energia")).collect()
}

fn reg(raiz: Raiz, caminho: &str, nome: &str, valor: ValorReg) -> Acao {
    Acao::Registro { raiz, caminho: caminho.into(), nome: nome.into(), valor }
}

/// Decide o que fazer para uma otimização. `Err` = não dá para aplicar agora (motivo).
pub fn planejar(id: &str, sis: &dyn Sistema, ctx: &Contexto) -> Result<Vec<Acao>, String> {
    let info = catalogo::otimizacao(id).ok_or_else(|| format!("otimização desconhecida: {id}"))?;
    if !info.disponivel {
        return Err("ainda não disponível nesta versão".into());
    }
    if info.precisa_admin && !sis.admin() {
        return Err("precisa abrir o app como administrador".into());
    }
    let acoes = match id {
        "plano_energia" => vec![Acao::Plano { guid: PLANO_ALTO_DESEMPENHO.into() }],
        "prioridade_jogo" => {
            let j = ctx.jogo.ok_or("nenhum jogo detectado")?;
            vec![reg(Raiz::Maquina, &format!("{IFEO}\\{}\\PerfOptions", j.exe), "CpuPriorityClass", ValorReg::Dword(3))]
        }
        "apps_segundo_plano" => {
            let lista: Vec<String> = ctx.cfg.apps_segundo_plano.iter().map(|s| s.to_lowercase()).collect();
            ctx.processos
                .iter()
                .filter(|p| lista.contains(&p.nome.to_lowercase()))
                .filter(|p| !ctx.cfg.protegido(&p.nome))
                .filter(|p| ctx.jogo.map(|j| j.pid != p.pid).unwrap_or(true))
                .map(|p| Acao::Prioridade { pid: p.pid, processo: p.nome.clone(), nova: Prioridade::AbaixoDoNormal })
                .collect()
        }
        "pausar_atualizacoes" => SERVICOS_ATUALIZACAO.iter().map(|s| Acao::PararServico { nome: s.to_string() }).collect(),
        "pausar_indexacao" => vec![Acao::PararServico { nome: "WSearch".into() }],
        "plano_maximo" => vec![Acao::PlanoMaximo],
        "servicos_extras" => SERVICOS_EXTRAS.iter().map(|s| Acao::PararServico { nome: s.to_string() }).collect(),
        "congelar_apps" => {
            let lista: Vec<String> = ctx.cfg.apps_congelar.iter().map(|s| s.to_lowercase()).collect();
            let meu = std::process::id();
            ctx.processos
                .iter()
                .filter(|p| lista.contains(&p.nome.to_lowercase()))
                .filter(|p| !ctx.cfg.protegido(&p.nome) && p.pid != meu)
                .filter(|p| ctx.jogo.map(|j| j.pid != p.pid && !j.exe.eq_ignore_ascii_case(&p.nome)).unwrap_or(true))
                .map(|p| Acao::Suspender { pid: p.pid, processo: p.nome.clone() })
                .collect()
        }
        "janela_flip" => {
            let atual = match sis.ler_registro(Raiz::Usuario, DX_GLOBAL, "DirectXUserGlobalSettings").ok().flatten() {
                Some(ValorReg::Texto(t)) => t,
                _ => String::new(),
            };
            vec![reg(Raiz::Usuario, DX_GLOBAL, "DirectXUserGlobalSettings", ValorReg::Texto(definir_opcao_dx(&atual, "SwapEffectUpgradeEnable", "1")))]
        }
        "transparencia" => vec![reg(
            Raiz::Usuario,
            r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
            "EnableTransparency",
            ValorReg::Dword(0),
        )],
        "memoria_espera" => {
            if ctx.ram_livre_pct < ctx.cfg.limites.ram_livre_min_pct {
                vec![Acao::LimparMemoria]
            } else {
                vec![]
            }
        }
        "notificacoes" => vec![reg(
            Raiz::Usuario,
            r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings",
            "NOC_GLOBAL_SETTING_TOASTS_ENABLED",
            ValorReg::Dword(0),
        )],
        "gpu_dedicada" => {
            let j = ctx.jogo.ok_or("nenhum jogo detectado")?;
            let caminho = j.caminho.clone().ok_or("não foi possível ler o caminho do jogo")?;
            vec![reg(Raiz::Usuario, r"Software\Microsoft\DirectX\UserGpuPreferences", &caminho, ValorReg::Texto("GpuPreference=2;".into()))]
        }
        "modo_jogo_dvr" => vec![
            reg(Raiz::Usuario, r"Software\Microsoft\GameBar", "AutoGameModeEnabled", ValorReg::Dword(1)),
            reg(Raiz::Usuario, r"System\GameConfigStore", "GameDVR_Enabled", ValorReg::Dword(0)),
            reg(Raiz::Usuario, r"Software\Microsoft\Windows\CurrentVersion\GameDVR", "AppCaptureEnabled", ValorReg::Dword(0)),
        ],
        "rede_nagle" => {
            let mut v = Vec::new();
            for sub in sis.subchaves(Raiz::Maquina, INTERFACES)? {
                let caminho = format!("{INTERFACES}\\{sub}");
                let ativa = matches!(
                    sis.ler_registro(Raiz::Maquina, &caminho, "DhcpIPAddress").ok().flatten(),
                    Some(ValorReg::Texto(ip)) if !ip.is_empty() && ip != "0.0.0.0"
                );
                if ativa {
                    v.push(reg(Raiz::Maquina, &caminho, "TcpAckFrequency", ValorReg::Dword(1)));
                    v.push(reg(Raiz::Maquina, &caminho, "TCPNoDelay", ValorReg::Dword(1)));
                }
            }
            v
        }
        _ => return Err("sem implementação".into()),
    };
    Ok(acoes)
}

/// Executa uma ação. Devolve a mudança feita, ou `None` se já estava como queríamos.
pub fn executar(acao: &Acao, sis: &mut dyn Sistema) -> Result<Option<Mudanca>, String> {
    match acao {
        Acao::Registro { raiz, caminho, nome, valor } => {
            let anterior = sis.ler_registro(*raiz, caminho, nome)?;
            if anterior.as_ref() == Some(valor) {
                return Ok(None);
            }
            sis.gravar_registro(*raiz, caminho, nome, valor)?;
            Ok(Some(Mudanca::Registro { raiz: *raiz, caminho: caminho.clone(), nome: nome.clone(), anterior }))
        }
        Acao::Plano { guid } => {
            let anterior = sis.plano_ativo()?;
            if anterior.eq_ignore_ascii_case(guid) {
                return Ok(None);
            }
            sis.definir_plano(guid)?;
            Ok(Some(Mudanca::Plano { anterior }))
        }
        Acao::Prioridade { pid, processo, nova } => {
            let anterior = sis.prioridade(*pid)?;
            if anterior == *nova {
                return Ok(None);
            }
            sis.definir_prioridade(*pid, *nova)?;
            Ok(Some(Mudanca::Prioridade { pid: *pid, processo: processo.clone(), anterior }))
        }
        Acao::PararServico { nome } => {
            if !sis.servico_rodando(nome)? {
                return Ok(None);
            }
            sis.parar_servico(nome)?;
            Ok(Some(Mudanca::Servico { nome: nome.clone() }))
        }
        Acao::LimparMemoria => {
            sis.limpar_memoria_espera()?;
            Ok(None)
        }
        Acao::PlanoMaximo => {
            let anterior = sis.plano_ativo()?;
            match sis.duplicar_plano(PLANO_MAXIMO_BASE) {
                Ok(novo) => {
                    if let Err(e) = sis.definir_plano(&novo) {
                        let _ = sis.apagar_plano(&novo);
                        return Err(e);
                    }
                    Ok(Some(Mudanca::PlanoTemporario { anterior, criado: Some(novo) }))
                }
                // Alguns notebooks bloqueiam o Desempenho Máximo: usa o Alto desempenho.
                Err(_) => {
                    if anterior.eq_ignore_ascii_case(PLANO_ALTO_DESEMPENHO) {
                        return Ok(None);
                    }
                    sis.definir_plano(PLANO_ALTO_DESEMPENHO)?;
                    Ok(Some(Mudanca::PlanoTemporario { anterior, criado: None }))
                }
            }
        }
        Acao::Suspender { pid, processo } => {
            sis.suspender(*pid)?;
            Ok(Some(Mudanca::Suspenso { pid: *pid, processo: processo.clone() }))
        }
    }
}

pub fn reverter(m: &Mudanca, sis: &mut dyn Sistema) -> Result<(), String> {
    match m {
        Mudanca::Registro { raiz, caminho, nome, anterior: None } => sis.apagar_registro(*raiz, caminho, nome),
        Mudanca::Registro { raiz, caminho, nome, anterior: Some(v) } => sis.gravar_registro(*raiz, caminho, nome, v),
        Mudanca::Plano { anterior } => sis.definir_plano(anterior),
        Mudanca::Prioridade { pid, anterior, .. } => sis.definir_prioridade(*pid, *anterior),
        Mudanca::Servico { nome } => sis.iniciar_servico(nome),
        Mudanca::PlanoTemporario { anterior, criado } => {
            sis.definir_plano(anterior)?;
            match criado {
                Some(g) => sis.apagar_plano(g),
                None => Ok(()),
            }
        }
        Mudanca::Suspenso { pid, .. } => sis.retomar(*pid),
        Mudanca::Arquivo { caminho, anterior: Some(txt) } => std::fs::write(caminho, txt).map_err(|e| format!("{caminho}: {e}")),
        Mudanca::Arquivo { caminho, anterior: None } => match std::fs::remove_file(caminho) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{caminho}: {e}")),
        },
    }
}

pub fn descrever_mudanca(m: &Mudanca) -> String {
    match m {
        Mudanca::Registro { nome, anterior, .. } => match anterior {
            None => format!("registro {nome} removido"),
            Some(v) => format!("registro {nome} voltou para {v}"),
        },
        Mudanca::Plano { anterior } => format!("plano de energia voltou para {}", nome_plano(anterior)),
        Mudanca::Prioridade { processo, anterior, .. } => format!("{processo} voltou para prioridade {}", anterior.nome()),
        Mudanca::Servico { nome } => format!("serviço {nome} ligado de novo"),
        Mudanca::PlanoTemporario { anterior, criado } => format!(
            "plano de energia voltou para {}{}",
            nome_plano(anterior),
            if criado.is_some() { " (plano temporário apagado)" } else { "" }
        ),
        Mudanca::Suspenso { processo, .. } => format!("{processo} descongelado"),
        Mudanca::Arquivo { caminho, anterior } => {
            let arq = caminho.rsplit(['\\', '/']).next().unwrap_or(caminho);
            if anterior.is_some() { format!("{arq} voltou ao conteúdo original") } else { format!("{arq} criado pelo app foi removido") }
        }
    }
}

fn raiz_txt(r: Raiz) -> &'static str {
    match r {
        Raiz::Usuario => "HKCU",
        Raiz::Maquina => "HKLM",
    }
}

/// Uma linha "atual → novo" para a prévia, lendo o valor atual do sistema.
pub fn descrever_acao(acao: &Acao, sis: &dyn Sistema) -> String {
    match acao {
        Acao::Registro { raiz, caminho, nome, valor } => {
            let atual = match sis.ler_registro(*raiz, caminho, nome) {
                Ok(Some(v)) => v.to_string(),
                Ok(None) => "não existe".into(),
                Err(_) => "não foi possível ler".into(),
            };
            let curto = caminho.rsplit('\\').next().unwrap_or(caminho);
            format!("{}\\…\\{curto} › {nome}: {atual} → {valor}", raiz_txt(*raiz))
        }
        Acao::Plano { guid } => {
            let atual = sis.plano_ativo().map(|g| nome_plano(&g).to_string()).unwrap_or_else(|_| "desconhecido".into());
            format!("Plano de energia: {atual} → {}", nome_plano(guid))
        }
        Acao::Prioridade { pid, processo, nova } => {
            let atual = sis.prioridade(*pid).map(|p| p.nome().to_string()).unwrap_or_else(|_| "sem acesso".into());
            format!("{processo} (pid {pid}): prioridade {atual} → {}", nova.nome())
        }
        Acao::PararServico { nome } => match sis.servico_rodando(nome) {
            Ok(true) => format!("Serviço {nome}: rodando → pausado"),
            Ok(false) => format!("Serviço {nome}: já está parado (nada a fazer)"),
            Err(_) => format!("Serviço {nome}: estado desconhecido → pausado"),
        },
        Acao::LimparMemoria => "Esvaziar a memória em espera uma vez".into(),
        Acao::PlanoMaximo => {
            let atual = sis.plano_ativo().map(|g| nome_plano(&g).to_string()).unwrap_or_else(|_| "desconhecido".into());
            format!("Plano de energia: {atual} → Desempenho máximo (criado só durante o jogo e apagado depois)")
        }
        Acao::Suspender { pid, processo } => format!("{processo} (pid {pid}): congelado até o fim da partida"),
    }
}

pub fn previa(ids: &[&str], sis: &dyn Sistema, ctx: &Contexto) -> Vec<ItemPrevia> {
    resolver_conflitos(ids)
        .iter()
        .filter_map(|id| catalogo::otimizacao(id).map(|i| (id, i)))
        .map(|(id, info)| match planejar(id, sis, ctx) {
            Ok(acoes) => ItemPrevia {
                id: id.to_string(),
                nome: info.nome.into(),
                linhas: if acoes.is_empty() {
                    vec!["Nada a mudar agora.".into()]
                } else {
                    acoes.iter().map(|a| descrever_acao(a, sis)).collect()
                },
                aviso: (!info.observacao.is_empty()).then(|| info.observacao.to_string()),
            },
            Err(motivo) => ItemPrevia { id: id.to_string(), nome: info.nome.into(), linhas: vec![], aviso: Some(motivo) },
        })
        .collect()
}

/// Aplica uma lista de otimizações, registrando cada mudança no diário antes de seguir.
pub fn aplicar(ids: &[&str], sis: &mut dyn Sistema, ctx: &Contexto, diario: &mut Diario) -> Vec<ItemResultado> {
    let mut out = Vec::new();
    for id in &resolver_conflitos(ids) {
        let nome = catalogo::otimizacao(id).map(|i| i.nome).unwrap_or(id).to_string();
        let acoes = match planejar(id, &*sis, ctx) {
            Ok(a) => a,
            Err(motivo) => {
                out.push(ItemResultado { id: id.to_string(), nome, status: Status::Pulado, detalhe: motivo });
                continue;
            }
        };
        let (mut feitas, mut erros) = (0, Vec::new());
        for a in &acoes {
            match executar(a, sis) {
                Ok(Some(m)) => {
                    diario.registrar(m);
                    feitas += 1;
                }
                Ok(None) => {
                    if matches!(a, Acao::LimparMemoria) {
                        feitas += 1;
                    }
                }
                Err(e) => erros.push(e),
            }
        }
        let (status, detalhe) = match (feitas, erros.len()) {
            (_, 0) if feitas > 0 => (Status::Aplicado, format!("{feitas} ajuste(s)")),
            (0, 0) if acoes.is_empty() => (Status::Nada, match *id {
                "apps_segundo_plano" => "nenhum app da sua lista está aberto",
                "memoria_espera" => "RAM livre acima do limite, não precisou",
                "rede_nagle" => "nenhuma placa de rede ativa encontrada",
                _ => "nada a fazer agora",
            }.to_string()),
            (0, 0) => (Status::Nada, "já estava otimizado".to_string()),
            (0, _) => (Status::Erro, erros.join("; ")),
            _ => (Status::Parcial, format!("{feitas} ajuste(s); falhas: {}", erros.join("; "))),
        };
        out.push(ItemResultado { id: id.to_string(), nome, status, detalhe });
    }
    out
}
