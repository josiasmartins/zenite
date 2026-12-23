//! Atualização do próprio Zênite pelas releases do GitHub.

use crate::erro::Erro;
use crate::sistema::shell::{Acao, Shell};
use std::path::{Path, PathBuf};

pub const VERSAO: &str = env!("CARGO_PKG_VERSION");
const REPOSITORIO: &str = "josiasmartins/zenite";
/// Nome que o executável antigo recebe até ser apagado na próxima abertura.
pub const ANTERIOR: &str = "zenite-anterior.tmp";

pub const SCRIPT_VERSAO: &str = "
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
(Invoke-RestMethod -TimeoutSec 15 -Uri 'https://api.github.com/repos/josiasmartins/zenite/releases/latest').tag_name";

/// Só aceita `vX.Y.Z`: o texto entra no endereço e no nome do arquivo.
fn numeros(tag: &str) -> Option<[u32; 3]> {
    let partes: Vec<&str> = tag.split('.').collect();
    let [a, b, c] = partes[..] else { return None };
    Some([a.parse().ok()?, b.parse().ok()?, c.parse().ok()?])
}

/// A tag da última release, se ela for mais nova que `atual`.
pub fn versao_nova(shell: &dyn Shell, atual: &str) -> Result<Option<String>, Erro> {
    let tag = shell
        .executar(Acao::Versao, SCRIPT_VERSAO)?
        .trim()
        .to_string();
    let nova = tag
        .strip_prefix('v')
        .and_then(numeros)
        .ok_or_else(|| Erro::Sistema("O GitHub não informou a última versão.".into()))?;
    Ok((Some(nova) > numeros(atual)).then_some(tag))
}

/// Endereços do executável e do hash. São montados aqui, nunca lidos da internet.
pub fn enderecos(tag: &str) -> (String, String) {
    let exe = format!(
        "https://github.com/{REPOSITORIO}/releases/download/{tag}/zenite-{tag}-windows-x64.exe"
    );
    let hash = format!("{exe}.sha256");
    (exe, hash)
}

/// Quem tem a versão no nome do arquivo passa a ter a nova; os demais mantêm o nome.
pub fn destino(atual: &Path, tag: &str) -> PathBuf {
    match atual.file_name().and_then(|n| n.to_str()) {
        Some(nome) => atual.with_file_name(nome.replace(&format!("v{VERSAO}"), tag)),
        None => atual.to_path_buf(),
    }
}

/// Confere o hash e troca os arquivos. O Windows não deixa apagar um programa em
/// execução, mas deixa renomear: o antigo sai do caminho e volta se algo falhar.
pub fn script_trocar(novo: &Path, hash: &Path, atual: &Path, destino: &Path) -> String {
    let literal = |p: &Path| format!("'{}'", p.to_string_lossy().replace('\'', "''"));
    format!(
        "
$novo = {}
$hash = {}
$atual = {}
$destino = {}
$antigo = Join-Path (Split-Path -Parent $atual) '{ANTERIOR}'
$esperado = ((Get-Content -LiteralPath $hash -Raw).Trim() -split ' ')[0]
Remove-Item -LiteralPath $hash -Force -ErrorAction SilentlyContinue
$arquivo = [IO.File]::OpenRead($novo)
try {{ $real = [BitConverter]::ToString([Security.Cryptography.SHA256]::Create().ComputeHash($arquivo)).Replace('-', '') }}
finally {{ $arquivo.Close() }}
if ($real -ne $esperado) {{
    Remove-Item -LiteralPath $novo -Force
    throw 'O arquivo baixado nao confere com o publicado. Nada foi alterado.'
}}
Remove-Item -LiteralPath $antigo -Force -ErrorAction SilentlyContinue
Move-Item -LiteralPath $atual -Destination $antigo
try {{ Move-Item -LiteralPath $novo -Destination $destino -Force }}
catch {{
    Move-Item -LiteralPath $antigo -Destination $atual
    throw
}}",
        literal(novo),
        literal(hash),
        literal(atual),
        literal(destino)
    )
}

#[cfg(test)]
mod testes {
    use super::*;

    struct Falso(&'static str);

    impl Shell for Falso {
        fn executar(&self, _: Acao, _: &str) -> Result<String, Erro> {
            Ok(self.0.into())
        }
    }

    #[test]
    fn so_avisa_de_versao_mais_nova() {
        let nova = |tag, atual| versao_nova(&Falso(tag), atual).unwrap();
        assert_eq!(nova("v0.10.0\r\n", "0.9.5").as_deref(), Some("v0.10.0"));
        assert_eq!(nova("v0.7.0", "0.7.0"), None);
        assert_eq!(nova("v0.6.0", "0.7.0"), None);
    }

    #[test]
    fn recusa_tag_estranha() {
        for tag in ["", "0.8.0", "v1.0", "v1.0.0/../x", "v1.0.0'; calc"] {
            assert!(versao_nova(&Falso(tag), "0.1.0").is_err(), "{tag}");
        }
    }

    #[test]
    fn baixa_so_do_repositorio_do_zenite() {
        let (exe, hash) = enderecos("v1.2.3");
        assert!(
            exe.starts_with("https://github.com/josiasmartins/zenite/releases/download/v1.2.3/")
        );
        assert_eq!(hash, format!("{exe}.sha256"));
    }

    #[test]
    fn nome_com_versao_acompanha_a_nova() {
        let com = PathBuf::from(format!("pasta/zenite-v{VERSAO}-windows-x64.exe"));
        assert_eq!(
            destino(&com, "v9.0.0"),
            PathBuf::from("pasta/zenite-v9.0.0-windows-x64.exe")
        );
        let sem = PathBuf::from("pasta/Zenite.exe");
        assert_eq!(destino(&sem, "v9.0.0"), sem);
    }
}
