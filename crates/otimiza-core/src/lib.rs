//! # otimiza-core
//!
//! Núcleo do Otimiza Legal. Não depende de interface: o app Tauri só chama
//! estas funções. Princípios que todo módulo segue:
//!
//! 1. **Tudo reversível** — o estado anterior vai para o diário antes de mudar.
//! 2. **Nada dentro do jogo** — sem ler memória, sem injeção, sem driver.
//! 3. **O usuário manda** — cada otimização e cada regra do vigia tem seu interruptor.

pub mod catalogo;
pub mod config;
pub mod detector;
pub mod fps;
pub mod diario;
pub mod jogo;
pub mod medidor;
pub mod motor;
pub mod registro;
pub mod sessao;
pub mod sistema;
pub mod vigia;

#[cfg(test)]
mod testes;
