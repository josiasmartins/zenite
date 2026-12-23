//! Roda os scripts reais no PowerShell, trocando os comandos do Windows por
//! imitações. Nada é alterado no computador.

#![cfg(windows)]

use zenite::nucleo::atualizacoes::{script_buscar, script_instalar};
use zenite::nucleo::download::{
    script_baixar, script_executar, Fabricante, SCRIPT_ASSISTENTE_INTEL,
};
use zenite::nucleo::fabricantes::{script_bios_asus, script_nvidia};
use zenite::nucleo::hardware;
use zenite::nucleo::servico::SCRIPT_RESTAURACAO;
use zenite::sistema::shell::{rodar, tabela};

const ID: &str = "11111111-1111-1111-1111-111111111111";

const WMI_FALSO: &str = "
function Get-CimInstance($classe) {
    switch ($classe) {
        'Win32_ComputerSystem' { [pscustomobject]@{ Manufacturer = 'Fab'; Model = 'Modelo' } }
        'Win32_BaseBoard' { [pscustomobject]@{ Manufacturer = 'Fab'; Product = 'Placa' } }
        'Win32_BIOS' { [pscustomobject]@{ SMBIOSBIOSVersion = '7'; ReleaseDate = [datetime]'2025-05-04' } }
        'Win32_PnPSignedDriver' { [pscustomobject]@{ DeviceID = 'USB\\CAM\\1'; DriverVersion = '2.0'; DriverDate = [datetime]'2024-01-02' } }
        'Win32_PnPEntity' {
            [pscustomobject]@{ Present = $true; PNPClass = 'Camera'; Name = 'Webcam'; Manufacturer = 'Fab'; ConfigManagerErrorCode = 0; DeviceID = 'USB\\CAM\\1'; HardwareID = @('USB\\A', 'USB\\B') }
            [pscustomobject]@{ Present = $true; PNPClass = $null; Name = 'Sem driver'; Manufacturer = $null; ConfigManagerErrorCode = 28; DeviceID = 'PCI\\X\\1'; HardwareID = $null }
        }
    }
}
";

const UPDATE_FALSO: &str = "
function New-Object {
    param([string]$ComObject)
    if ($ComObject -eq 'Microsoft.Update.UpdateColl') {
        $c = [pscustomobject]@{ Itens = [Collections.ArrayList]@() }
        $c | Add-Member ScriptMethod Add { $this.Itens.Add($args[0]) }
        $c | Add-Member ScriptMethod Item { $this.Itens[$args[0]] }
        $c | Add-Member ScriptProperty Count { $this.Itens.Count }
        return $c
    }
    $u = [pscustomobject]@{
        Identity = [pscustomobject]@{ UpdateID = '11111111-1111-1111-1111-111111111111' }
        DriverClass = 'MEDIA'
        Title = 'Driver de som'
        DriverHardwareID = 'HDAUDIO\\SOM'
        DriverVerDate = [datetime]'2026-01-15'
        EulaAccepted = $false
    }
    $u | Add-Member ScriptMethod AcceptEula { $this.EulaAccepted = $true }
    $global:achado = $u
    $s = [pscustomobject]@{}
    $s | Add-Member ScriptMethod CreateUpdateSearcher {
        $b = [pscustomobject]@{}
        $b | Add-Member ScriptMethod Search { [pscustomobject]@{ Updates = @($global:achado) } }
        $b
    }
    $s | Add-Member ScriptMethod CreateUpdateDownloader {
        $d = [pscustomobject]@{ Updates = $null }
        $d | Add-Member ScriptMethod Download { }
        $d
    }
    $s | Add-Member ScriptMethod CreateUpdateInstaller {
        $i = [pscustomobject]@{ Updates = $null }
        $i | Add-Member ScriptMethod Install {
            $r = [pscustomobject]@{ RebootRequired = $true }
            $r | Add-Member ScriptMethod GetUpdateResult { [pscustomobject]@{ ResultCode = 2 } }
            $r
        }
        $i
    }
    $s
}
";

#[test]
fn script_de_hardware() {
    let saida = rodar(&format!("{WMI_FALSO}\n{}", hardware::SCRIPT)).unwrap();
    let pc = hardware::interpretar(&saida);
    assert_eq!(
        (pc.modelo.as_str(), pc.bios_data.as_str()),
        ("Modelo", "2025-05-04")
    );
    assert_eq!(pc.dispositivos.len(), 2, "{saida}");
    let webcam = pc.dispositivos.iter().find(|d| d.nome == "Webcam").unwrap();
    assert_eq!(
        (webcam.versao.as_str(), webcam.data.as_str()),
        ("2.0", "2024-01-02")
    );
    assert_eq!(webcam.hardware_ids.len(), 2);
    assert!(pc.dispositivos.iter().any(|d| d.problema == 28));
}

#[test]
fn script_de_busca() {
    let saida = rodar(&format!("{UPDATE_FALSO}\n{}", script_buscar())).unwrap();
    assert_eq!(
        tabela(&saida, 5),
        vec![vec![
            ID,
            "MEDIA",
            "Driver de som",
            "HDAUDIO\\SOM",
            "2026-01-15"
        ]]
    );
}

#[test]
fn script_de_instalacao() {
    let script = script_instalar(&[ID]).unwrap();
    let saida = rodar(&format!("{UPDATE_FALSO}\n{script}")).unwrap();
    assert_eq!(
        tabela(&saida, 3),
        vec![
            vec!["item", "2", "Driver de som"],
            vec!["reiniciar", "1", ""]
        ]
    );
}

#[test]
fn script_de_instalacao_falha_se_a_atualizacao_sumiu() {
    let script = script_instalar(&["99999999-9999-9999-9999-999999999999"]).unwrap();
    let erro = rodar(&format!("{UPDATE_FALSO}\n{script}")).unwrap_err();
    assert!(
        erro.to_string().contains("nao estao mais disponiveis"),
        "{erro}"
    );
}

const INTERNET_FALSA: &str = "
function Invoke-WebRequest { [pscustomobject]@{ Content = '<LookupValueSearch><LookupValues><LookupValue ParentID=\"129\"><Name>GeForce RTX 4050 Laptop GPU</Name><Value>1008</Value></LookupValue></LookupValues></LookupValueSearch>' } }
function Invoke-RestMethod {
    param($TimeoutSec, $Uri)
    if ($Uri -like '*psid=129&pfid=1008*') {
        return [pscustomobject]@{ IDS = @([pscustomobject]@{ downloadInfo = [pscustomobject]@{ Version = '621.47'; ReleaseDateTime = 'hoje'; DetailsURL = 'https://www.nvidia.com/d'; DownloadURL = 'https://us.download.nvidia.com/d.exe' } }) }
    }
    [pscustomobject]@{ Status = 'SUCCESS'; Result = [pscustomobject]@{ Obj = @(
        [pscustomobject]@{ Name = 'BIOS'; Files = @([pscustomobject]@{ Version = '332'; ReleaseDate = '2025/10/08'; IsRelease = '1' }, [pscustomobject]@{ Version = '400'; ReleaseDate = 'beta'; IsRelease = '0' }) },
        [pscustomobject]@{ Name = 'Firmware'; Files = @([pscustomobject]@{ Version = '999'; ReleaseDate = 'x'; IsRelease = '1' }) }
    ) } }
}
";

#[test]
fn script_da_nvidia() {
    let script = script_nvidia("NVIDIA GeForce RTX 4050 Laptop GPU").unwrap();
    // As aspas do XML falso viram apóstrofos para atravessar a linha de comando.
    let falsa = INTERNET_FALSA.replace('"', "''");
    let saida = rodar(&format!("{falsa}\n{script}")).unwrap();
    assert_eq!(
        tabela(&saida, 4),
        vec![vec![
            "621.47",
            "hoje",
            "https://www.nvidia.com/d",
            "https://us.download.nvidia.com/d.exe"
        ]]
    );
}

#[test]
fn script_da_bios_ignora_beta_e_outros_grupos() {
    let script = script_bios_asus("FX507VU").unwrap();
    let falsa = INTERNET_FALSA.replace('"', "''");
    let saida = rodar(&format!("{falsa}\n{script}")).unwrap();
    assert_eq!(tabela(&saida, 3), vec![vec!["332", "2025/10/08", ""]]);
}

/// Cria um arquivo qualquer, sem assinatura digital.
fn arquivo_de_teste(nome: &str) -> std::path::PathBuf {
    let caminho = std::env::temp_dir().join(format!("zenite-teste-{nome}.exe"));
    std::fs::write(&caminho, b"nao assinado").unwrap();
    caminho
}

/// Se o instalador fosse aberto, o marcador apareceria na saída.
const EXECUCAO_FALSA: &str = "function Start-Process { [pscustomobject]@{ ExitCode = 0 } }";

#[test]
fn arquivo_sem_assinatura_nao_e_executado() {
    let arquivo = arquivo_de_teste("sem-assinatura");
    let script = script_executar(Fabricante::Nvidia, &arquivo);
    let erro = rodar(&format!("{EXECUCAO_FALSA}\n{script}")).unwrap_err();
    assert!(
        erro.to_string().contains("Assinatura digital invalida"),
        "{erro}"
    );
    assert!(!arquivo.exists(), "o arquivo recusado deve ser apagado");
}

#[test]
fn so_executa_o_que_o_fabricante_assinou() {
    let assinatura = |dono: &str| {
        format!(
            "function Get-AuthenticodeSignature {{ [pscustomobject]@{{ Status = 'Valid'; SignerCertificate = [pscustomobject]@{{ Subject = 'CN=x, O={dono}, C=US' }} }} }}"
        )
    };
    let tentar = |nome: &str, fabricante, dono: &str| {
        let script = script_executar(fabricante, &arquivo_de_teste(nome));
        rodar(&format!("{EXECUCAO_FALSA}\n{}\n{script}", assinatura(dono)))
    };
    let nvidia = tentar("nv", Fabricante::Nvidia, "NVIDIA Corporation");
    assert_eq!(nvidia.unwrap().trim(), "0");
    let asus = tentar("asus", Fabricante::Asus, "ASUSTeK Computer Inc.");
    assert_eq!(asus.unwrap().trim(), "0");
    assert!(tentar("outro", Fabricante::Nvidia, "Golpe Ltda").is_err());
    assert!(tentar("quase", Fabricante::Nvidia, "NVIDIA Corporation Falsa").is_err());
    assert!(tentar("troca", Fabricante::Asus, "NVIDIA Corporation").is_err());
}

#[test]
fn script_de_download_avisa_quando_falha() {
    let destino = std::env::temp_dir()
        .join("zenite-teste-download")
        .join("a.exe");
    let script = script_baixar("https://us.download.nvidia.com/a.exe", &destino);
    let curl = |codigo: u8| format!("function curl.exe {{ $global:LASTEXITCODE = {codigo} }}");
    assert!(rodar(&format!("{}\n{script}", curl(0))).is_ok());
    let erro = rodar(&format!("{}\n{script}", curl(22))).unwrap_err();
    assert!(erro.to_string().contains("download falhou"), "{erro}");
}

#[test]
fn assistente_da_intel_so_instala_se_faltar() {
    let winget = |instalado: u8, instalar: u8| {
        format!(
            "function winget.exe {{ if ($args[0] -eq 'list') {{ $global:LASTEXITCODE = {instalado} }} else {{ Write-Output 'INSTALOU'; $global:LASTEXITCODE = {instalar} }} }}"
        )
    };
    let tentar = |a, b| rodar(&format!("{}\n{SCRIPT_ASSISTENTE_INTEL}", winget(a, b)));
    assert!(!tentar(0, 1).unwrap().contains("INSTALOU"));
    assert!(tentar(1, 0).is_ok());
    assert!(tentar(1, 1).is_err());
}

/// Ponto de restauração falso: falha enquanto a proteção não for ligada.
fn restauracao(ligada: bool, ligar_funciona: bool) -> Result<String, zenite::erro::Erro> {
    rodar(&format!(
        "$global:ligada = ${ligada}
function Checkpoint-Computer {{ if (-not $global:ligada) {{ throw 'protecao desligada' }}; Write-Output 'PONTO' }}
function Enable-ComputerRestore {{ param($Drive) Write-Output ('LIGOU ' + $Drive); $global:ligada = ${ligar_funciona} }}
{SCRIPT_RESTAURACAO}"
    ))
}

#[test]
fn liga_a_protecao_do_sistema_so_quando_precisa() {
    let ja_ligada = restauracao(true, true).unwrap();
    assert!(ja_ligada.contains("PONTO") && !ja_ligada.contains("LIGOU"));

    let desligada = restauracao(false, true).unwrap();
    assert!(desligada.contains("PONTO") && desligada.contains("LIGOU"));
}

#[test]
fn erro_do_windows_chega_sem_o_ruido_do_powershell() {
    let erro = restauracao(false, false).unwrap_err().to_string();
    assert_eq!(erro, "protecao desligada");
}
