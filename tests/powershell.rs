//! Roda os scripts reais no PowerShell, trocando os comandos do Windows por
//! imitações. Nada é alterado no computador.

#![cfg(windows)]

use zenite::nucleo::atualizacoes::{script_buscar, script_instalar};
use zenite::nucleo::catalogo::script_procurar;
use zenite::nucleo::download::{
    link_do_catalogo, script_baixar, script_executar, script_instalar_cab, script_link, Fabricante,
};
use zenite::nucleo::fabricantes::{script_bios_asus, script_nvidia};
use zenite::nucleo::hardware;
use zenite::nucleo::proprio::{script_trocar, ANTERIOR, SCRIPT_VERSAO};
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

/// Responde como o catálogo, sem acessar a internet.
fn catalogo_falso(corpo: &str) -> String {
    format!("function Invoke-WebRequest {{ param([switch]$UseBasicParsing, $Method, $TimeoutSec, $Uri, $Body) {corpo} }}")
}

#[test]
fn le_as_linhas_do_catalogo() {
    let pagina = "$q = [string][char]34; $html = '<tr id=AAAAAAAA-0000-0000-0000-000000000000_R1 ><td class=x id=c_C2_R1>Windows 11</td><td id=c_C4_R1> 9/2/2026 </td><td id=c_C5_R1>32.0.101.7092</td></tr>'; $html = [regex]::Replace($html, '(id|class)=([^ >]+)', ('$1=' + $q + '$2' + $q)).ToLower().Replace('windows', 'Windows').Replace('_r', '_R').Replace('_c', '_C'); @{ Content = $html }";
    let script = script_procurar(&["3|PCI\\VEN_8086&DEV_A7A8".to_string()]);
    let saida = rodar(&format!("{}\n{script}", catalogo_falso(pagina))).unwrap();
    assert_eq!(
        saida.trim(),
        "3\taaaaaaaa-0000-0000-0000-000000000000\tWindows 11\t9/2/2026\t32.0.101.7092"
    );
}

#[test]
fn falha_de_rede_no_catalogo_marca_so_a_peca() {
    let script = script_procurar(&["7|PCI\\VEN_1".to_string()]);
    let saida = rodar(&format!("{}\n{script}", catalogo_falso("throw 'sem rede'"))).unwrap();
    assert_eq!(saida.trim(), "7\tERRO");
}

#[test]
fn pede_o_link_e_o_hash_do_pacote() {
    let pagina = "$a = [string][char]39; if ($Body.updateIDs -notlike '*abc-1*') { throw 'sem id' }; $null = ConvertFrom-Json $Body.updateIDs; @{ Content = ('downloadInformation[0].files[0].url = ' + $a + 'https://x.download.windowsupdate.com/a.cab' + $a + '; downloadInformation[0].files[0].sha256 = ' + $a + 'q80=' + $a + ';') }";
    let saida = rodar(&format!(
        "{}\n{}",
        catalogo_falso(pagina),
        script_link("abc-1")
    ))
    .unwrap();
    assert_eq!(
        link_do_catalogo(&saida),
        Some((
            "https://x.download.windowsupdate.com/a.cab".into(),
            "q80=".into()
        ))
    );
}

#[test]
fn pacote_com_hash_diferente_nao_e_instalado() {
    let arquivo = std::env::temp_dir().join(format!("zenite-teste-{}.cab", std::process::id()));
    std::fs::write(&arquivo, b"nao e um driver").unwrap();
    let erro = rodar(&script_instalar_cab(&arquivo, "outro=")).unwrap_err();
    assert!(erro.to_string().contains("nao confere"), "{erro}");
    assert!(!arquivo.exists());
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

/// Troca as esperas por nada, para o teste não demorar.
fn sem_espera(script: &str) -> String {
    format!("function Start-Sleep {{ param($Seconds) Write-Output ('ESPEROU ' + $Seconds) | Out-Host }}\n{script}")
}

#[test]
fn pagina_vazia_do_catalogo_nao_e_o_mesmo_que_nada_encontrado() {
    let procurar = |corpo: &str| {
        let script = script_procurar(&["1|PCI\\VEN_1".to_string()]);
        rodar(&sem_espera(&format!("{}\n{script}", catalogo_falso(corpo)))).unwrap()
    };
    let bloqueada = procurar("@{ Content = 'pagina sem resultados' }");
    assert!(
        bloqueada.contains("1\tERRO") && bloqueada.contains("ESPEROU 30"),
        "{bloqueada}"
    );
    let vazia = procurar("@{ Content = 'noResultText' }");
    assert!(
        !vazia.contains("ERRO") && !vazia.contains("ESPEROU"),
        "{vazia}"
    );
}

/// Troca de verdade um programa que está rodando, com arquivos temporários.
#[test]
fn le_a_tag_da_ultima_release() {
    let falso = "function Invoke-RestMethod { param($TimeoutSec, $Uri) @{ tag_name = 'v1.2.3' } }";
    assert_eq!(
        rodar(&format!("{falso}\n{SCRIPT_VERSAO}")).unwrap().trim(),
        "v1.2.3"
    );
}

#[test]
fn troca_o_executavel_em_uso_so_quando_o_hash_confere() {
    let pasta = std::env::temp_dir().join(format!("zenite-troca-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let atual = pasta.join("programa.exe");
    std::fs::copy("C:\\Windows\\System32\\PING.EXE", &atual).unwrap();
    let mut rodando = std::process::Command::new(&atual)
        .args(["-n", "60", "127.0.0.1"])
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap();

    let novo = pasta.join("novo.tmp");
    let hash = pasta.join("novo.sha256.tmp");
    let trocar = || rodar(&script_trocar(&novo, &hash, &atual, &atual));

    std::fs::write(&novo, b"abc").unwrap();
    std::fs::write(&hash, format!("{}  programa.exe", "0".repeat(64))).unwrap();
    assert!(trocar().unwrap_err().to_string().contains("nao confere"));
    assert!(atual.exists() && !novo.exists());
    assert_ne!(std::fs::read(&atual).unwrap(), b"abc");

    std::fs::write(&novo, b"abc").unwrap();
    let certo = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    std::fs::write(&hash, format!("{certo}  programa.exe\r\n")).unwrap();
    trocar().unwrap();
    assert_eq!(std::fs::read(&atual).unwrap(), b"abc");
    assert!(pasta.join(ANTERIOR).exists() && !hash.exists());

    rodando.kill().unwrap();
    rodando.wait().unwrap();
    std::fs::remove_dir_all(&pasta).unwrap();
}
