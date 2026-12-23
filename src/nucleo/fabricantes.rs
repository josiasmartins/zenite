//! Junta o que há de mais novo fora do Windows Update: NVIDIA e ASUS direto do
//! fabricante e as demais peças pelo Catálogo do Microsoft Update.
//!
//! Os serviços da NVIDIA e da ASUS são os que os próprios sites usam, mas não são
//! APIs documentadas. Se mudarem, a peça aparece como "não verificada".

use crate::nucleo::catalogo::{self, Resposta};
use crate::nucleo::download::{Fabricante, Pacote};
use crate::nucleo::hardware::{self, Computador, Dispositivo};
use crate::sistema::shell::{tabela, Acao, Shell};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Situacao {
    Desatualizado,
    EmDia,
    NaoVerificado,
}

impl Situacao {
    pub fn codigo(self) -> &'static str {
        match self {
            Self::Desatualizado => "desatualizado",
            Self::EmDia => "emDia",
            Self::NaoVerificado => "naoVerificado",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Verificacao {
    pub componente: String,
    pub tipo: &'static str,
    pub instalado: String,
    pub disponivel: String,
    pub data: String,
    pub situacao: Situacao,
    pub url: Option<String>,
    pub explicacao: String,
    /// Preenchido quando o próprio Zênite pode baixar e instalar.
    pub pacote: Option<Pacote>,
}

pub fn verificar(shell: &dyn Shell, pc: &Computador) -> Vec<Verificacao> {
    let videos: Vec<&Dispositivo> = pc
        .dispositivos
        .iter()
        .filter(|d| d.categoria() == "Vídeo")
        .collect();
    let mut lista: Vec<Verificacao> = videos.iter().map(|d| video(shell, d)).collect();
    lista.push(bios(shell, pc));
    catalogar(shell, pc, &videos, &mut lista);
    lista
}

/// Completa as placas de vídeo e acrescenta as demais peças que têm driver novo.
fn catalogar(
    shell: &dyn Shell,
    pc: &Computador,
    videos: &[&Dispositivo],
    lista: &mut Vec<Verificacao>,
) {
    let respostas = catalogo::procurar(shell, &pc.dispositivos);
    let falhou = respostas.is_err();
    let respostas = respostas.unwrap_or_default();
    for (i, v) in videos.iter().zip(lista.iter_mut()) {
        let Some(consulta) = catalogo::consulta(i) else {
            continue;
        };
        let resposta = respostas
            .iter()
            .find(|(n, _)| catalogo::consulta(&pc.dispositivos[*n]).as_ref() == Some(&consulta))
            .map(|(_, r)| r);
        match resposta {
            Some(Resposta::Novo(a)) => ofertar(v, a),
            Some(Resposta::EmDia) => {
                v.situacao = Situacao::EmDia;
                v.explicacao = "Não há driver mais novo no catálogo da Microsoft.".into();
            }
            _ if falhou || resposta.is_some() => {
                v.explicacao = "Não consegui consultar o catálogo da Microsoft. Verifique a \
                                internet e tente de novo."
                    .into();
            }
            _ => {}
        }
    }
    let sem_resposta = respostas
        .iter()
        .filter(|(n, r)| *r == Resposta::Falhou && pc.dispositivos[*n].categoria() != "Vídeo")
        .count();
    if sem_resposta > 0 {
        lista.push(Verificacao {
            componente: "Catálogo da Microsoft".into(),
            tipo: "Outras peças",
            instalado: String::new(),
            disponivel: String::new(),
            data: String::new(),
            situacao: Situacao::NaoVerificado,
            url: None,
            explicacao: format!(
                "{sem_resposta} peça(s) ficaram sem resposta. Aguarde alguns minutos e \
                 clique em Verificar novamente."
            ),
            pacote: None,
        });
    }
    for (n, resposta) in &respostas {
        let d = &pc.dispositivos[*n];
        if d.categoria() == "Vídeo" {
            continue;
        }
        if let Resposta::Novo(a) = resposta {
            let mut v = Verificacao {
                componente: d.nome.clone(),
                tipo: d.categoria(),
                instalado: d.versao.clone(),
                disponivel: String::new(),
                data: String::new(),
                situacao: Situacao::NaoVerificado,
                url: None,
                explicacao: String::new(),
                pacote: None,
            };
            ofertar(&mut v, a);
            lista.push(v);
        }
    }
}

fn ofertar(v: &mut Verificacao, a: &catalogo::Achado) {
    v.disponivel = a.versao.clone();
    v.data = a.data.clone();
    v.situacao = Situacao::Desatualizado;
    v.pacote = Some(Pacote::Catalogo { id: a.id.clone() });
    v.explicacao = "Há um driver mais novo no catálogo da Microsoft.".into();
}

/// O Windows mostra `32.0.15.6607`; a NVIDIA chama a mesma versão de `566.07`.
pub fn versao_nvidia(versao_windows: &str) -> Option<String> {
    let partes: Vec<&str> = versao_windows.split('.').collect();
    let [_, _, terceira, quarta] = partes[..] else {
        return None;
    };
    let digitos = format!("{terceira}{:0>4}", quarta);
    if digitos.len() < 5 || !digitos.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let ultimos = &digitos[digitos.len() - 5..];
    Some(format!("{}.{}", &ultimos[..3], &ultimos[3..]))
}

fn numeros(versao: &str) -> Option<Vec<u32>> {
    versao.split('.').map(|p| p.parse().ok()).collect()
}

fn comparar(instalada: &str, disponivel: &str) -> Situacao {
    match (numeros(instalada), numeros(disponivel)) {
        (Some(a), Some(b)) if a < b => Situacao::Desatualizado,
        (Some(_), Some(_)) => Situacao::EmDia,
        _ => Situacao::NaoVerificado,
    }
}

/// O nome vai para dentro de um script, então só passam caracteres inofensivos.
fn texto_seguro(texto: &str) -> bool {
    !texto.is_empty()
        && texto
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || " ()-_./+".contains(c))
}

pub fn script_nvidia(nome: &str) -> Option<String> {
    let nome = nome.strip_prefix("NVIDIA ").unwrap_or(nome);
    if !texto_seguro(nome) {
        return None;
    }
    Some(format!(
        "
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
[xml]$x = (Invoke-WebRequest -UseBasicParsing -TimeoutSec 20 -Uri 'https://www.nvidia.com/Download/API/lookupValueSearch.aspx?TypeID=3').Content
$p = @($x.LookupValueSearch.LookupValues.LookupValue | Where-Object {{ $_.Name -eq '{nome}' }})
if ($p.Count -eq 1) {{
    $so = 135
    if ([Environment]::OSVersion.Version.Build -lt 22000) {{ $so = 57 }}
    $url = 'https://gfwsl.geforce.com/services_toolkit/services/com/nvidia/services/AjaxDriverService.php?func=DriverManualLookup&psid=' + $p[0].ParentID + '&pfid=' + $p[0].Value + '&osID=' + $so + '&languageCode=1046&dch=1&isWHQL=1&numberOfResults=1'
    $r = Invoke-RestMethod -TimeoutSec 20 -Uri $url
    if ($r.IDS) {{
        $d = $r.IDS[0].downloadInfo
        @($d.Version, $d.ReleaseDateTime, $d.DetailsURL, $d.DownloadURL) -join [char]9
    }}
}}"
    ))
}

pub fn script_bios_asus(modelo: &str) -> Option<String> {
    if !texto_seguro(modelo) {
        return None;
    }
    Some(format!(
        "
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$a = Invoke-RestMethod -TimeoutSec 20 -Uri ('https://rog.asus.com/support/webapi/product/GetPDBIOS?website=global&pdid=0&cpu=&model=' + [uri]::EscapeDataString('{modelo}'))
if ($a.Status -eq 'SUCCESS') {{
    foreach ($grupo in $a.Result.Obj) {{
        if ($grupo.Name -like 'BIOS*') {{
            foreach ($f in $grupo.Files) {{
                $url = ''
                if ($grupo.Name -like 'BIOS Update*') {{ $url = $f.DownloadUrl.Global }}
                if ($f.IsRelease -eq '1') {{ @($f.Version, $f.ReleaseDate, $url) -join [char]9 }}
            }}
        }}
    }}
}}"
    ))
}

fn video(shell: &dyn Shell, d: &Dispositivo) -> Verificacao {
    let mut v = Verificacao {
        componente: d.nome.clone(),
        tipo: "Placa de vídeo",
        instalado: d.versao.clone(),
        disponivel: String::new(),
        data: String::new(),
        situacao: Situacao::NaoVerificado,
        url: hardware::suporte_video(&d.nome).map(String::from),
        explicacao: "Este fabricante não oferece consulta automática. O Windows Update é \
                     verificado; para a versão mais nova, abra o site oficial."
            .into(),
        pacote: None,
    };
    if !d.nome.to_lowercase().contains("nvidia") {
        return v;
    }
    let (Some(instalada), Some(script)) = (versao_nvidia(&d.versao), script_nvidia(&d.nome)) else {
        v.explicacao = "Não foi possível identificar esta placa. Confira no site oficial.".into();
        return v;
    };
    v.instalado = instalada;
    let Ok(saida) = shell.executar(Acao::Nvidia, &script) else {
        v.explicacao =
            "Não consegui falar com a NVIDIA. Verifique a internet e tente de novo.".into();
        return v;
    };
    let Some(linha) = tabela(&saida, 4).into_iter().next() else {
        v.explicacao = "A NVIDIA não retornou um driver para este modelo.".into();
        return v;
    };
    v.disponivel = linha[0].clone();
    v.data = linha[1].clone();
    // O link vem da internet: só é aceito se for do próprio site da NVIDIA.
    if linha[2].starts_with("https://www.nvidia.com/") {
        v.url = Some(linha[2].clone());
    }
    v.situacao = comparar(&v.instalado, &v.disponivel);
    if v.situacao == Situacao::Desatualizado {
        v.pacote = Pacote::arquivo(Fabricante::Nvidia, &linha[3]);
    }
    v.explicacao = match v.situacao {
        Situacao::Desatualizado => "Há um driver mais novo na NVIDIA.",
        Situacao::EmDia => "Você já tem o driver mais recente.",
        Situacao::NaoVerificado => "Não foi possível comparar as versões.",
    }
    .into();
    v
}

fn bios(shell: &dyn Shell, pc: &Computador) -> Verificacao {
    // `FX507VU.332` e `1654` são os dois formatos usados pela ASUS.
    let instalada = pc.bios.rsplit('.').next().unwrap_or_default().to_string();
    let mut v = Verificacao {
        componente: pc.placa_mae.clone(),
        tipo: "BIOS",
        instalado: instalada.clone(),
        disponivel: String::new(),
        data: String::new(),
        situacao: Situacao::NaoVerificado,
        url: hardware::suporte_fabricante(pc).map(String::from),
        explicacao: "A consulta automática de BIOS funciona só em placas ASUS. Confira no site \
                     do fabricante."
            .into(),
        pacote: None,
    };
    if !pc.placa_mae.to_lowercase().starts_with("asus") {
        return v;
    }
    let modelo = pc
        .placa_mae
        .split_once("INC. ")
        .or_else(|| pc.placa_mae.split_once(' '))
        .map_or("", |(_, m)| m.trim());
    let Some(script) = script_bios_asus(modelo) else {
        v.explicacao = "Não foi possível identificar a placa-mãe. Confira no site da ASUS.".into();
        return v;
    };
    let Ok(saida) = shell.executar(Acao::BiosAsus, &script) else {
        v.explicacao =
            "Não consegui falar com a ASUS. Verifique a internet e tente de novo.".into();
        return v;
    };
    let mais_nova = tabela(&saida, 3)
        .into_iter()
        .filter_map(|l| Some((numeros(&l[0])?, l)))
        // Entre arquivos da mesma versão, vence o que tem instalador para Windows.
        .max_by(|a, b| (&a.0, !a.1[2].is_empty()).cmp(&(&b.0, !b.1[2].is_empty())));
    let Some((_, linha)) = mais_nova else {
        v.explicacao = "A ASUS não retornou a lista de BIOS deste modelo.".into();
        return v;
    };
    v.disponivel = linha[0].clone();
    v.data = linha[1].clone();
    v.situacao = comparar(&instalada, &v.disponivel);
    if v.situacao == Situacao::Desatualizado {
        v.pacote = Pacote::arquivo(Fabricante::Asus, &linha[2]);
    }
    v.explicacao = match v.situacao {
        Situacao::Desatualizado => "Há uma BIOS mais nova na ASUS.",
        Situacao::EmDia => "Sua BIOS é a mais recente.",
        Situacao::NaoVerificado => "Não foi possível comparar as versões.",
    }
    .into();
    v
}

#[cfg(test)]
mod testes {
    use super::*;

    #[test]
    fn converte_a_versao_da_nvidia() {
        assert_eq!(versao_nvidia("32.0.15.6607").as_deref(), Some("566.07"));
        assert_eq!(versao_nvidia("31.0.15.215").as_deref(), Some("502.15"));
        assert_eq!(versao_nvidia("1.0"), None);
        assert_eq!(versao_nvidia("a.b.c.d"), None);
    }

    #[test]
    fn compara_versoes_como_numeros() {
        assert_eq!(comparar("566.07", "621.47"), Situacao::Desatualizado);
        assert_eq!(comparar("332", "332"), Situacao::EmDia);
        assert_eq!(comparar("1001", "999"), Situacao::EmDia);
        assert_eq!(comparar("abc", "1"), Situacao::NaoVerificado);
    }

    #[test]
    fn nao_deixa_texto_perigoso_entrar_no_script() {
        assert!(script_nvidia("NVIDIA x'; Remove-Item C:\\").is_none());
        assert!(script_bios_asus("a';b").is_none());
        assert!(script_bios_asus("").is_none());
        assert!(script_nvidia("NVIDIA GeForce RTX 4050 Laptop GPU")
            .unwrap()
            .contains("-eq 'GeForce RTX 4050 Laptop GPU'"));
    }
}
