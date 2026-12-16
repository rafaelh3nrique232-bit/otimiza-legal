//! Backend nativo do Windows.
//!
//! As chamadas ao Windows são declaradas à mão (FFI direto nas DLLs do sistema),
//! sem crates intermediários: menos dependências, binário menor e nada de
//! comportamento "estranho" para antivírus. Regras do projeto valem aqui:
//! - nunca abrir processo com permissão de ler/escrever memória;
//! - nunca injetar nada em outro processo;
//! - se o Windows negar acesso, aceitar e seguir.

#![allow(non_snake_case, non_camel_case_types, clippy::upper_case_acronyms)]

use super::{extrair_guid, Prioridade, Raiz, Res, Sistema, ValorReg};
use std::ffi::c_void;
use std::process::Command;

type HANDLE = isize;
type HKEY = isize;
type BOOL = i32;

const HKEY_CURRENT_USER: HKEY = 0x8000_0001u32 as i32 as isize;
const HKEY_LOCAL_MACHINE: HKEY = 0x8000_0002u32 as i32 as isize;
const KEY_READ: u32 = 0x20019;
const KEY_WRITE: u32 = 0x20006;
const REG_SZ: u32 = 1;
const REG_DWORD: u32 = 4;
const REG_BINARY: u32 = 3;
const REG_QWORD: u32 = 11;
const REG_OPTION_NON_VOLATILE: u32 = 0;
const ERROR_SUCCESS: i32 = 0;
const ERROR_FILE_NOT_FOUND: i32 = 2;
const ERROR_NO_MORE_ITEMS: i32 = 259;
const ERROR_NOT_ALL_ASSIGNED: u32 = 1300;

const PROCESS_SET_INFORMATION: u32 = 0x0200;
const PROCESS_SUSPEND_RESUME: u32 = 0x0800;
const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
const IDLE_PRIORITY_CLASS: u32 = 0x40;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x4000;
const NORMAL_PRIORITY_CLASS: u32 = 0x20;
const ABOVE_NORMAL_PRIORITY_CLASS: u32 = 0x8000;
const HIGH_PRIORITY_CLASS: u32 = 0x80;

const TOKEN_ADJUST_PRIVILEGES: u32 = 0x20;
const TOKEN_QUERY: u32 = 0x8;
const SE_PRIVILEGE_ENABLED: u32 = 0x2;
const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
const MEMORY_PURGE_STANDBY_LIST: i32 = 4;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const SW_SHOWNORMAL: i32 = 1;

#[repr(C)]
#[derive(Default)]
struct SYSTEM_POWER_STATUS {
    ACLineStatus: u8,
    BatteryFlag: u8,
    BatteryLifePercent: u8,
    SystemStatusFlag: u8,
    BatteryLifeTime: u32,
    BatteryFullLifeTime: u32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct LUID {
    LowPart: u32,
    HighPart: i32,
}

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct LUID_AND_ATTRIBUTES {
    Luid: LUID,
    Attributes: u32,
}

#[repr(C)]
#[derive(Default)]
struct TOKEN_PRIVILEGES {
    PrivilegeCount: u32,
    Privileges: [LUID_AND_ATTRIBUTES; 1],
}

#[link(name = "kernel32")]
extern "system" {
    fn OpenProcess(dwDesiredAccess: u32, bInheritHandle: BOOL, dwProcessId: u32) -> HANDLE;
    fn CloseHandle(hObject: HANDLE) -> BOOL;
    fn GetPriorityClass(hProcess: HANDLE) -> u32;
    fn SetPriorityClass(hProcess: HANDLE, dwPriorityClass: u32) -> BOOL;
    fn GetLastError() -> u32;
    fn GetSystemPowerStatus(lpSystemPowerStatus: *mut SYSTEM_POWER_STATUS) -> BOOL;
    fn GetCurrentProcess() -> HANDLE;
}

#[link(name = "advapi32")]
extern "system" {
    fn RegCreateKeyExW(
        hKey: HKEY,
        lpSubKey: *const u16,
        Reserved: u32,
        lpClass: *const u16,
        dwOptions: u32,
        samDesired: u32,
        lpSecurityAttributes: *const c_void,
        phkResult: *mut HKEY,
        lpdwDisposition: *mut u32,
    ) -> i32;
    fn RegOpenKeyExW(hKey: HKEY, lpSubKey: *const u16, ulOptions: u32, samDesired: u32, phkResult: *mut HKEY) -> i32;
    fn RegQueryValueExW(
        hKey: HKEY,
        lpValueName: *const u16,
        lpReserved: *mut u32,
        lpType: *mut u32,
        lpData: *mut u8,
        lpcbData: *mut u32,
    ) -> i32;
    fn RegSetValueExW(hKey: HKEY, lpValueName: *const u16, Reserved: u32, dwType: u32, lpData: *const u8, cbData: u32) -> i32;
    fn RegDeleteValueW(hKey: HKEY, lpValueName: *const u16) -> i32;
    fn RegEnumKeyExW(
        hKey: HKEY,
        dwIndex: u32,
        lpName: *mut u16,
        lpcchName: *mut u32,
        lpReserved: *mut u32,
        lpClass: *mut u16,
        lpcchClass: *mut u32,
        lpftLastWriteTime: *mut c_void,
    ) -> i32;
    fn RegCloseKey(hKey: HKEY) -> i32;
    fn OpenProcessToken(ProcessHandle: HANDLE, DesiredAccess: u32, TokenHandle: *mut HANDLE) -> BOOL;
    fn LookupPrivilegeValueW(lpSystemName: *const u16, lpName: *const u16, lpLuid: *mut LUID) -> BOOL;
    fn AdjustTokenPrivileges(
        TokenHandle: HANDLE,
        DisableAllPrivileges: BOOL,
        NewState: *const TOKEN_PRIVILEGES,
        BufferLength: u32,
        PreviousState: *mut TOKEN_PRIVILEGES,
        ReturnLength: *mut u32,
    ) -> BOOL;
}

#[link(name = "shell32")]
extern "system" {
    fn IsUserAnAdmin() -> BOOL;
    fn ShellExecuteW(
        hwnd: isize,
        lpOperation: *const u16,
        lpFile: *const u16,
        lpParameters: *const u16,
        lpDirectory: *const u16,
        nShowCmd: i32,
    ) -> isize;
}

#[link(name = "ntdll")]
extern "system" {
    fn NtSuspendProcess(ProcessHandle: HANDLE) -> i32;
    fn NtResumeProcess(ProcessHandle: HANDLE) -> i32;
    fn NtSetSystemInformation(SystemInformationClass: i32, SystemInformation: *mut c_void, SystemInformationLength: u32) -> i32;
}

/// Texto Rust -> UTF-16 terminado em zero, como o Windows espera.
fn w(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn erro_win(oque: &str, codigo: i64) -> String {
    match codigo {
        5 => format!("{oque}: acesso negado"),
        2 => format!("{oque}: não encontrado"),
        c => format!("{oque}: erro do Windows {c}"),
    }
}

/// Chave de registro aberta; fecha sozinha ao sair do escopo.
struct Chave(HKEY);
impl Drop for Chave {
    fn drop(&mut self) {
        unsafe {
            RegCloseKey(self.0);
        }
    }
}

/// Handle de processo/token; fecha sozinho ao sair do escopo.
struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            CloseHandle(self.0);
        }
    }
}

fn raiz_hkey(r: Raiz) -> HKEY {
    match r {
        Raiz::Usuario => HKEY_CURRENT_USER,
        Raiz::Maquina => HKEY_LOCAL_MACHINE,
    }
}

fn abrir(raiz: Raiz, caminho: &str, acesso: u32) -> Res<Option<Chave>> {
    let mut h: HKEY = 0;
    let c = w(caminho);
    let r = unsafe { RegOpenKeyExW(raiz_hkey(raiz), c.as_ptr(), 0, acesso, &mut h) };
    match r {
        ERROR_SUCCESS => Ok(Some(Chave(h))),
        ERROR_FILE_NOT_FOUND => Ok(None),
        e => Err(erro_win("abrir registro", e as i64)),
    }
}

fn criar(raiz: Raiz, caminho: &str) -> Res<Chave> {
    let mut h: HKEY = 0;
    let mut disp: u32 = 0;
    let c = w(caminho);
    let r = unsafe {
        RegCreateKeyExW(
            raiz_hkey(raiz),
            c.as_ptr(),
            0,
            std::ptr::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE | KEY_READ,
            std::ptr::null(),
            &mut h,
            &mut disp,
        )
    };
    if r == ERROR_SUCCESS {
        Ok(Chave(h))
    } else {
        Err(erro_win("criar chave", r as i64))
    }
}

fn prioridade_para_win(p: Prioridade) -> u32 {
    match p {
        Prioridade::Ociosa => IDLE_PRIORITY_CLASS,
        Prioridade::AbaixoDoNormal => BELOW_NORMAL_PRIORITY_CLASS,
        Prioridade::Normal => NORMAL_PRIORITY_CLASS,
        Prioridade::AcimaDoNormal => ABOVE_NORMAL_PRIORITY_CLASS,
        Prioridade::Alta => HIGH_PRIORITY_CLASS,
    }
}

fn prioridade_de_win(v: u32) -> Prioridade {
    match v {
        IDLE_PRIORITY_CLASS => Prioridade::Ociosa,
        BELOW_NORMAL_PRIORITY_CLASS => Prioridade::AbaixoDoNormal,
        ABOVE_NORMAL_PRIORITY_CLASS => Prioridade::AcimaDoNormal,
        HIGH_PRIORITY_CLASS => Prioridade::Alta,
        _ => Prioridade::Normal,
    }
}

/// Roda um utilitário do próprio Windows sem abrir janela de console.
fn rodar(programa: &str, args: &[&str]) -> Res<String> {
    let mut cmd = Command::new(programa);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    let _ = CREATE_NO_WINDOW;
    let saida = cmd.output().map_err(|e| format!("{programa}: {e}"))?;
    let texto = String::from_utf8_lossy(&saida.stdout).to_string();
    if saida.status.success() {
        Ok(texto)
    } else {
        Err(format!("{programa} {} falhou ({}): {}", args.join(" "), saida.status, texto.trim()))
    }
}

fn caminho_sistema(exe: &str) -> String {
    let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    format!("{raiz}\\System32\\{exe}")
}

pub struct Windows {
    admin: bool,
}

impl Windows {
    pub fn novo() -> Self {
        Windows { admin: unsafe { IsUserAnAdmin() } != 0 }
    }

    fn exige_admin(&self, oque: &str) -> Res<()> {
        if self.admin {
            Ok(())
        } else {
            Err(format!("{oque}: precisa abrir o Otimiza Legal como administrador"))
        }
    }

    fn ligar_privilegio(nome: &str) -> Res<()> {
        unsafe {
            let mut tok: HANDLE = 0;
            if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok) == 0 {
                return Err(erro_win("abrir token", GetLastError() as i64));
            }
            let tok = Handle(tok);
            let mut luid = LUID::default();
            let n = w(nome);
            if LookupPrivilegeValueW(std::ptr::null(), n.as_ptr(), &mut luid) == 0 {
                return Err(erro_win("privilégio", GetLastError() as i64));
            }
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            let ok = AdjustTokenPrivileges(tok.0, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut());
            let erro = GetLastError();
            if ok == 0 || erro == ERROR_NOT_ALL_ASSIGNED {
                return Err(format!("não foi possível ativar {nome}"));
            }
        }
        Ok(())
    }
}

impl Sistema for Windows {
    fn simulado(&self) -> bool {
        false
    }
    fn admin(&self) -> bool {
        self.admin
    }

    fn ler_registro(&self, raiz: Raiz, caminho: &str, nome: &str) -> Res<Option<ValorReg>> {
        let Some(ch) = abrir(raiz, caminho, KEY_READ)? else { return Ok(None) };
        let n = w(nome);
        let mut tipo: u32 = 0;
        let mut tam: u32 = 0;
        let r = unsafe { RegQueryValueExW(ch.0, n.as_ptr(), std::ptr::null_mut(), &mut tipo, std::ptr::null_mut(), &mut tam) };
        if r == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if r != ERROR_SUCCESS {
            return Err(erro_win("ler registro", r as i64));
        }
        let mut buf = vec![0u8; tam.max(4) as usize];
        let r = unsafe { RegQueryValueExW(ch.0, n.as_ptr(), std::ptr::null_mut(), &mut tipo, buf.as_mut_ptr(), &mut tam) };
        if r != ERROR_SUCCESS {
            return Err(erro_win("ler registro", r as i64));
        }
        match tipo {
            REG_DWORD => Ok(Some(ValorReg::Dword(u32::from_le_bytes([buf[0], buf[1], buf[2], buf[3]])))),
            REG_QWORD if tam >= 8 => {
                let mut a = [0u8; 8];
                a.copy_from_slice(&buf[..8]);
                Ok(Some(ValorReg::Qword(u64::from_le_bytes(a))))
            }
            REG_BINARY => Ok(Some(ValorReg::Binario(buf[..tam as usize].to_vec()))),
            REG_SZ => {
                let u: Vec<u16> = (0..tam as usize / 2).map(|i| u16::from_le_bytes([buf[2 * i], buf[2 * i + 1]])).collect();
                let t = String::from_utf16_lossy(&u).trim_end_matches('\0').to_string();
                Ok(Some(ValorReg::Texto(t)))
            }
            _ => Err(format!("tipo de registro {tipo} não suportado em {nome}")),
        }
    }

    fn gravar_registro(&mut self, raiz: Raiz, caminho: &str, nome: &str, valor: &ValorReg) -> Res<()> {
        if raiz == Raiz::Maquina {
            self.exige_admin("gravar no registro da máquina")?;
        }
        let ch = criar(raiz, caminho)?;
        let n = w(nome);
        let r = match valor {
            ValorReg::Dword(v) => {
                let b = v.to_le_bytes();
                unsafe { RegSetValueExW(ch.0, n.as_ptr(), 0, REG_DWORD, b.as_ptr(), 4) }
            }
            ValorReg::Qword(v) => {
                let b = v.to_le_bytes();
                unsafe { RegSetValueExW(ch.0, n.as_ptr(), 0, REG_QWORD, b.as_ptr(), 8) }
            }
            ValorReg::Binario(b) => unsafe { RegSetValueExW(ch.0, n.as_ptr(), 0, REG_BINARY, b.as_ptr(), b.len() as u32) },
            ValorReg::Texto(t) => {
                let u = w(t);
                unsafe { RegSetValueExW(ch.0, n.as_ptr(), 0, REG_SZ, u.as_ptr() as *const u8, (u.len() * 2) as u32) }
            }
        };
        if r == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(erro_win("gravar registro", r as i64))
        }
    }

    fn apagar_registro(&mut self, raiz: Raiz, caminho: &str, nome: &str) -> Res<()> {
        let Some(ch) = abrir(raiz, caminho, KEY_WRITE | KEY_READ)? else { return Ok(()) };
        let n = w(nome);
        let r = unsafe { RegDeleteValueW(ch.0, n.as_ptr()) };
        if r == ERROR_SUCCESS || r == ERROR_FILE_NOT_FOUND {
            Ok(())
        } else {
            Err(erro_win("apagar registro", r as i64))
        }
    }

    fn subchaves(&self, raiz: Raiz, caminho: &str) -> Res<Vec<String>> {
        let Some(ch) = abrir(raiz, caminho, KEY_READ)? else { return Ok(vec![]) };
        let mut v = Vec::new();
        for i in 0.. {
            let mut nome = [0u16; 256];
            let mut tam: u32 = nome.len() as u32;
            let r = unsafe {
                RegEnumKeyExW(
                    ch.0,
                    i,
                    nome.as_mut_ptr(),
                    &mut tam,
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            };
            if r == ERROR_NO_MORE_ITEMS {
                break;
            }
            if r != ERROR_SUCCESS {
                return Err(erro_win("listar chaves", r as i64));
            }
            v.push(String::from_utf16_lossy(&nome[..tam as usize]));
        }
        Ok(v)
    }

    fn plano_ativo(&self) -> Res<String> {
        let s = rodar(&caminho_sistema("powercfg.exe"), &["/getactivescheme"])?;
        extrair_guid(&s).ok_or_else(|| "powercfg não informou o plano ativo".into())
    }

    fn definir_plano(&mut self, guid: &str) -> Res<()> {
        rodar(&caminho_sistema("powercfg.exe"), &["/setactive", guid]).map(|_| ())
    }

    fn duplicar_plano(&mut self, base: &str) -> Res<String> {
        let s = rodar(&caminho_sistema("powercfg.exe"), &["-duplicatescheme", base])?;
        extrair_guid(&s).ok_or_else(|| "powercfg não devolveu o plano criado".into())
    }

    fn apagar_plano(&mut self, guid: &str) -> Res<()> {
        rodar(&caminho_sistema("powercfg.exe"), &["-delete", guid]).map(|_| ())
    }

    fn suspender(&mut self, pid: u32) -> Res<()> {
        unsafe {
            let h = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if h == 0 {
                return Err(erro_win("abrir processo", GetLastError() as i64));
            }
            let h = Handle(h);
            let st = NtSuspendProcess(h.0);
            if st != 0 {
                return Err(format!("o Windows recusou congelar (status 0x{:08x})", st as u32));
            }
        }
        Ok(())
    }

    fn retomar(&mut self, pid: u32) -> Res<()> {
        unsafe {
            let h = OpenProcess(PROCESS_SUSPEND_RESUME, 0, pid);
            if h == 0 {
                return Err(erro_win("abrir processo", GetLastError() as i64));
            }
            let h = Handle(h);
            let st = NtResumeProcess(h.0);
            if st != 0 {
                return Err(format!("o Windows recusou retomar (status 0x{:08x})", st as u32));
            }
        }
        Ok(())
    }

    fn prioridade(&self, pid: u32) -> Res<Prioridade> {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h == 0 {
                return Err(erro_win("abrir processo", GetLastError() as i64));
            }
            let h = Handle(h);
            let v = GetPriorityClass(h.0);
            if v == 0 {
                return Err(erro_win("ler prioridade", GetLastError() as i64));
            }
            Ok(prioridade_de_win(v))
        }
    }

    fn definir_prioridade(&mut self, pid: u32, p: Prioridade) -> Res<()> {
        unsafe {
            // Só pede permissão para mudar prioridade — nada de memória.
            let h = OpenProcess(PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h == 0 {
                return Err(erro_win("abrir processo", GetLastError() as i64));
            }
            let h = Handle(h);
            if SetPriorityClass(h.0, prioridade_para_win(p)) == 0 {
                return Err(erro_win("mudar prioridade", GetLastError() as i64));
            }
        }
        Ok(())
    }

    fn servico_rodando(&self, nome: &str) -> Res<bool> {
        let s = rodar(&caminho_sistema("sc.exe"), &["query", nome])?;
        // O código numérico do estado não muda com o idioma do Windows: 4 = RUNNING.
        Ok(s.lines().any(|l| l.contains("RUNNING") || l.split(':').nth(1).map(|v| v.trim().starts_with("4 ")).unwrap_or(false)))
    }

    fn parar_servico(&mut self, nome: &str) -> Res<()> {
        self.exige_admin("pausar serviço")?;
        rodar(&caminho_sistema("sc.exe"), &["stop", nome]).map(|_| ())
    }

    fn iniciar_servico(&mut self, nome: &str) -> Res<()> {
        self.exige_admin("iniciar serviço")?;
        match rodar(&caminho_sistema("sc.exe"), &["start", nome]) {
            Ok(_) => Ok(()),
            // 1056 = já está rodando: tudo certo.
            Err(e) if e.contains("1056") => Ok(()),
            Err(e) => Err(e),
        }
    }

    fn limpar_memoria_espera(&mut self) -> Res<()> {
        self.exige_admin("esvaziar memória em espera")?;
        Self::ligar_privilegio("SeProfileSingleProcessPrivilege")?;
        let mut cmd: i32 = MEMORY_PURGE_STANDBY_LIST;
        let st = unsafe {
            NtSetSystemInformation(SYSTEM_MEMORY_LIST_INFORMATION, &mut cmd as *mut i32 as *mut c_void, std::mem::size_of::<i32>() as u32)
        };
        if st == 0 {
            Ok(())
        } else {
            Err(format!("o Windows recusou esvaziar a memória (status 0x{:08x})", st as u32))
        }
    }

    fn na_tomada(&self) -> Option<bool> {
        let mut s = SYSTEM_POWER_STATUS::default();
        if unsafe { GetSystemPowerStatus(&mut s) } == 0 {
            return None;
        }
        // 128 = sem bateria (desktop): a regra não se aplica.
        if s.BatteryFlag == 128 {
            return None;
        }
        match s.ACLineStatus {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn reabrir_como_admin(&self) -> Res<()> {
        let exe = std::env::current_exe().map_err(|e| e.to_string())?;
        let exe = w(&exe.to_string_lossy());
        let op = w("runas");
        let r = unsafe { ShellExecuteW(0, op.as_ptr(), exe.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL) };
        if r > 32 {
            Ok(())
        } else {
            Err("o pedido de administrador foi cancelado".into())
        }
    }
}
