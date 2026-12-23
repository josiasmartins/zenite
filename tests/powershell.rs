//! Roda os scripts reais no PowerShell, trocando os comandos do Windows por
//! imitações. Nada é alterado no computador.

#![cfg(windows)]

use zenite::nucleo::atualizacoes::{script_buscar, script_instalar};
use zenite::nucleo::fabricantes::{script_bios_asus, script_nvidia};
use zenite::nucleo::hardware;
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
        return [pscustomobject]@{ IDS = @([pscustomobject]@{ downloadInfo = [pscustomobject]@{ Version = '621.47'; ReleaseDateTime = 'hoje'; DetailsURL = 'https://www.nvidia.com/d' } }) }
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
        tabela(&saida, 3),
        vec![vec!["621.47", "hoje", "https://www.nvidia.com/d"]]
    );
}

#[test]
fn script_da_bios_ignora_beta_e_outros_grupos() {
    let script = script_bios_asus("FX507VU").unwrap();
    let falsa = INTERNET_FALSA.replace('"', "''");
    let saida = rodar(&format!("{falsa}\n{script}")).unwrap();
    assert_eq!(tabela(&saida, 2), vec![vec!["332", "2025/10/08"]]);
}
