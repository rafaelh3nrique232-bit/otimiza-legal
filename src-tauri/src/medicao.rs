//! Roda o PresentMon (Intel, MIT) apontado para o processo do jogo e alimenta o
//! coletor de FPS com o CSV que ele escreve na saída padrão.
//! O PresentMon vai junto no instalador, ao lado do otimiza-legal.exe.

use otimiza_core::fps::{ColetorFps, Estatisticas};
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};

const SESSAO_ETW: &str = "OtimizaLegal";

#[derive(Default)]
pub struct Medicao {
    coletor: Arc<Mutex<ColetorFps>>,
    erros: Arc<Mutex<Vec<String>>>,
    filho: Option<Child>,
    status: Arc<Mutex<String>>,
}

fn travar<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Onde está o PresentMon. `OTIMIZA_PRESENTMON` permite testar com outro programa.
fn caminho_presentmon() -> Option<(PathBuf, bool)> {
    if let Some(p) = std::env::var_os("OTIMIZA_PRESENTMON") {
        return Some((PathBuf::from(p), true));
    }
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    ["presentmon.exe", "presentmon-x86_64-pc-windows-msvc.exe"]
        .iter()
        .map(|n| dir.join(n))
        .find(|p| p.is_file())
        .map(|p| (p, false))
}

fn comando(exe: &PathBuf) -> Command {
    #[allow(unused_mut)]
    let mut c = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sem janela de console
    }
    c
}

impl Medicao {
    pub fn status(&self) -> String {
        travar(&self.status).clone()
    }

    fn definir_status(&self, s: &str) {
        *travar(&self.status) = s.to_string();
    }

    /// Começa a medir o FPS do processo `pid`. Devolve uma linha para o log.
    pub fn iniciar(&mut self, pid: u32, admin: bool) -> String {
        self.parar();
        *travar(&self.coletor) = ColetorFps::novo();
        travar(&self.erros).clear();
        let Some((exe, teste)) = caminho_presentmon() else {
            let m = "PresentMon não encontrado ao lado do app: FPS não será medido nesta partida.";
            self.definir_status(m);
            return m.into();
        };
        let mut cmd = comando(&exe);
        cmd.args([
            "--process_id",
            &pid.to_string(),
            "--output_stdout",
            "--no_console_stats",
            "--stop_existing_session",
            "--session_name",
            SESSAO_ETW,
            "--terminate_on_proc_exit",
            "--no_track_input",
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        let mut filho = match cmd.spawn() {
            Ok(f) => f,
            Err(e) => {
                let m = format!("não foi possível iniciar o PresentMon: {e}");
                self.definir_status(&m);
                return m;
            }
        };
        self.definir_status("aguardando os quadros do jogo…");

        if let Some(err) = filho.stderr.take() {
            let erros = self.erros.clone();
            std::thread::spawn(move || {
                for l in BufReader::new(err).lines().map_while(Result::ok).take(50) {
                    travar(&erros).push(l);
                }
            });
        }
        if let Some(out) = filho.stdout.take() {
            let (coletor, status, erros) = (self.coletor.clone(), self.status.clone(), self.erros.clone());
            std::thread::spawn(move || {
                let mut avisou = false;
                for l in BufReader::new(out).lines().map_while(Result::ok) {
                    let mut c = travar(&coletor);
                    c.linha(&l);
                    if !avisou && c.tem_dados() {
                        avisou = true;
                        *travar(&status) = "medindo".into();
                    }
                }
                // Terminou: jogo fechou, ou o PresentMon não conseguiu medir.
                let sem_dados = !travar(&coletor).tem_dados();
                std::thread::sleep(std::time::Duration::from_millis(300));
                let erro = travar(&erros).iter().find(|l| !l.trim().is_empty()).cloned().unwrap_or_default();
                *travar(&status) = if !sem_dados {
                    "medição encerrada".into()
                } else if !admin {
                    "FPS não medido: abra o Otimiza Legal como administrador para medir FPS.".into()
                } else if !erro.is_empty() {
                    format!("FPS não medido: {erro}")
                } else {
                    "FPS não medido: o jogo não enviou quadros (ele estava aberto e na tela?).".into()
                };
            });
        }
        self.filho = Some(filho);
        let modo = if teste { " (modo de teste)" } else { "" };
        format!("medição de FPS iniciada no processo {pid}{modo} com {}", exe.display())
    }

    pub fn parar(&mut self) {
        if let Some(mut f) = self.filho.take() {
            let _ = f.kill();
            let _ = f.wait();
            // Matar o processo não fecha a sessão de rastreamento do Windows: fecha aqui.
            if let Some((exe, false)) = caminho_presentmon() {
                let _ = comando(&exe)
                    .args(["--terminate_existing_session", "--session_name", SESSAO_ETW])
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
            }
        }
    }

    pub fn agora(&self) -> Option<Estatisticas> {
        let c = travar(&self.coletor);
        c.tem_dados().then(|| c.agora())
    }

    pub fn sessao(&self) -> Option<Estatisticas> {
        let c = travar(&self.coletor);
        c.tem_dados().then(|| c.sessao())
    }
}

impl Drop for Medicao {
    fn drop(&mut self) {
        self.parar();
    }
}
