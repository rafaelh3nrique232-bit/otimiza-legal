//! Log em texto (otimiza-legal.log): tudo o que o app faz, com data e hora.
//! Fica na pasta de logs, que o usuário abre pelo botão "Abrir pasta de logs".
//! Passando de 2 MB, o arquivo atual vira ".1.log" e começa um novo.

use std::io::Write;
use std::path::PathBuf;

const MAX_BYTES: u64 = 2 * 1024 * 1024;

#[derive(Debug, Clone, Default)]
pub struct Log {
    caminho: Option<PathBuf>,
}

impl Log {
    pub fn novo(caminho: PathBuf) -> Self {
        if let Some(p) = caminho.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        Log { caminho: Some(caminho) }
    }

    pub fn caminho(&self) -> Option<&PathBuf> {
        self.caminho.as_ref()
    }

    pub fn escrever(&self, nivel: &str, msg: &str) {
        let Some(c) = &self.caminho else { return };
        if std::fs::metadata(c).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
            let _ = std::fs::rename(c, c.with_extension("1.log"));
        }
        let hora = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(c) {
            for linha in msg.lines() {
                let _ = writeln!(f, "{hora} [{nivel}] {linha}");
            }
        }
    }

    pub fn info(&self, msg: &str) {
        self.escrever("INFO", msg);
    }

    pub fn aviso(&self, msg: &str) {
        self.escrever("AVISO", msg);
    }

    /// Últimas `n` linhas, para mostrar na interface.
    pub fn ultimas(&self, n: usize) -> Vec<String> {
        let Some(c) = &self.caminho else { return vec![] };
        let txt = std::fs::read_to_string(c).unwrap_or_default();
        let linhas: Vec<&str> = txt.lines().collect();
        linhas[linhas.len().saturating_sub(n)..].iter().map(|l| l.to_string()).collect()
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn escreve_e_le_as_ultimas_linhas() {
        let arq = std::env::temp_dir().join(format!("otimiza-log-{}/otimiza-legal.log", std::process::id()));
        let _ = std::fs::remove_file(&arq);
        let log = Log::novo(arq.clone());
        log.info("primeira");
        log.aviso("segunda\nterceira");
        let u = log.ultimas(2);
        assert_eq!(u.len(), 2);
        assert!(u[0].ends_with("[AVISO] segunda") && u[1].ends_with("[AVISO] terceira"));
        let _ = std::fs::remove_dir_all(arq.parent().unwrap());
    }
}
