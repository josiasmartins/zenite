//! Computador fictício: permite experimentar a interface sem alterar nada.

use crate::erro::Erro;
use crate::sistema::shell::{Acao, Shell};

pub const ID_SOM: &str = "11111111-1111-1111-1111-111111111111";
pub const ID_BLUETOOTH: &str = "22222222-2222-2222-2222-222222222222";
pub const ID_FIRMWARE: &str = "33333333-3333-3333-3333-333333333333";

pub struct Demo;

fn detectar() -> String {
    let mut s = String::from(
        "pc\tASUSTeK\tNotebook de demonstração\nmb\tASUSTeK COMPUTER INC.\tDEMO1\nbios\t100\t2025-03-10\n",
    );
    for (classe, nome, problema, hw) in [
        ("Display", "NVIDIA GeForce (demo)", 0, "PCI\\GPU"),
        ("Display", "Intel UHD (demo)", 0, "PCI\\IGPU"),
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
            Acao::Baixar | Acao::AssistenteIntel => String::new(),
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
