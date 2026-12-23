//! `zenite --atualizar-tudo`: verifica e atualiza sem abrir a tela.

use crate::erro::Erro;
use crate::nucleo::plano::{Alvo, Etapa};
use crate::nucleo::servico::Servico;
use std::io::{BufRead, Write};

fn falha_de_terminal(e: std::io::Error) -> Erro {
    Erro::Sistema(format!("não foi possível usar o terminal: {e}"))
}

fn perguntar(
    palavra: &str,
    entrada: &mut impl BufRead,
    saida: &mut impl Write,
) -> Result<bool, Erro> {
    write!(saida, "Digite {palavra} para continuar: ").map_err(falha_de_terminal)?;
    saida.flush().map_err(falha_de_terminal)?;
    let mut resposta = String::new();
    entrada
        .read_line(&mut resposta)
        .map_err(falha_de_terminal)?;
    Ok(resposta.trim() == palavra)
}

fn aplicar(servico: &Servico, etapa: &Etapa) -> Result<String, Erro> {
    let palavra = if etapa.firmware { "FIRMWARE" } else { "SIM" };
    match &etapa.alvo {
        Alvo::Windows(ids) => {
            let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
            let r = servico.instalar_ids(&ids, palavra)?;
            let falhas: Vec<&str> = r
                .itens
                .iter()
                .filter(|(_, ok)| !ok)
                .map(|(titulo, _)| titulo.as_str())
                .collect();
            if falhas.is_empty() {
                Ok("Instalado.".into())
            } else {
                Err(Erro::Sistema(format!("Falhou: {}", falhas.join(", "))))
            }
        }
        Alvo::Fabricante(i) => servico
            .instalar_oferta(*i, palavra)
            .map(|(mensagem, _)| mensagem.to_string()),
    }
}

/// Devolve `true` se tudo o que foi confirmado terminou bem.
pub fn atualizar_tudo(
    servico: &Servico,
    entrada: &mut impl BufRead,
    saida: &mut impl Write,
) -> Result<bool, Erro> {
    macro_rules! dizer {
        ($($arg:tt)*) => {
            writeln!(saida, $($arg)*).map_err(falha_de_terminal)?
        };
    }
    if !servico.eh_administrador()? {
        return Err(Erro::SemAdministrador);
    }
    dizer!("Lendo as peças e procurando atualizações. Pode levar alguns minutos...");
    servico.buscar_atualizacoes()?;
    servico.consultar_fabricantes()?;
    let plano = servico.plano()?;
    for pendente in &plano.pendentes {
        dizer!("Fora deste plano: {pendente}");
    }
    let (firmware, drivers): (Vec<&Etapa>, Vec<&Etapa>) =
        plano.etapas.iter().partition(|e| e.firmware);
    if drivers.is_empty() && firmware.is_empty() {
        dizer!("Nada para instalar.");
        return Ok(true);
    }

    dizer!("\nAntes de instalar é criado um ponto de restauração. Se a Proteção do Sistema");
    dizer!("estiver desligada, ela é ligada no disco do Windows e passa a usar espaço nele.");

    let mut aprovadas: Vec<&Etapa> = Vec::new();
    if !drivers.is_empty() {
        dizer!("\nSerá instalado (aceitando os termos de licença dos pacotes):");
        for item in drivers.iter().flat_map(|e| &e.itens) {
            dizer!("  - {item}");
        }
        if !perguntar("SIM", entrada, saida)? {
            dizer!("Cancelado. Nada foi instalado.");
            return Ok(true);
        }
        aprovadas.extend(drivers);
    }
    if !firmware.is_empty() {
        dizer!("\nBIOS/firmware:");
        for item in firmware.iter().flat_map(|e| &e.itens) {
            dizer!("  - {item}");
        }
        dizer!("Se for interrompido, o computador pode não ligar. Deixe o carregador conectado.");
        if perguntar("FIRMWARE", entrada, saida)? {
            aprovadas.extend(firmware);
        } else {
            dizer!("Firmware pulado.");
        }
    }

    let mut tudo_certo = true;
    for etapa in aprovadas {
        if etapa.firmware && !tudo_certo {
            dizer!("{}: pulado porque houve uma falha antes.", etapa.nome);
            continue;
        }
        dizer!("\n{}...", etapa.nome);
        match aplicar(servico, etapa) {
            Ok(mensagem) => dizer!("{mensagem}"),
            Err(e) => {
                tudo_certo = false;
                dizer!("Erro: {e}");
            }
        }
    }
    dizer!("\nTerminado. Reinicie o computador.");
    Ok(tudo_certo)
}
