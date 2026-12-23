//! Zênite: mostra o hardware do PC e instala drivers pelo Windows Update.
//!
//! - [`nucleo`]: regras do programa, sem saber de tela nem de PowerShell.
//! - [`sistema`]: conversa com o Windows (e a versão de demonstração).
//! - [`web`]: servidor local e interface gráfica.
//! - [`terminal`]: atualização direta, sem a tela.

pub mod erro;
pub mod nucleo;
pub mod sistema;
pub mod terminal;
pub mod web;
