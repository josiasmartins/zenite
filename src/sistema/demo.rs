//! Computador fictício: permite experimentar a interface sem alterar nada.

use crate::erro::Erro;
use crate::sistema::shell::{Acao, Shell};

pub const ID_SOM: &str = "11111111-1111-1111-1111-111111111111";
pub const ID_BLUETOOTH: &str = "22222222-2222-2222-2222-222222222222";
pub const ID_FIRMWARE: &str = "33333333-3333-3333-3333-333333333333";

const ID_CATALOGO: &str = "44444444-4444-4444-4444-444444444444";

pub struct Demo;

fn detectar() -> String {
    let mut s = String::from(
        "pc\tASUSTeK\tNotebook de demonstração\nmb\tASUSTeK COMPUTER INC.\tDEMO1\nbios\t100\t2025-03-10\n",
    );
    for (rotulo, valor) in [
        (
            "Processador",
            "Processador de demonstração · 8 núcleos, 16 threads",
        ),
        ("Memória", "16 GB · 2 módulo(s) · 3200 MT/s"),
        ("Vídeo", "NVIDIA GeForce (demo) · 1920 x 1080 a 144 Hz"),
        ("Armazenamento", "SSD NVMe (demo) · 512 GB"),
        ("Sistema", "Windows 11 (demo) · 64 bits"),
    ] {
        s += &format!("ficha\t{rotulo}\t{valor}\n");
    }
    for (classe, nome, problema, hw) in [
        ("Display", "NVIDIA GeForce (demo)", 0, "PCI\\GPU"),
        ("Display", "Intel UHD (demo)", 0, "PCI\\VEN_8086&DEV_A7A8"),
        ("MEDIA", "Áudio Realtek (demo)", 0, "HDAUDIO\\SOM"),
        ("Camera", "Webcam HD (demo)", 0, "USB\\CAM"),
        ("Bluetooth", "Adaptador Bluetooth (demo)", 0, "USB\\BT"),
        ("Net", "Wi-Fi 6 (demo)", 0, "PCI\\WIFI"),
        ("Mouse", "Touchpad (demo)", 0, "ACPI\\TOUCH"),
        ("DiskDrive", "SSD NVMe (demo)", 0, "SCSI\\SSD"),
        ("", "Dispositivo sem driver (demo)", 28, "PCI\\NOVO"),
    ] {
        s += &format!(
            "dev\t{classe}\t{nome}\tFabricante\t32.0.15.6607\t2024-08-01\t{problema}\t{hw}\\1\t{hw}\n"
        );
    }
    s
}

impl Shell for Demo {
    fn executar(&self, acao: Acao, script: &str) -> Result<String, Erro> {
        Ok(match acao {
            Acao::Detectar => detectar(),
            Acao::Buscar => format!(
                "{ID_SOM}\tMEDIA\tRealtek - Áudio - 2.0.0\tHDAUDIO\\SOM\t2026-01-15\n\
                 {ID_BLUETOOTH}\tBluetooth\tBluetooth - 3.1.0\tUSB\\BT\t2026-02-20\n\
                 {ID_FIRMWARE}\tFirmware\tASUS - BIOS 101\tUEFI\\RES\t2026-03-05\n"
            ),
            Acao::Nvidia => {
                "621.47\t1 de dezembro de 2026\thttps://www.nvidia.com/pt-br/drivers/\thttps://us.download.nvidia.com/demo.exe\n".into()
            }
            Acao::BiosAsus => "100\t2025/03/10\t\n99\t2025/01/05\t\n".into(),
            Acao::Tamanho => "1000\n".into(),
            Acao::Executar => "0\n".into(),
            Acao::Baixar | Acao::Trocar => String::new(),
            // Uma versão fictícia, para a demonstração mostrar o aviso.
            Acao::Versao => "v99.0.0\n".into(),
            // Só a Intel UHD tem uma identificação que pode ser procurada.
            Acao::Catalogo => script
                .split('\'')
                .filter_map(|p| p.split_once("|PCI\\VEN_8086"))
                .map(|(i, _)| {
                    format!("{i}\t{ID_CATALOGO}\tWindows 11 Client\t9/2/2026\t32.0.101.7092\n")
                })
                .collect(),
            Acao::CatalogoLink => {
                "https://catalog.s.download.windowsupdate.com/demo.cab\tZGVtbw==\n".into()
            }
            Acao::Instalar => {
                let titulos = [
                    (ID_SOM, "Realtek - Áudio - 2.0.0"),
                    (ID_BLUETOOTH, "Bluetooth - 3.1.0"),
                    (ID_FIRMWARE, "ASUS - BIOS 101"),
                ];
                let mut s: String = titulos
                    .iter()
                    .filter(|(id, _)| script.contains(id))
                    .map(|(_, t)| format!("item\t2\t{t}\n"))
                    .collect();
                s += "reiniciar\t1\t\n";
                s
            }
            Acao::Administrador => "True\n".into(),
            Acao::Energia => "Online\n".into(),
            Acao::PontoDeRestauracao => String::new(),
        })
    }
}
