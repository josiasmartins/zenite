//! Baixa o instalador do fabricante, confere a assinatura digital e executa.

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fabricante {
    Nvidia,
    Asus,
}

impl Fabricante {
    /// Único lugar de onde um arquivo deste fabricante pode vir.
    fn endereco_confiavel(self, url: &str) -> bool {
        let Some((host, _)) = url
            .strip_prefix("https://")
            .and_then(|resto| resto.split_once('/'))
        else {
            return false;
        };
        match self {
            Self::Nvidia => host.ends_with(".download.nvidia.com"),
            Self::Asus => host == "dlcdnets.asus.com",
        }
    }

    /// Nome que precisa constar no certificado que assinou o arquivo.
    fn assinante(self) -> &'static str {
        match self {
            Self::Nvidia => "(^|, )O=NVIDIA Corporation(,|$)",
            Self::Asus => {
                "(^|, )O=(?i:ASUSTeK COMPUTER INC\\.|ASUSTEK COMPUTER INCORPORATION)(,|$)"
            }
        }
    }

    /// O instalador da NVIDIA mostra só o progresso; o da ASUS pede as próprias confirmações.
    fn argumentos(self) -> &'static str {
        match self {
            Self::Nvidia => " -ArgumentList '-passive', '-noreboot'",
            Self::Asus => "",
        }
    }
}

/// O que o Zênite consegue instalar direto do fabricante.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pacote {
    Arquivo {
        fabricante: Fabricante,
        url: String,
    },
    /// Programa oficial da Intel que encontra e instala os drivers dela.
    AssistenteIntel,
}

impl Pacote {
    /// Só devolve um pacote se o endereço for do site do próprio fabricante.
    pub fn arquivo(fabricante: Fabricante, url: &str) -> Option<Self> {
        let limpo = url
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_./:?=%&".contains(c));
        (limpo && fabricante.endereco_confiavel(url)).then(|| Self::Arquivo {
            fabricante,
            url: url.to_string(),
        })
    }
}

/// Aspas simples no PowerShell se escapam dobrando.
fn literal(texto: &str) -> String {
    format!("'{}'", texto.replace('\'', "''"))
}

pub fn script_tamanho(url: &str) -> String {
    format!(
        "
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
(Invoke-WebRequest -UseBasicParsing -Method Head -TimeoutSec 30 -Uri {}).Headers['Content-Length']",
        literal(url)
    )
}

pub fn script_baixar(url: &str, destino: &Path) -> String {
    format!(
        "
$destino = {}
New-Item -ItemType Directory -Force -Path (Split-Path -Parent $destino) | Out-Null
& curl.exe --fail --location --silent --show-error --proto '=https' --proto-redir '=https' --output $destino {}
if ($LASTEXITCODE -ne 0) {{ throw 'O download falhou. Verifique a internet e tente de novo.' }}",
        literal(&destino.to_string_lossy()),
        literal(url)
    )
}

/// O arquivo fica travado contra alteração entre a conferência e a execução.
/// A última linha da saída é o código de saída do instalador.
pub fn script_executar(fabricante: Fabricante, arquivo: &Path) -> String {
    format!(
        "
$arquivo = {}
$trava = [IO.File]::Open($arquivo, 'Open', 'Read', 'Read')
try {{
    $s = Get-AuthenticodeSignature -FilePath $arquivo
    if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -cnotmatch {}) {{
        throw 'Assinatura digital invalida. Nada foi executado.'
    }}
    $p = Start-Process -FilePath $arquivo{} -Wait -PassThru
    $p.ExitCode
}} finally {{
    $trava.Close()
    Remove-Item -LiteralPath $arquivo -Force -ErrorAction SilentlyContinue
}}",
        literal(&arquivo.to_string_lossy()),
        literal(fabricante.assinante()),
        fabricante.argumentos()
    )
}

pub const SCRIPT_ASSISTENTE_INTEL: &str = "
$id = 'Intel.IntelDriverAndSupportAssistant'
& winget.exe list --id $id --exact --disable-interactivity --accept-source-agreements | Out-Null
if ($LASTEXITCODE -ne 0) {
    & winget.exe install --id $id --exact --silent --disable-interactivity --accept-source-agreements --accept-package-agreements
    if ($LASTEXITCODE -ne 0) { throw 'O winget nao conseguiu instalar o assistente da Intel.' }
}";

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn so_aceita_o_site_do_fabricante() {
        let ok = |f, u| Pacote::arquivo(f, u).is_some();
        assert!(ok(
            Fabricante::Nvidia,
            "https://us.download.nvidia.com/a.exe"
        ));
        assert!(ok(
            Fabricante::Asus,
            "https://dlcdnets.asus.com/b.exe?model=X"
        ));
        for url in [
            "http://us.download.nvidia.com/a.exe",
            "https://download.nvidia.com.golpe.test/a.exe",
            "https://golpe.test/us.download.nvidia.com/a.exe",
            "https://us.download.nvidia.com/a'; calc #.exe",
        ] {
            assert!(!ok(Fabricante::Nvidia, url), "{url}");
        }
        assert!(!ok(
            Fabricante::Asus,
            "https://us.download.nvidia.com/a.exe"
        ));
    }

    #[test]
    fn escapa_apostrofo_no_caminho() {
        let s = script_executar(Fabricante::Asus, Path::new("C:\\Users\\D'Avila\\a.exe"));
        assert!(s.contains("'C:\\Users\\D''Avila\\a.exe'"));
    }
}
