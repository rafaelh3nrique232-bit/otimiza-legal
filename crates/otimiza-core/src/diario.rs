//! Diário de reversão: cada mudança é gravada em disco ANTES de seguir para a
//! próxima. Se o PC desligar no meio do jogo, no próximo início o app encontra
//! o diário cheio e desfaz tudo.

use crate::motor::{self, Mudanca};
use crate::sistema::Sistema;
use std::path::PathBuf;

#[derive(Debug, Default)]
pub struct Diario {
    caminho: Option<PathBuf>,
    mudancas: Vec<Mudanca>,
}

impl Diario {
    /// Diário só em memória (testes).
    pub fn em_memoria() -> Self {
        Diario::default()
    }

    pub fn abrir(caminho: PathBuf) -> Self {
        let mudancas = std::fs::read_to_string(&caminho)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        Diario { caminho: Some(caminho), mudancas }
    }

    pub fn pendentes(&self) -> usize {
        self.mudancas.len()
    }

    pub fn mudancas(&self) -> &[Mudanca] {
        &self.mudancas
    }

    pub fn registrar(&mut self, m: Mudanca) {
        self.mudancas.push(m);
        self.salvar();
    }

    fn salvar(&self) {
        let Some(c) = &self.caminho else { return };
        if let Some(p) = c.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let tmp = c.with_extension("json.tmp");
        if let Ok(txt) = serde_json::to_string_pretty(&self.mudancas) {
            if std::fs::write(&tmp, txt).is_ok() {
                let _ = std::fs::rename(&tmp, c);
            }
        }
    }

    /// Desfaz tudo, da última mudança para a primeira. Devolve uma linha por item.
    pub fn reverter_tudo(&mut self, sis: &mut dyn Sistema) -> Vec<String> {
        let mut linhas = Vec::new();
        let mut falhas = Vec::new();
        while let Some(m) = self.mudancas.pop() {
            match motor::reverter(&m, sis) {
                Ok(()) => linhas.push(motor::descrever_mudanca(&m)),
                // Processo que já fechou não precisa voltar: não é erro.
                Err(_) if matches!(m, Mudanca::Prioridade { .. }) => {
                    linhas.push(format!("{} (o processo já tinha fechado)", motor::descrever_mudanca(&m)))
                }
                Err(e) => {
                    linhas.push(format!("falhou ao desfazer: {} — {e} (fica guardado para tentar de novo)", motor::descrever_mudanca(&m)));
                    falhas.push(m);
                }
            }
            self.salvar();
        }
        // O que falhou continua no diário, na ordem original, para nova tentativa.
        falhas.reverse();
        self.mudancas = falhas;
        self.salvar();
        linhas
    }
}
