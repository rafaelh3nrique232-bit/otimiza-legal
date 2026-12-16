//! Testes de ponta a ponta com o sistema simulado.

use crate::catalogo;
use crate::config::{Config, ModoRegra};
use crate::detector::JogoDetectado;
use crate::diario::Diario;
use crate::medidor::{Metricas, ProcInfo};
use crate::motor::{self, Contexto, Status, PLANO_ALTO_DESEMPENHO};
use crate::sistema::simulado::Simulado;
use crate::sistema::{Prioridade, Raiz, Sistema, ValorReg};
use crate::vigia::{Nivel, Vigia};

const IFACE: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces\{abc}";

fn sistema_base() -> Simulado {
    let mut s = Simulado::novo();
    s.registro.insert((Raiz::Maquina, IFACE.to_lowercase(), "dhcpipaddress".into()), ValorReg::Texto("192.168.0.10".into()));
    // Valor que o usuário já tinha: precisa voltar igual.
    s.registro.insert(
        (Raiz::Usuario, r"software\microsoft\gamebar".into(), "autogamemodeenabled".into()),
        ValorReg::Dword(0),
    );
    s
}

fn procs() -> Vec<ProcInfo> {
    let p = |pid, nome: &str, cpu| ProcInfo { pid, nome: nome.into(), exe: Some(format!("C:\\X\\{nome}")), cpu_pct: cpu, ram_mb: 500, disco_mb_s: 0.0 };
    vec![p(10, "cs2.exe", 40.0), p(20, "chrome.exe", 3.0), p(30, "OneDrive.exe", 1.0), p(40, "vgc.exe", 1.0), p(50, "Discord.exe", 2.0)]
}

fn jogo() -> JogoDetectado {
    JogoDetectado { nome: "CS2".into(), exe: "cs2.exe".into(), pid: 10, caminho: Some("C:\\X\\cs2.exe".into()), perfil: String::new() }
}

fn prioridades(s: &Simulado) -> Vec<Prioridade> {
    [10, 20, 30, 40, 50].iter().map(|p| s.prioridade(*p).unwrap()).collect()
}

fn competitivo() -> Config {
    let mut c = Config::default();
    c.aplicar_preset("competitivo");
    // Coloca um anti-cheat e um protegido na lista de apps para provar que são ignorados.
    c.apps_segundo_plano.push("vgc.exe".into());
    c.apps_segundo_plano.push("Discord.exe".into());
    c
}

#[test]
fn aplicar_e_reverter_volta_tudo_ao_original() {
    let mut s = sistema_base();
    let original = s.clone();
    let cfg = competitivo();
    let (ps, j) = (procs(), jogo());
    let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 10.0 };
    let mut d = Diario::em_memoria();

    let ids = cfg.ligadas_para(None);
    let r = motor::aplicar(&ids, &mut s, &ctx, &mut d);
    assert!(r.iter().all(|i| !matches!(i.status, Status::Erro)), "{r:?}");

    assert_eq!(s.plano, PLANO_ALTO_DESEMPENHO);
    assert_eq!(s.prioridade(20).unwrap(), Prioridade::AbaixoDoNormal);
    assert!(!s.servicos["wuauserv"]);
    assert_eq!(s.limpezas_memoria, 1);
    assert_eq!(
        s.ler_registro(Raiz::Maquina, IFACE, "TCPNoDelay").unwrap(),
        Some(ValorReg::Dword(1))
    );

    let linhas = d.reverter_tudo(&mut s);
    assert!(!linhas.is_empty());
    assert_eq!(d.pendentes(), 0);
    assert_eq!(s.registro, original.registro);
    assert_eq!(s.plano, original.plano);
    assert_eq!(s.servicos, original.servicos);
    assert_eq!(prioridades(&s), prioridades(&original));
}

#[test]
fn nunca_mexe_no_jogo_nem_em_anticheat_nem_em_protegidos() {
    let mut s = sistema_base();
    let cfg = competitivo();
    let (ps, j) = (procs(), jogo());
    let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 50.0 };
    let mut d = Diario::em_memoria();
    motor::aplicar(&cfg.ligadas_para(None), &mut s, &ctx, &mut d);
    for pid in [10, 40, 50] {
        assert!(!s.prioridades.contains_key(&pid), "pid {pid} foi alterado");
    }
    // Prioridade do jogo vai pelo registro (IFEO), sem abrir o processo.
    assert_eq!(
        s.ler_registro(Raiz::Maquina, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Image File Execution Options\cs2.exe\PerfOptions", "CpuPriorityClass").unwrap(),
        Some(ValorReg::Dword(3))
    );
}

#[test]
fn sem_admin_pula_o_que_precisa_e_aplica_o_resto() {
    let mut s = sistema_base();
    s.admin = false;
    let cfg = competitivo();
    let (ps, j) = (procs(), jogo());
    let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 10.0 };
    let mut d = Diario::em_memoria();
    let r = motor::aplicar(&cfg.ligadas_para(None), &mut s, &ctx, &mut d);
    for item in &r {
        let info = catalogo::otimizacao(&item.id).unwrap();
        if info.precisa_admin {
            assert!(matches!(item.status, Status::Pulado), "{} devia ser pulado", item.id);
        } else {
            assert!(!matches!(item.status, Status::Pulado | Status::Erro), "{} falhou: {}", item.id, item.detalhe);
        }
    }
    assert_eq!(s.limpezas_memoria, 0);
}

#[test]
fn diario_sobrevive_a_queda_e_reverte_no_proximo_inicio() {
    let dir = std::env::temp_dir().join(format!("otimiza-teste-{}", std::process::id()));
    let arq = dir.join("diario.json");
    let _ = std::fs::remove_file(&arq);
    let mut s = sistema_base();
    let original = s.clone();
    let cfg = competitivo();
    let (ps, j) = (procs(), jogo());
    {
        let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 50.0 };
        let mut d = Diario::abrir(arq.clone());
        motor::aplicar(&cfg.ligadas_para(None), &mut s, &ctx, &mut d);
        assert!(d.pendentes() > 0);
        // "PC desligou": o diário sai de escopo sem reverter.
    }
    let mut d = Diario::abrir(arq.clone());
    assert!(d.pendentes() > 0, "diário não foi gravado em disco");
    d.reverter_tudo(&mut s);
    assert_eq!(s.registro, original.registro);
    assert_eq!(Diario::abrir(arq).pendentes(), 0);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn falha_ao_reverter_fica_guardada_para_nova_tentativa() {
    let mut s = sistema_base();
    let cfg = competitivo();
    let (ps, j) = (procs(), jogo());
    let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 50.0 };
    let mut d = Diario::em_memoria();
    motor::aplicar(&cfg.ligadas_para(None), &mut s, &ctx, &mut d);
    s.admin = false; // reabriu sem administrador
    d.reverter_tudo(&mut s);
    assert!(d.pendentes() > 0);
    s.admin = true;
    d.reverter_tudo(&mut s);
    assert_eq!(d.pendentes(), 0);
}

#[test]
fn previa_nao_altera_nada() {
    let s = sistema_base();
    let antes = s.clone();
    let cfg = competitivo();
    let (ps, j) = (procs(), jogo());
    let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 10.0 };
    let p = motor::previa(&cfg.ligadas_para(None), &s, &ctx);
    assert_eq!(s, antes);
    let plano = p.iter().find(|i| i.id == "plano_energia").unwrap();
    assert_eq!(plano.linhas[0], "Plano de energia: Equilibrado → Alto desempenho");
    let gm = p.iter().find(|i| i.id == "modo_jogo_dvr").unwrap();
    assert!(gm.linhas[0].ends_with("AutoGameModeEnabled: 0 → 1"), "{}", gm.linhas[0]);
}

fn rodar_vigia(modo: ModoRegra, segundos: u32) -> (Simulado, Vec<crate::vigia::Evento>) {
    let mut s = sistema_base();
    let mut cfg = Config::default();
    cfg.vigia.insert("app_pesado".into(), modo);
    let mut ps = procs();
    ps[1].cpu_pct = 25.0; // chrome pesado
    ps[0].cpu_pct = 90.0; // o jogo pode usar o quanto quiser
    let j = jogo();
    let mut v = Vigia::novo(None);
    let mut d = Diario::em_memoria();
    let mut eventos = Vec::new();
    for _ in 0..(segundos / 2) {
        eventos.extend(v.avaliar(2, &Metricas::default(), &ps, Some(&j), &cfg, &mut s, &mut d));
    }
    (s, eventos)
}

#[test]
fn vigia_corrige_app_pesado_depois_do_tempo_limite() {
    let (s, ev) = rodar_vigia(ModoRegra::Corrigir, 10);
    assert!(ev.is_empty(), "agiu cedo demais");
    assert_eq!(s.prioridade(20).unwrap(), Prioridade::Normal);

    let (s, ev) = rodar_vigia(ModoRegra::Corrigir, 30);
    assert_eq!(ev.len(), 1, "deve agir uma vez só: {ev:?}");
    assert_eq!(ev[0].nivel, Nivel::Corrigido);
    assert_eq!(s.prioridade(20).unwrap(), Prioridade::AbaixoDoNormal);
    assert!(!s.prioridades.contains_key(&10), "o vigia mexeu no jogo");
}

#[test]
fn vigia_respeita_modo_avisar_e_desligado() {
    let (s, ev) = rodar_vigia(ModoRegra::Avisar, 30);
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].nivel, Nivel::Aviso);
    assert_eq!(s.prioridade(20).unwrap(), Prioridade::Normal);

    let (s, ev) = rodar_vigia(ModoRegra::Desligado, 30);
    assert!(ev.is_empty());
    assert_eq!(s.prioridade(20).unwrap(), Prioridade::Normal);
}

#[test]
fn vigia_reaplica_plano_trocado() {
    let mut s = sistema_base();
    s.plano = PLANO_ALTO_DESEMPENHO.into();
    let cfg = Config::default();
    let mut v = Vigia::novo(Some(PLANO_ALTO_DESEMPENHO.into()));
    let mut d = Diario::em_memoria();
    s.plano = "381b4222-f694-41f0-9685-ff5bb260df2e".into(); // outro programa trocou
    let ev = v.avaliar(2, &Metricas::default(), &[], None, &cfg, &mut s, &mut d);
    assert_eq!(s.plano, PLANO_ALTO_DESEMPENHO);
    assert_eq!(ev[0].nivel, Nivel::Corrigido);
}

#[test]
fn vigia_disco_disputado_baixa_prioridade_e_respeita_protegidos() {
    let mut s = sistema_base();
    let cfg = Config::default();
    let mut ps = procs();
    ps[2].disco_mb_s = 120.0; // OneDrive sincronizando
    ps[0].disco_mb_s = 300.0; // o jogo carregando texturas: liberado
    ps.push(ProcInfo { pid: 60, nome: "MsMpEng.exe".into(), exe: None, cpu_pct: 1.0, ram_mb: 200, disco_mb_s: 90.0 });
    let j = jogo();
    let mut v = Vigia::novo(None);
    let mut d = Diario::em_memoria();
    let mut ev = Vec::new();
    for _ in 0..6 {
        ev.extend(v.avaliar(2, &Metricas::default(), &ps, Some(&j), &cfg, &mut s, &mut d));
    }
    let disco: Vec<_> = ev.iter().filter(|e| e.regra == "disco_disputado").collect();
    assert_eq!(disco.len(), 2, "{disco:?}");
    assert_eq!(s.prioridade(30).unwrap(), Prioridade::Ociosa);
    assert!(!s.prioridades.contains_key(&60), "mexeu no antivírus");
    assert!(!s.prioridades.contains_key(&10), "mexeu no jogo");
    assert!(disco.iter().any(|e| e.mensagem.contains("antivírus")));
    // Ao sair, a prioridade do OneDrive volta.
    d.reverter_tudo(&mut s);
    assert_eq!(s.prioridade(30).unwrap(), Prioridade::Normal);
}

#[test]
fn pausar_indexacao_para_e_religa_o_wsearch() {
    let mut s = sistema_base();
    s.servicos.insert("WSearch".into(), true);
    let cfg = Config::default();
    let ps = procs();
    let ctx = Contexto { jogo: None, processos: &ps, cfg: &cfg, ram_livre_pct: 50.0 };
    let mut d = Diario::em_memoria();
    motor::aplicar(&["pausar_indexacao"], &mut s, &ctx, &mut d);
    assert!(!s.servicos["WSearch"]);
    d.reverter_tudo(&mut s);
    assert!(s.servicos["WSearch"]);
}

#[test]
fn turbo_aplica_tudo_e_reverte_ao_original() {
    let mut s = sistema_base();
    s.servicos.insert("SysMain".into(), true);
    s.servicos.insert("DiagTrack".into(), true);
    s.servicos.insert("BITS".into(), false);
    s.registro.insert(
        (Raiz::Usuario, r"software\microsoft\directx\usergpupreferences".into(), "directxuserglobalsettings".into()),
        ValorReg::Texto("VRROptimizeEnable=0;".into()),
    );
    let original = s.clone();
    let mut cfg = Config::default();
    cfg.aplicar_preset("turbo");
    cfg.apps_congelar = vec!["chrome.exe".into(), "vgc.exe".into(), "cs2.exe".into()];
    let (ps, j) = (procs(), jogo());
    let ctx = Contexto { jogo: Some(&j), processos: &ps, cfg: &cfg, ram_livre_pct: 10.0 };
    let mut d = Diario::em_memoria();
    let r = motor::aplicar(&cfg.ligadas_para(None), &mut s, &ctx, &mut d);
    assert!(r.iter().all(|i| !matches!(i.status, Status::Erro)), "{r:?}");
    // Desempenho Máximo substitui o Alto desempenho.
    assert!(!r.iter().any(|i| i.id == "plano_energia"));
    assert_eq!(s.planos_criados.len(), 1);
    assert_eq!(s.plano, s.planos_criados[0]);
    // Congela só o chrome: nunca o anti-cheat nem o jogo.
    assert_eq!(s.suspensos.iter().copied().collect::<Vec<_>>(), vec![20]);
    assert!(!s.servicos["SysMain"] && !s.servicos["DiagTrack"]);
    assert_eq!(
        s.ler_registro(Raiz::Usuario, r"Software\Microsoft\DirectX\UserGpuPreferences", "DirectXUserGlobalSettings").unwrap(),
        Some(ValorReg::Texto("VRROptimizeEnable=0;SwapEffectUpgradeEnable=1;".into()))
    );

    d.reverter_tudo(&mut s);
    assert_eq!(d.pendentes(), 0);
    assert!(s.planos_criados.is_empty(), "plano temporário não foi apagado");
    assert!(s.suspensos.is_empty(), "app ficou congelado");
    assert_eq!(s.registro, original.registro);
    assert_eq!(s.plano, original.plano);
    assert_eq!(s.servicos, original.servicos);
}

#[test]
fn plano_maximo_bloqueado_usa_alto_desempenho() {
    let mut s = sistema_base();
    s.sem_plano_maximo = true;
    let original = s.plano.clone();
    let cfg = Config::default();
    let ps = procs();
    let ctx = Contexto { jogo: None, processos: &ps, cfg: &cfg, ram_livre_pct: 50.0 };
    let mut d = Diario::em_memoria();
    motor::aplicar(&["plano_maximo"], &mut s, &ctx, &mut d);
    assert_eq!(s.plano, PLANO_ALTO_DESEMPENHO);
    d.reverter_tudo(&mut s);
    assert_eq!(s.plano, original);
}

#[test]
fn opcao_dx_preserva_as_outras() {
    assert_eq!(motor::definir_opcao_dx("", "SwapEffectUpgradeEnable", "1"), "SwapEffectUpgradeEnable=1;");
    assert_eq!(
        motor::definir_opcao_dx("SwapEffectUpgradeEnable=0;AutoHDREnable=1;", "SwapEffectUpgradeEnable", "1"),
        "SwapEffectUpgradeEnable=1;AutoHDREnable=1;"
    );
}
