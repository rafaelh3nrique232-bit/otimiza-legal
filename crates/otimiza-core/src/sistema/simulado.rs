//! Backend de mentira: guarda tudo em memória. Usado nos testes e para rodar
//! a interface fora do Windows sem alterar nada de verdade.

use super::{Prioridade, Raiz, Res, Sistema, ValorReg};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq)]
pub struct Simulado {
    pub registro: BTreeMap<(Raiz, String, String), ValorReg>,
    pub plano: String,
    pub prioridades: BTreeMap<u32, Prioridade>,
    pub servicos: BTreeMap<String, bool>,
    pub admin: bool,
    pub tomada: Option<bool>,
    pub limpezas_memoria: u32,
    /// Pids que recusam acesso (como um jogo protegido por anti-cheat).
    pub negados: BTreeSet<u32>,
    pub planos_criados: Vec<String>,
    pub suspensos: BTreeSet<u32>,
    /// Simula PC onde o Windows não deixa criar o plano Desempenho Máximo.
    pub sem_plano_maximo: bool,
}

impl Simulado {
    pub fn novo() -> Self {
        let mut servicos = BTreeMap::new();
        servicos.insert("wuauserv".into(), true);
        servicos.insert("UsoSvc".into(), true);
        servicos.insert("DoSvc".into(), false);
        Simulado {
            registro: BTreeMap::new(),
            plano: "381b4222-f694-41f0-9685-ff5bb260df2e".into(),
            prioridades: BTreeMap::new(),
            servicos,
            admin: true,
            tomada: Some(true),
            limpezas_memoria: 0,
            negados: BTreeSet::new(),
            planos_criados: Vec::new(),
            suspensos: BTreeSet::new(),
            sem_plano_maximo: false,
        }
    }

    fn chave(raiz: Raiz, caminho: &str, nome: &str) -> (Raiz, String, String) {
        (raiz, caminho.to_lowercase(), nome.to_lowercase())
    }

    fn exige_admin(&self, raiz: Raiz) -> Res<()> {
        if raiz == Raiz::Maquina && !self.admin {
            return Err("acesso negado (precisa de administrador)".into());
        }
        Ok(())
    }
}

impl Default for Simulado {
    fn default() -> Self {
        Self::novo()
    }
}

impl Sistema for Simulado {
    fn simulado(&self) -> bool {
        true
    }
    fn admin(&self) -> bool {
        self.admin
    }

    fn ler_registro(&self, raiz: Raiz, caminho: &str, nome: &str) -> Res<Option<ValorReg>> {
        Ok(self.registro.get(&Self::chave(raiz, caminho, nome)).cloned())
    }
    fn gravar_registro(&mut self, raiz: Raiz, caminho: &str, nome: &str, valor: &ValorReg) -> Res<()> {
        self.exige_admin(raiz)?;
        self.registro.insert(Self::chave(raiz, caminho, nome), valor.clone());
        Ok(())
    }
    fn apagar_registro(&mut self, raiz: Raiz, caminho: &str, nome: &str) -> Res<()> {
        self.exige_admin(raiz)?;
        self.registro.remove(&Self::chave(raiz, caminho, nome));
        Ok(())
    }
    fn subchaves(&self, raiz: Raiz, caminho: &str) -> Res<Vec<String>> {
        let base = format!("{}\\", caminho.to_lowercase());
        let mut v: Vec<String> = self
            .registro
            .keys()
            .filter(|(r, c, _)| *r == raiz && c.starts_with(&base))
            .filter_map(|(_, c, _)| c[base.len()..].split('\\').next().map(|x| x.to_string()))
            .collect();
        v.dedup();
        Ok(v)
    }

    fn plano_ativo(&self) -> Res<String> {
        Ok(self.plano.clone())
    }
    fn definir_plano(&mut self, guid: &str) -> Res<()> {
        self.plano = guid.to_string();
        Ok(())
    }

    fn duplicar_plano(&mut self, _base: &str) -> Res<String> {
        if self.sem_plano_maximo {
            return Err("este PC não permite criar o plano".into());
        }
        let guid = format!("00000000-0000-0000-0000-{:012}", self.planos_criados.len() + 1);
        self.planos_criados.push(guid.clone());
        Ok(guid)
    }
    fn apagar_plano(&mut self, guid: &str) -> Res<()> {
        if self.plano == guid {
            return Err("não dá para apagar o plano ativo".into());
        }
        self.planos_criados.retain(|g| g != guid);
        Ok(())
    }

    fn suspender(&mut self, pid: u32) -> Res<()> {
        if self.negados.contains(&pid) {
            return Err("acesso negado".into());
        }
        self.suspensos.insert(pid);
        Ok(())
    }
    fn retomar(&mut self, pid: u32) -> Res<()> {
        self.suspensos.remove(&pid);
        Ok(())
    }

    fn prioridade(&self, pid: u32) -> Res<Prioridade> {
        if self.negados.contains(&pid) {
            return Err("acesso negado".into());
        }
        Ok(self.prioridades.get(&pid).copied().unwrap_or(Prioridade::Normal))
    }
    fn definir_prioridade(&mut self, pid: u32, p: Prioridade) -> Res<()> {
        if self.negados.contains(&pid) {
            return Err("acesso negado".into());
        }
        self.prioridades.insert(pid, p);
        Ok(())
    }

    fn servico_rodando(&self, nome: &str) -> Res<bool> {
        Ok(self.servicos.get(nome).copied().unwrap_or(false))
    }
    fn parar_servico(&mut self, nome: &str) -> Res<()> {
        self.exige_admin(Raiz::Maquina)?;
        self.servicos.insert(nome.into(), false);
        Ok(())
    }
    fn iniciar_servico(&mut self, nome: &str) -> Res<()> {
        self.exige_admin(Raiz::Maquina)?;
        self.servicos.insert(nome.into(), true);
        Ok(())
    }

    fn limpar_memoria_espera(&mut self) -> Res<()> {
        self.exige_admin(Raiz::Maquina)?;
        self.limpezas_memoria += 1;
        Ok(())
    }
    fn na_tomada(&self) -> Option<bool> {
        self.tomada
    }
    fn reabrir_como_admin(&self) -> Res<()> {
        Err("no modo simulação não há o que reabrir".into())
    }
}
