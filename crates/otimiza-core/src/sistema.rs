//! Tudo que mexe no sistema operacional passa por este trait.
//! No Windows usamos o backend nativo; em testes e fora do Windows, o simulado.

use serde::{Deserialize, Serialize};

pub mod simulado;
#[cfg(any(windows, feature = "checar-windows"))]
pub mod windows;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Raiz {
    /// HKEY_CURRENT_USER — não precisa de administrador.
    Usuario,
    /// HKEY_LOCAL_MACHINE — precisa de administrador.
    Maquina,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValorReg {
    Dword(u32),
    Qword(u64),
    Texto(String),
    Binario(Vec<u8>),
}

impl ValorReg {
    /// Valor numérico, venha ele como DWORD, QWORD ou binário de até 8 bytes.
    pub fn como_numero(&self) -> Option<u64> {
        match self {
            ValorReg::Dword(v) => Some(*v as u64),
            ValorReg::Qword(v) => Some(*v),
            ValorReg::Binario(b) if !b.is_empty() && b.len() <= 8 => {
                let mut a = [0u8; 8];
                a[..b.len()].copy_from_slice(b);
                Some(u64::from_le_bytes(a))
            }
            _ => None,
        }
    }
}

impl std::fmt::Display for ValorReg {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ValorReg::Dword(v) => write!(f, "{v}"),
            ValorReg::Qword(v) => write!(f, "{v}"),
            ValorReg::Texto(t) => write!(f, "\"{t}\""),
            ValorReg::Binario(b) => write!(f, "{} bytes", b.len()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Prioridade {
    Ociosa,
    AbaixoDoNormal,
    Normal,
    AcimaDoNormal,
    Alta,
}

impl Prioridade {
    pub fn nome(self) -> &'static str {
        match self {
            Prioridade::Ociosa => "ociosa",
            Prioridade::AbaixoDoNormal => "abaixo do normal",
            Prioridade::Normal => "normal",
            Prioridade::AcimaDoNormal => "acima do normal",
            Prioridade::Alta => "alta",
        }
    }
}

pub type Res<T> = Result<T, String>;

pub trait Sistema: Send {
    /// `true` quando nada de verdade está sendo alterado (fora do Windows ou em testes).
    fn simulado(&self) -> bool;
    fn admin(&self) -> bool;

    fn ler_registro(&self, raiz: Raiz, caminho: &str, nome: &str) -> Res<Option<ValorReg>>;
    fn gravar_registro(&mut self, raiz: Raiz, caminho: &str, nome: &str, valor: &ValorReg) -> Res<()>;
    fn apagar_registro(&mut self, raiz: Raiz, caminho: &str, nome: &str) -> Res<()>;
    fn subchaves(&self, raiz: Raiz, caminho: &str) -> Res<Vec<String>>;

    /// GUID do plano de energia ativo.
    fn plano_ativo(&self) -> Res<String>;
    fn definir_plano(&mut self, guid: &str) -> Res<()>;
    /// Cria uma cópia de um plano (ex.: o Desempenho Máximo escondido) e devolve o GUID novo.
    fn duplicar_plano(&mut self, base: &str) -> Res<String>;
    fn apagar_plano(&mut self, guid: &str) -> Res<()>;

    fn prioridade(&self, pid: u32) -> Res<Prioridade>;
    fn definir_prioridade(&mut self, pid: u32, p: Prioridade) -> Res<()>;

    /// Congela um processo (para de usar CPU até ser retomado). Nunca usado no jogo.
    fn suspender(&mut self, pid: u32) -> Res<()>;
    fn retomar(&mut self, pid: u32) -> Res<()>;

    fn servico_rodando(&self, nome: &str) -> Res<bool>;
    fn parar_servico(&mut self, nome: &str) -> Res<()>;
    fn iniciar_servico(&mut self, nome: &str) -> Res<()>;

    fn limpar_memoria_espera(&mut self) -> Res<()>;
    /// `Some(true)` na tomada, `Some(false)` na bateria, `None` se não souber (desktop).
    fn na_tomada(&self) -> Option<bool>;

    fn reabrir_como_admin(&self) -> Res<()>;
}

/// Backend certo para a plataforma atual.
pub fn nativo() -> Box<dyn Sistema> {
    #[cfg(windows)]
    {
        Box::new(windows::Windows::novo())
    }
    #[cfg(not(windows))]
    {
        Box::new(simulado::Simulado::novo())
    }
}

/// Acha o primeiro GUID (8-4-4-4-12 hexadecimais) num texto, como a saída do powercfg.
pub fn extrair_guid(txt: &str) -> Option<String> {
    let b = txt.as_bytes();
    let tam = [8, 4, 4, 4, 12];
    'ini: for i in 0..b.len() {
        let mut p = i;
        for (k, n) in tam.iter().enumerate() {
            for _ in 0..*n {
                if p >= b.len() || !b[p].is_ascii_hexdigit() {
                    continue 'ini;
                }
                p += 1;
            }
            if k < 4 {
                if p >= b.len() || b[p] != b'-' {
                    continue 'ini;
                }
                p += 1;
            }
        }
        if i > 0 && b[i - 1].is_ascii_hexdigit() {
            continue;
        }
        return Some(txt[i..p].to_lowercase());
    }
    None
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn guid_do_powercfg_em_portugues() {
        let s = "GUID do Esquema de Energia: 381b4222-f694-41f0-9685-ff5bb260df2e  (Equilibrado)";
        assert_eq!(extrair_guid(s).unwrap(), "381b4222-f694-41f0-9685-ff5bb260df2e");
        assert_eq!(extrair_guid("nada aqui"), None);
    }
}
