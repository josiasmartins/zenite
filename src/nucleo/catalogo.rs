//! Procura drivers no Catálogo do Microsoft Update pela identificação de cada peça.
//! Vale para qualquer marca, sem programas de terceiros.
//!
//! O catálogo não tem API documentada: o Zênite lê as mesmas páginas que o site usa.
//! A compatibilidade final é decidida pelo Windows, que só aplica o driver se o
//! pacote servir para a peça e for assinado.

use crate::erro::Erro;
use crate::nucleo::hardware::Dispositivo;
use crate::sistema::shell::{tabela, Acao, Shell};

/// Driver mais novo que o instalado.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Achado {
    pub id: String,
    pub versao: String,
    pub data: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resposta {
    Novo(Achado),
    EmDia,
    Falhou,
}

/// Identificação usada na busca.
/// NVIDIA e firmware têm fonte própria; drivers da Microsoft vêm com o Windows.
pub fn consulta(d: &Dispositivo) -> Option<String> {
    let dono = format!("{} {}", d.fabricante, d.nome).to_lowercase();
    if d.versao.is_empty()
        || d.data.is_empty()
        || matches!(d.categoria(), "Firmware" | "Monitor")
        || d.fabricante.to_lowercase().contains("microsoft")
        || d.fabricante.starts_with('(')
        || d.versao.starts_with("10.0.")
        // O pacote de chipset da Intel só dá nome às peças; não há o que ganhar.
        || d.versao.starts_with("10.1.")
        || dono.contains("nvidia")
    {
        return None;
    }
    let id = d.hardware_ids.first()?;
    let seguro = id
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || "\\&_".contains(c));
    let barramento = ["PCI\\", "USB\\", "HDAUDIO\\"]
        .iter()
        .any(|b| id.starts_with(b));
    if !seguro || !barramento || !id.contains("VEN_") && !id.contains("VID_") {
        return None;
    }
    // O catálogo bloqueia quem pergunta demais, então é uma busca por peça. No áudio
    // o que vale é o modelo do notebook; no resto, o chip.
    let fim = if id.starts_with("HDAUDIO\\") {
        "&REV_"
    } else {
        "&SUBSYS_"
    };
    let consulta = id.split(fim).next()?.split("&REV_").next()?;
    Some(consulta.to_string())
}

/// Cada item é `índice|identificação`.
pub fn script_procurar(itens: &[String]) -> String {
    let lista = itens
        .iter()
        .map(|i| format!("'{i}'"))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
$t = [char]9
$esperas = @(5, 15, 30)
# Depois de muitas consultas seguidas o catálogo devolve a página sem resultado
# nem aviso. Isso não é \"nada encontrado\": espera e pergunta de novo.
function Procurar($q) {{
    $endereco = 'https://www.catalog.update.microsoft.com/Search.aspx?q=' + [uri]::EscapeDataString($q)
    for ($tentativa = 0; ; $tentativa++) {{
        $r = Invoke-WebRequest -UseBasicParsing -TimeoutSec 30 -Uri $endereco
        $linhas = [regex]::Matches($r.Content, '(?s)<tr id=\\x22([0-9a-f-]{{36}})_R\\d+\\x22.*?</tr>')
        if ($linhas.Count -or $r.Content.Contains('noResultText')) {{ return $linhas }}
        if ($tentativa -ge $script:esperas.Count) {{
            # Não adianta esperar de novo a cada peça.
            $script:esperas = @()
            throw 'O catalogo nao respondeu.'
        }}
        Start-Sleep -Seconds $script:esperas[$tentativa]
    }}
}}
foreach ($item in @({lista})) {{
    $indice, $q = $item.Split('|')
    try {{
        $linhas = @(Procurar $q)
            foreach ($l in $linhas) {{
                $c = @{{}}
                foreach ($m in [regex]::Matches($l.Value, '(?s)<td[^>]*_C(\\d)_R\\d+\\x22[^>]*>(.*?)</td>')) {{
                    $c[$m.Groups[1].Value] = ($m.Groups[2].Value -replace '<[^>]+>', ' ' -replace '\\s+', ' ').Trim()
                }}
                @($indice, $l.Groups[1].Value, $c['2'], $c['4'], $c['5']) -join $t
            }}
    }} catch {{ @($indice, 'ERRO') -join $t }}
}}"
    )
}

fn numeros(versao: &str) -> Option<Vec<u32>> {
    versao.split('.').map(|p| p.parse().ok()).collect()
}

/// O catálogo escreve `9/2/2026`; o resto do programa usa `2026-09-02`.
fn data_iso(data: &str) -> Option<String> {
    let p: Vec<u32> = data
        .split('/')
        .map(|p| p.parse().ok())
        .collect::<Option<_>>()?;
    let [mes, dia, ano] = p[..] else { return None };
    Some(format!("{ano:04}-{mes:02}-{dia:02}"))
}

/// Só é novidade o que tem versão maior e data posterior à do driver instalado.
fn melhor(linhas: &[&Vec<String>], d: &Dispositivo) -> Option<Achado> {
    let instalada = numeros(&d.versao)?;
    linhas
        .iter()
        .filter(|l| l[2].contains("Windows 1") || l[2].contains("Windows - Client"))
        .filter_map(|l| Some((numeros(&l[4])?, data_iso(&l[3])?, l)))
        .filter(|(versao, data, _)| *versao > instalada && *data > d.data)
        .max_by(|a, b| (&a.0, &a.1).cmp(&(&b.0, &b.1)))
        .map(|(_, data, l)| Achado {
            id: l[1].clone(),
            versao: l[4].clone(),
            data,
        })
}

/// Devolve uma resposta para cada peça que pode ser procurada, com o índice dela.
pub fn procurar(shell: &dyn Shell, pecas: &[Dispositivo]) -> Result<Vec<(usize, Resposta)>, Erro> {
    let mut vistas = Vec::new();
    let mut alvos = Vec::new();
    let mut ordem: Vec<(usize, &Dispositivo)> = pecas.iter().enumerate().collect();
    ordem.sort_by_key(|(_, d)| d.categoria() != "Vídeo");
    for (i, d) in ordem {
        // Várias entradas da mesma peça viram uma busca só.
        if let Some(q) = consulta(d).filter(|q| !vistas.contains(q)) {
            alvos.push((i, format!("{i}|{q}")));
            vistas.push(q);
        }
    }
    if alvos.is_empty() {
        return Ok(Vec::new());
    }
    let itens: Vec<String> = alvos.iter().map(|(_, item)| item.clone()).collect();
    let saida = shell.executar(Acao::Catalogo, &script_procurar(&itens))?;
    let linhas = tabela(&saida, 5);
    let falhas = tabela(&saida, 2);
    Ok(alvos
        .iter()
        .map(|(i, _)| {
            let indice = i.to_string();
            let resposta = if falhas.iter().any(|f| f[0] == indice) {
                Resposta::Falhou
            } else {
                let dela: Vec<&Vec<String>> = linhas.iter().filter(|l| l[0] == indice).collect();
                melhor(&dela, &pecas[*i]).map_or(Resposta::EmDia, Resposta::Novo)
            };
            (*i, resposta)
        })
        .collect())
}

#[cfg(test)]
mod testes {
    use super::*;

    fn peca(id: &str) -> Dispositivo {
        Dispositivo {
            classe: "Display".into(),
            nome: "Intel UHD".into(),
            fabricante: "Intel Corporation".into(),
            versao: "32.0.101.6790".into(),
            data: "2025-04-27".into(),
            hardware_ids: vec![id.into()],
            ..Default::default()
        }
    }

    #[test]
    fn procura_o_chip_e_no_audio_o_modelo_do_notebook() {
        let q = |id: &str| consulta(&peca(id)).unwrap();
        assert_eq!(
            q("PCI\\VEN_8086&DEV_A7A8&SUBSYS_14A31043&REV_04"),
            "PCI\\VEN_8086&DEV_A7A8"
        );
        assert_eq!(
            q("HDAUDIO\\FUNC_01&VEN_10EC&DEV_0256&SUBSYS_10431F1F&REV_1000"),
            "HDAUDIO\\FUNC_01&VEN_10EC&DEV_0256&SUBSYS_10431F1F"
        );
        assert_eq!(q("USB\\VID_8087&PID_0033"), "USB\\VID_8087&PID_0033");
    }

    #[test]
    fn nao_procura_o_que_tem_fonte_propria_ou_texto_perigoso() {
        assert!(consulta(&peca("ACPI\\VEN_X")).is_none());
        assert!(consulta(&peca("PCI\\VEN_1';calc")).is_none());
        for fabricante in ["NVIDIA", "Microsoft", "(Standard system devices)"] {
            let mut d = peca("PCI\\VEN_8086&DEV_1");
            d.fabricante = fabricante.into();
            assert!(consulta(&d).is_none(), "{fabricante}");
        }
    }

    #[test]
    fn so_oferece_o_que_e_mais_novo_em_versao_e_data() {
        let linha = |id: &str, produtos: &str, data: &str, versao: &str| {
            ["0", id, produtos, data, versao].map(String::from).to_vec()
        };
        let linhas = [
            linha("velho", "Windows 11", "1/1/2024", "99.0.0.0"),
            linha("igual", "Windows 11", "9/2/2026", "32.0.101.6790"),
            linha(
                "servidor",
                "Windows Server 2025",
                "9/2/2026",
                "32.0.101.9999",
            ),
            linha(
                "bom",
                "Windows 10, version 1903",
                "9/2/2026",
                "32.0.101.7092",
            ),
        ];
        let todas: Vec<&Vec<String>> = linhas.iter().collect();
        let achado = melhor(&todas, &peca("PCI\\VEN_8086&DEV_1")).unwrap();
        assert_eq!(
            (achado.id.as_str(), achado.data.as_str()),
            ("bom", "2026-09-02")
        );
        assert!(melhor(&todas[..3], &peca("PCI\\VEN_8086&DEV_1")).is_none());
    }
}
