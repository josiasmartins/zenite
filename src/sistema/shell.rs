//! Toda conversa com o Windows passa por aqui, o que permite trocar o
//! PowerShell por dados falsos nos testes e no modo demonstração.

use crate::erro::Erro;
use std::process::Command;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Acao {
    Detectar,
    Buscar,
    Nvidia,
    BiosAsus,
    Tamanho,
    Baixar,
    Executar,
    Catalogo,
    CatalogoLink,
    Versao,
    Trocar,
    Instalar,
    Administrador,
    Energia,
    PontoDeRestauracao,
}

pub trait Shell: Send + Sync {
    fn executar(&self, acao: Acao, script: &str) -> Result<String, Erro>;
}

pub struct PowerShell;

/// Os scripts usam só aspas simples, para não depender de escape na linha de comando.
pub fn rodar(script: &str) -> Result<String, Erro> {
    let completo = format!(
        "$ErrorActionPreference = 'Stop'; $ProgressPreference = 'SilentlyContinue'; \
         [Console]::OutputEncoding = [Text.Encoding]::UTF8; \
         trap {{ [Console]::Error.WriteLine($_.Exception.Message); exit 1 }}; {script}"
    );
    let saida = Command::new("powershell.exe")
        // Aberto pelo PowerShell 7, o programa herdaria módulos que o Windows
        // PowerShell não consegue carregar. Sem a variável, ele usa os próprios.
        .env_remove("PSModulePath")
        .args(["-NoProfile", "-NonInteractive", "-Command", &completo])
        .output()
        .map_err(|e| Erro::Sistema(format!("não foi possível abrir o PowerShell: {e}")))?;

    if saida.status.success() {
        Ok(String::from_utf8_lossy(&saida.stdout).into_owned())
    } else {
        Err(Erro::Sistema(
            String::from_utf8_lossy(&saida.stderr).trim().to_string(),
        ))
    }
}

impl Shell for PowerShell {
    fn executar(&self, _acao: Acao, script: &str) -> Result<String, Erro> {
        rodar(script)
    }
}

/// Converte linhas separadas por TAB, ignorando as que não têm `colunas` campos.
pub fn tabela(texto: &str, colunas: usize) -> Vec<Vec<String>> {
    texto
        .lines()
        .map(|l| {
            l.split('\t')
                .map(|c| c.trim().to_string())
                .collect::<Vec<_>>()
        })
        .filter(|c| c.len() == colunas)
        .collect()
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn ignora_linhas_incompletas() {
        let t = tabela("a\tb\r\nlixo\r\nc\t\r\n", 2);
        assert_eq!(t, vec![vec!["a", "b"], vec!["c", ""]]);
    }
}
