use crate::erro::Erro;
use crate::sistema::shell::{tabela, Acao, Shell};

#[derive(Debug, Default, Clone)]
pub struct Computador {
    pub fabricante: String,
    pub modelo: String,
    pub placa_mae: String,
    pub bios: String,
    pub bios_data: String,
    pub dispositivos: Vec<Dispositivo>,
    /// Ficha do computador: rótulo e valor, na ordem em que aparecem na tela.
    pub ficha: Vec<(String, String)>,
}

#[derive(Debug, Default, Clone)]
pub struct Dispositivo {
    pub classe: String,
    pub nome: String,
    pub fabricante: String,
    pub versao: String,
    pub data: String,
    /// Código de erro do Gerenciador de Dispositivos (0 = funcionando).
    pub problema: u32,
    pub id: String,
    pub hardware_ids: Vec<String>,
}

pub const SCRIPT: &str = "
$t = [char]9
$cs = Get-CimInstance Win32_ComputerSystem
$mb = Get-CimInstance Win32_BaseBoard
$b = Get-CimInstance Win32_BIOS
@('pc', $cs.Manufacturer, $cs.Model) -join $t
@('mb', $mb.Manufacturer, $mb.Product) -join $t
$data = ''
if ($b.ReleaseDate) { $data = $b.ReleaseDate.ToString('yyyy-MM-dd') }
@('bios', $b.SMBIOSBIOSVersion, $data) -join $t
$drivers = @{}
Get-CimInstance Win32_PnPSignedDriver | ForEach-Object { if ($_.DeviceID) { $drivers[$_.DeviceID] = $_ } }
Get-CimInstance Win32_PnPEntity | Where-Object { $_.Present -ne $false } | ForEach-Object {
    $d = $drivers[$_.DeviceID]
    $versao = ''
    $quando = ''
    if ($d) {
        $versao = $d.DriverVersion
        if ($d.DriverDate) { $quando = $d.DriverDate.ToString('yyyy-MM-dd') }
    }
    @('dev', $_.PNPClass, $_.Name, $_.Manufacturer, $versao, $quando, [int]$_.ConfigManagerErrorCode, $_.DeviceID, (@($_.HardwareID) -join '|')) -join $t
}
# Cada item da ficha é opcional: se o Windows não informar, a detecção continua.
function Ficha($rotulo, $valor) { if ($valor) { @('ficha', $rotulo, $valor) -join $t } }
try { Get-CimInstance Win32_Processor | ForEach-Object { Ficha 'Processador' ($_.Name.Trim() + ' · ' + $_.NumberOfCores + ' núcleos, ' + $_.NumberOfLogicalProcessors + ' threads') } } catch {}
try {
    $m = @(Get-CimInstance Win32_PhysicalMemory)
    if ($m.Count) {
        $gb = [math]::Round(($m | Measure-Object Capacity -Sum).Sum / 1GB)
        Ficha 'Memória' ([string]$gb + ' GB · ' + $m.Count + ' módulo(s) · ' + $m[0].ConfiguredClockSpeed + ' MT/s')
    }
} catch {}
try {
    Get-CimInstance Win32_VideoController | ForEach-Object {
        $tela = ''
        if ($_.CurrentHorizontalResolution) { $tela = ' · ' + $_.CurrentHorizontalResolution + ' x ' + $_.CurrentVerticalResolution + ' a ' + $_.CurrentRefreshRate + ' Hz' }
        Ficha 'Vídeo' ($_.Name + $tela)
    }
} catch {}
try { Get-CimInstance Win32_DiskDrive | ForEach-Object { Ficha 'Armazenamento' ($_.Model + ' · ' + [math]::Round($_.Size / 1e9) + ' GB') } } catch {}
try { $so = Get-CimInstance Win32_OperatingSystem; Ficha 'Sistema' ($so.Caption + ' · versão ' + $so.Version + ' · ' + $so.OSArchitecture) } catch {}
";

pub fn detectar(shell: &dyn Shell) -> Result<Computador, Erro> {
    Ok(interpretar(&shell.executar(Acao::Detectar, SCRIPT)?))
}

pub fn interpretar(texto: &str) -> Computador {
    let mut pc = Computador::default();
    for c in tabela(texto, 3) {
        let (a, b) = (c[1].clone(), c[2].clone());
        match c[0].as_str() {
            "pc" => (pc.fabricante, pc.modelo) = (a, b),
            "mb" => pc.placa_mae = format!("{a} {b}").trim().to_string(),
            "bios" => (pc.bios, pc.bios_data) = (a, b),
            "ficha" => pc.ficha.push((a, b)),
            _ => {}
        }
    }
    pc.dispositivos = tabela(texto, 9)
        .into_iter()
        .filter(|c| c[0] == "dev" && !c[2].is_empty())
        .map(|c| Dispositivo {
            classe: c[1].clone(),
            nome: c[2].clone(),
            fabricante: c[3].clone(),
            versao: c[4].clone(),
            data: c[5].clone(),
            problema: c[6].parse().unwrap_or(0),
            id: c[7].clone(),
            hardware_ids: c[8]
                .split('|')
                .filter(|h| !h.is_empty())
                .map(String::from)
                .collect(),
        })
        .filter(relevante)
        .collect();
    pc.dispositivos
        .sort_by_key(|d| (d.categoria(), d.nome.to_lowercase()));
    pc
}

/// Esconde itens puramente lógicos do Windows. Qualquer item com problema aparece.
fn relevante(d: &Dispositivo) -> bool {
    if d.problema != 0 {
        return true;
    }
    let id = d.id.to_uppercase();
    let logico = ["SWD\\", "ROOT\\", "STORAGE\\", "HTREE\\"]
        .iter()
        .any(|p| id.starts_with(p));
    let classe = d.classe.to_uppercase();
    !logico
        && !matches!(
            classe.as_str(),
            "VOLUME" | "VOLUMESNAPSHOT" | "SOFTWAREDEVICE" | "SOFTWARECOMPONENT" | "PRINTQUEUE"
        )
}

impl Dispositivo {
    pub fn categoria(&self) -> &'static str {
        match self.classe.to_uppercase().as_str() {
            "DISPLAY" => "Vídeo",
            "MONITOR" => "Monitor",
            "MEDIA" | "AUDIOENDPOINT" | "AUDIOPROCESSINGOBJECT" => "Som",
            "CAMERA" | "IMAGE" => "Câmera",
            "BLUETOOTH" => "Bluetooth",
            "NET" => "Rede",
            "KEYBOARD" | "MOUSE" | "HIDCLASS" => "Teclado, mouse e toque",
            "DISKDRIVE" | "SCSIADAPTER" | "HDC" | "CDROM" => "Armazenamento",
            "USB" | "USBDEVICE" | "UCM" => "USB",
            "PROCESSOR" => "Processador",
            "SYSTEM" | "COMPUTER" => "Placa-mãe e chipset",
            "FIRMWARE" => "Firmware",
            "BATTERY" => "Bateria",
            "BIOMETRIC" => "Biometria",
            "PRINTER" => "Impressora",
            _ => "Outros",
        }
    }
}

/// Página oficial de suporte. Em PC montado o fabricante do sistema costuma vir
/// genérico, por isso a placa-mãe também é consultada.
pub fn suporte_fabricante(pc: &Computador) -> Option<&'static str> {
    const SITES: [(&str, &str); 8] = [
        ("asus", "https://www.asus.com/support/"),
        ("dell", "https://www.dell.com/support"),
        ("lenovo", "https://pcsupport.lenovo.com"),
        ("hewlett", "https://support.hp.com"),
        ("acer", "https://www.acer.com/support"),
        ("micro-star", "https://www.msi.com/support"),
        ("gigabyte", "https://www.gigabyte.com/Support"),
        ("asrock", "https://www.asrock.com/support/"),
    ];
    let mut texto = format!("{} {}", pc.fabricante, pc.placa_mae).to_lowercase();
    if pc.fabricante.trim().eq_ignore_ascii_case("hp") {
        texto.push_str(" hewlett");
    }
    SITES
        .iter()
        .find(|(nome, _)| texto.contains(nome))
        .map(|(_, url)| *url)
}

pub fn suporte_video(nome: &str) -> Option<&'static str> {
    let n = nome.to_lowercase();
    if n.contains("nvidia") {
        Some("https://www.nvidia.com/Download/index.aspx")
    } else if n.contains("amd") || n.contains("radeon") {
        Some("https://www.amd.com/en/support")
    } else if n.contains("intel") {
        Some("https://www.intel.com/content/www/us/en/support/detect.html")
    } else {
        None
    }
}

#[cfg(test)]
mod testes {
    use super::*;

    fn linha(classe: &str, nome: &str, problema: u32, id: &str) -> String {
        format!("dev\t{classe}\t{nome}\tFab\t1.0\t2025-01-02\t{problema}\t{id}\tPCI\\A|PCI\\B\n")
    }

    #[test]
    fn le_computador_e_dispositivos() {
        let texto = format!(
            "pc\tASUS\tF15\nmb\tASUS\tFX507\nbios\t332\t2025-09-30\n{}ficha\tMemória\t16 GB\n",
            linha("Camera", "Webcam", 0, "USB\\X")
        );
        let pc = interpretar(&texto);
        assert_eq!(
            (pc.modelo.as_str(), pc.bios.as_str(), pc.placa_mae.as_str()),
            ("F15", "332", "ASUS FX507")
        );
        assert_eq!(pc.ficha, vec![("Memória".into(), "16 GB".into())]);
        let d = &pc.dispositivos[0];
        assert_eq!(d.categoria(), "Câmera");
        assert_eq!(d.hardware_ids, vec!["PCI\\A", "PCI\\B"]);
        assert_eq!((d.versao.as_str(), d.data.as_str()), ("1.0", "2025-01-02"));
    }

    #[test]
    fn cada_tipo_de_peca_tem_categoria() {
        for (classe, esperado) in [
            ("Display", "Vídeo"),
            ("Monitor", "Monitor"),
            ("MEDIA", "Som"),
            ("Camera", "Câmera"),
            ("Image", "Câmera"),
            ("Bluetooth", "Bluetooth"),
            ("Net", "Rede"),
            ("Mouse", "Teclado, mouse e toque"),
            ("Keyboard", "Teclado, mouse e toque"),
            ("DiskDrive", "Armazenamento"),
            ("USB", "USB"),
            ("Processor", "Processador"),
            ("System", "Placa-mãe e chipset"),
            ("Firmware", "Firmware"),
            ("Battery", "Bateria"),
            ("Biometric", "Biometria"),
            ("Printer", "Impressora"),
            ("", "Outros"),
        ] {
            let d = Dispositivo {
                classe: classe.into(),
                ..Default::default()
            };
            assert_eq!(d.categoria(), esperado, "classe {classe}");
        }
    }

    #[test]
    fn esconde_itens_logicos_mas_nunca_os_com_problema() {
        let texto = [
            linha("System", "Virtual", 0, "ROOT\\X"),
            linha("Volume", "Volume C", 0, "STORAGE\\X"),
            linha("SoftwareDevice", "Item", 0, "SWD\\X"),
            linha("", "Desconhecido", 28, "ROOT\\Y"),
            linha("Net", "Wi-Fi", 0, "PCI\\X"),
        ]
        .concat();
        let nomes: Vec<String> = interpretar(&texto)
            .dispositivos
            .into_iter()
            .map(|d| d.nome)
            .collect();
        assert_eq!(nomes, vec!["Desconhecido", "Wi-Fi"]);
    }

    #[test]
    fn links_de_suporte() {
        let pc = |fabricante: &str, placa: &str| Computador {
            fabricante: fabricante.into(),
            placa_mae: placa.into(),
            ..Default::default()
        };
        assert_eq!(
            suporte_fabricante(&pc("System manufacturer", "Gigabyte B650")),
            Some("https://www.gigabyte.com/Support")
        );
        assert_eq!(
            suporte_fabricante(&pc("HP", "")),
            Some("https://support.hp.com")
        );
        assert_eq!(suporte_fabricante(&pc("Outro", "Outra")), None);
        assert!(suporte_video("NVIDIA RTX").unwrap().contains("nvidia"));
        assert!(suporte_video("AMD Radeon").unwrap().contains("amd"));
        assert!(suporte_video("Intel UHD").unwrap().contains("intel"));
        assert_eq!(suporte_video("Matrox"), None);
    }
}
