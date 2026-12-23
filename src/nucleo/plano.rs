//! Ordem do "Atualizar tudo", usada pela tela e pelo terminal.
//!
//! Primeiro os drivers do Windows Update, depois os dos fabricantes (que são mais
//! novos e por isso vêm por último) e, no fim, no máximo uma etapa de firmware.

use crate::nucleo::atualizacoes::Atualizacao;
use crate::nucleo::download::Pacote;
use crate::nucleo::fabricantes::{Situacao, Verificacao};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Alvo {
    /// IDs do Windows Update, instalados de uma vez.
    Windows(Vec<String>),
    /// Posição da oferta na consulta aos fabricantes.
    Fabricante(usize),
}

#[derive(Debug, Clone)]
pub struct Etapa {
    pub alvo: Alvo,
    pub nome: String,
    /// O que será instalado, para o usuário confirmar.
    pub itens: Vec<String>,
    pub firmware: bool,
}

#[derive(Debug, Default)]
pub struct Plano {
    pub etapas: Vec<Etapa>,
    /// O que fica de fora e por quê.
    pub pendentes: Vec<String>,
}

fn etapa_windows(lista: &[&Atualizacao], firmware: bool) -> Option<Etapa> {
    (!lista.is_empty()).then(|| Etapa {
        alvo: Alvo::Windows(lista.iter().map(|a| a.id.clone()).collect()),
        nome: if firmware {
            "Firmware do Windows Update".into()
        } else {
            "Drivers do Windows Update".into()
        },
        itens: lista.iter().map(|a| a.titulo.clone()).collect(),
        firmware,
    })
}

pub fn montar(atualizacoes: &[Atualizacao], ofertas: &[Verificacao]) -> Plano {
    let (firmware, drivers): (Vec<_>, Vec<_>) = atualizacoes.iter().partition(|a| a.eh_firmware());
    let mut plano = Plano::default();
    plano.etapas.extend(etapa_windows(&drivers, false));

    let mut bios = None;
    for (i, v) in ofertas.iter().enumerate() {
        let item = match &v.pacote {
            Some(Pacote::AssistenteIntel) => {
                "Assistente oficial da Intel (aceita os termos da Intel)".to_string()
            }
            Some(Pacote::Arquivo { .. }) => {
                format!("{}: {} → {}", v.componente, v.instalado, v.disponivel)
            }
            None => {
                if v.situacao != Situacao::EmDia {
                    plano.pendentes.push(format!(
                        "{} ({}): sem instalação automática.",
                        v.componente, v.tipo
                    ));
                }
                continue;
            }
        };
        let etapa = Etapa {
            alvo: Alvo::Fabricante(i),
            nome: v.componente.clone(),
            itens: vec![item],
            firmware: v.tipo == "BIOS",
        };
        if etapa.firmware {
            bios = Some(etapa);
        } else {
            plano.etapas.push(etapa);
        }
    }

    // Duas gravações de firmware seguidas, sem reiniciar, são arriscadas.
    if let Some(etapa) = bios {
        plano.etapas.push(etapa);
        for a in firmware {
            plano.pendentes.push(format!(
                "{}: reinicie e verifique de novo depois da BIOS.",
                a.titulo
            ));
        }
    } else {
        plano.etapas.extend(etapa_windows(&firmware, true));
    }
    plano
}
