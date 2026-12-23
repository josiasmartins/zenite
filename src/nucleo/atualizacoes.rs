//! Drivers e firmware pela API oficial do Windows Update, que só entrega
//! pacotes assinados e compatíveis com o hardware detectado.

use crate::erro::Erro;
use crate::nucleo::hardware::Dispositivo;
use crate::sistema::shell::{tabela, Acao, Shell};

#[derive(Debug, Clone, Default)]
pub struct Atualizacao {
    pub id: String,
    pub classe: String,
    pub titulo: String,
    pub hardware_id: String,
    pub data: String,
}

impl Atualizacao {
    /// BIOS e firmware têm risco maior e exigem cuidados extras.
    pub fn eh_firmware(&self) -> bool {
        let texto = format!("{} {}", self.classe, self.titulo).to_lowercase();
        texto.contains("firmware")
            || texto
                .split(|c: char| !c.is_alphanumeric())
                .any(|palavra| palavra == "bios")
    }

    pub fn serve_para(&self, d: &Dispositivo) -> bool {
        !self.hardware_id.is_empty()
            && d.hardware_ids
                .iter()
                .any(|h| h.eq_ignore_ascii_case(&self.hardware_id))
    }
}

const BUSCA: &str = "
$sessao = New-Object -ComObject Microsoft.Update.Session
$achados = $sessao.CreateUpdateSearcher().Search('IsInstalled=0 and IsHidden=0 and Type=''Driver''').Updates
";

pub fn script_buscar() -> String {
    format!(
        "{BUSCA}
foreach ($u in $achados) {{
    $quando = ''
    if ($u.DriverVerDate) {{ $quando = $u.DriverVerDate.ToString('yyyy-MM-dd') }}
    @($u.Identity.UpdateID, $u.DriverClass, $u.Title, $u.DriverHardwareID, $quando) -join [char]9
}}"
    )
}

pub fn buscar(shell: &dyn Shell) -> Result<Vec<Atualizacao>, Erro> {
    let saida = shell.executar(Acao::Buscar, &script_buscar())?;
    Ok(tabela(&saida, 5)
        .into_iter()
        .map(|c| Atualizacao {
            id: c[0].clone(),
            classe: c[1].clone(),
            titulo: c[2].clone(),
            hardware_id: c[3].clone(),
            data: c[4].clone(),
        })
        .collect())
}

/// Os IDs entram num script, então só aceitamos o formato de um GUID.
pub fn id_valido(id: &str) -> bool {
    id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
}

pub fn script_instalar(ids: &[&str]) -> Result<String, Erro> {
    if let Some(id) = ids.iter().find(|id| !id_valido(id)) {
        return Err(Erro::IdInvalido(id.to_string()));
    }
    let ids = ids
        .iter()
        .map(|id| format!("'{id}'"))
        .collect::<Vec<_>>()
        .join(",");
    Ok(format!(
        "{BUSCA}
$ids = @({ids})
$lista = New-Object -ComObject Microsoft.Update.UpdateColl
foreach ($u in $achados) {{
    if ($ids -contains $u.Identity.UpdateID) {{
        if (-not $u.EulaAccepted) {{ $u.AcceptEula() }}
        [void]$lista.Add($u)
    }}
}}
if ($lista.Count -eq 0) {{ throw 'As atualizacoes escolhidas nao estao mais disponiveis.' }}
$baixador = $sessao.CreateUpdateDownloader()
$baixador.Updates = $lista
[void]$baixador.Download()
$instalador = $sessao.CreateUpdateInstaller()
$instalador.Updates = $lista
$r = $instalador.Install()
for ($i = 0; $i -lt $lista.Count; $i++) {{
    @('item', $r.GetUpdateResult($i).ResultCode, $lista.Item($i).Title) -join [char]9
}}
@('reiniciar', [int]$r.RebootRequired, '') -join [char]9"
    ))
}

#[derive(Debug, Default)]
pub struct Resultado {
    pub itens: Vec<(String, bool)>,
    pub reiniciar: bool,
}

pub fn instalar(shell: &dyn Shell, ids: &[&str]) -> Result<Resultado, Erro> {
    let saida = shell.executar(Acao::Instalar, &script_instalar(ids)?)?;
    let mut resultado = Resultado::default();
    for c in tabela(&saida, 3) {
        match c[0].as_str() {
            // 2 = instalado com sucesso
            "item" => resultado.itens.push((c[2].clone(), c[1] == "2")),
            "reiniciar" => resultado.reiniciar = c[1] == "1",
            _ => {}
        }
    }
    Ok(resultado)
}

#[cfg(test)]
mod testes {
    use super::*;

    fn a(classe: &str, titulo: &str) -> Atualizacao {
        Atualizacao {
            classe: classe.into(),
            titulo: titulo.into(),
            ..Default::default()
        }
    }

    #[test]
    fn separa_firmware_de_driver() {
        assert!(a("Firmware", "ASUS - System - 3.3.2").eh_firmware());
        assert!(a("", "Dell BIOS Update").eh_firmware());
        assert!(!a("Display", "NVIDIA - Display - 32.0").eh_firmware());
        assert!(!a("System", "Intel - Biossensor").eh_firmware());
    }

    #[test]
    fn liga_atualizacao_ao_dispositivo() {
        let d = Dispositivo {
            hardware_ids: vec!["HDAUDIO\\VEN_10EC".into()],
            ..Default::default()
        };
        let mut u = a("MEDIA", "Realtek");
        assert!(!u.serve_para(&d));
        u.hardware_id = "hdaudio\\ven_10ec".into();
        assert!(u.serve_para(&d));
    }

    #[test]
    fn recusa_id_que_nao_e_guid() {
        assert!(id_valido("0f8fad5b-d9cb-469f-a165-70867728950e"));
        assert!(script_instalar(&["'; Remove-Item C:\\ #"]).is_err());
    }
}
