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
    /// Pacote de driver do Catálogo do Microsoft Update.
    Catalogo {
        id: String,
    },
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

/// O link de cada pacote do catálogo só é informado no momento do download.
pub fn script_link(id: &str) -> String {
    format!(
        "
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$id = {}
$q = [string][char]34
$um = '{{' + $q + 'size' + $q + ':0,' + $q + 'languages' + $q + ':' + $q + $q + ',' + $q + 'uidInfo' + $q + ':' + $q + $id + $q + ',' + $q + 'updateID' + $q + ':' + $q + $id + $q + '}}'
$json = '[' + $um + ']'
$r = Invoke-WebRequest -UseBasicParsing -Method Post -TimeoutSec 30 -Uri 'https://www.catalog.update.microsoft.com/DownloadDialog.aspx' -Body @{{ updateIDs = $json }}
$url = [regex]::Match($r.Content, 'files\\[0\\]\\.url = ''([^'']+)''').Groups[1].Value
$hash = [regex]::Match($r.Content, 'files\\[0\\]\\.sha256 = ''([^'']+)''').Groups[1].Value
@($url, $hash) -join [char]9",
        literal(id)
    )
}

/// O link e o hash vêm da internet: só valem se forem da Microsoft e bem formados.
pub fn link_do_catalogo(saida: &str) -> Option<(String, String)> {
    let linha = saida.lines().last()?;
    let (url, hash) = linha.split_once('\t')?;
    let url = url.trim().replacen("http://", "https://", 1);
    let hash = hash.trim().to_string();
    let host = url.strip_prefix("https://")?.split_once('/')?.0;
    let limpo = |t: &str, extras: &str| {
        t.chars()
            .all(|c| c.is_ascii_alphanumeric() || extras.contains(c))
    };
    (host.ends_with(".download.windowsupdate.com")
        && limpo(&url, "-_./:")
        && url.ends_with(".cab")
        && !hash.is_empty()
        && limpo(&hash, "+/="))
    .then_some((url, hash))
}

/// Confere o hash com o arquivo travado, extrai e entrega ao Windows, que só
/// aceita drivers assinados. A última linha é o código de saída do pnputil.
pub fn script_instalar_cab(arquivo: &Path, sha256: &str) -> String {
    format!(
        "
$arquivo = {}
$pasta = Join-Path (Split-Path -Parent $arquivo) ([guid]::NewGuid())
$trava = [IO.File]::Open($arquivo, 'Open', 'Read', 'Read')
try {{
    $hash = [Convert]::ToBase64String([Security.Cryptography.SHA256]::Create().ComputeHash($trava))
    if ($hash -cne {}) {{ throw 'O arquivo baixado nao confere com o da Microsoft. Nada foi instalado.' }}
    New-Item -ItemType Directory -Path $pasta | Out-Null
    & expand.exe -F:* $arquivo $pasta | Out-Null
    if ($LASTEXITCODE -ne 0) {{ throw 'Nao foi possivel abrir o pacote do driver.' }}
    & pnputil.exe /add-driver (Join-Path $pasta '*.inf') /subdirs /install | Out-Null
    $LASTEXITCODE
}} finally {{
    $trava.Close()
    Remove-Item -LiteralPath $arquivo -Force -ErrorAction SilentlyContinue
    Remove-Item -LiteralPath $pasta -Recurse -Force -ErrorAction SilentlyContinue
}}",
        literal(&arquivo.to_string_lossy()),
        literal(sha256)
    )
}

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
    fn so_aceita_link_da_microsoft_com_hash() {
        let ok = |s: &str| link_do_catalogo(s).is_some();
        assert_eq!(
            link_do_catalogo("http://catalog.s.download.windowsupdate.com/d/a.cab\tAb+/=\r\n"),
            Some((
                "https://catalog.s.download.windowsupdate.com/d/a.cab".into(),
                "Ab+/=".into()
            ))
        );
        for ruim in [
            "",
            "https://golpe.test/a.cab\tAb=",
            "https://x.download.windowsupdate.com.golpe.test/a.cab\tAb=",
            "https://x.download.windowsupdate.com/a.cab\t",
            "https://x.download.windowsupdate.com/a';calc.cab\tAb=",
            "https://x.download.windowsupdate.com/a.exe\tAb=",
        ] {
            assert!(!ok(ruim), "{ruim}");
        }
    }

    #[test]
    fn escapa_apostrofo_no_caminho() {
        let s = script_executar(Fabricante::Asus, Path::new("C:\\Users\\D'Avila\\a.exe"));
        assert!(s.contains("'C:\\Users\\D''Avila\\a.exe'"));
    }
}
