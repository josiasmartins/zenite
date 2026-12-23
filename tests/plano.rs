//! Ordem do "Atualizar tudo" e o modo de terminal.

use std::sync::{Arc, Mutex};
use zenite::erro::Erro;
use zenite::nucleo::plano::Alvo;
use zenite::nucleo::servico::Servico;
use zenite::sistema::demo::{Demo, ID_BLUETOOTH, ID_FIRMWARE, ID_SOM};
use zenite::sistema::shell::{Acao, Shell};
use zenite::terminal::atualizar_tudo;

/// Computador de demonstração com respostas trocadas e registro das chamadas.
#[derive(Default)]
struct Falso {
    trocas: Vec<(Acao, Result<&'static str, &'static str>)>,
    chamadas: Arc<Mutex<Vec<Acao>>>,
}

impl Shell for Falso {
    fn executar(&self, acao: Acao, script: &str) -> Result<String, Erro> {
        self.chamadas.lock().unwrap().push(acao);
        match self.trocas.iter().find(|(a, _)| *a == acao) {
            Some((_, Ok(r))) => Ok((*r).to_string()),
            Some((_, Err(e))) => Err(Erro::Sistema((*e).to_string())),
            None => Demo.executar(acao, script),
        }
    }
}

const BIOS_NOVA: &str = "101\t2026/01/01\thttps://dlcdnets.asus.com/b.exe\n";

fn montar(
    trocas: Vec<(Acao, Result<&'static str, &'static str>)>,
) -> (Servico, Arc<Mutex<Vec<Acao>>>) {
    let falso = Falso {
        trocas,
        ..Default::default()
    };
    let chamadas = falso.chamadas.clone();
    (Servico::new(Box::new(falso)), chamadas)
}

fn alvos(servico: &Servico) -> Vec<(Alvo, bool)> {
    servico.buscar_atualizacoes().unwrap();
    servico.consultar_fabricantes().unwrap();
    let plano = servico.plano().unwrap();
    plano
        .etapas
        .into_iter()
        .map(|e| (e.alvo, e.firmware))
        .collect()
}

fn windows(ids: &[&str]) -> Alvo {
    Alvo::Windows(ids.iter().map(|i| (*i).to_string()).collect())
}

#[test]
fn drivers_antes_dos_fabricantes_e_firmware_por_ultimo() {
    let (servico, _) = montar(vec![]);
    assert_eq!(
        alvos(&servico),
        vec![
            (windows(&[ID_SOM, ID_BLUETOOTH]), false),
            (Alvo::Fabricante(0), false),
            (Alvo::Fabricante(1), false),
            (windows(&[ID_FIRMWARE]), true),
        ]
    );
}

#[test]
fn com_bios_nova_so_ha_uma_gravacao_de_firmware() {
    let (servico, _) = montar(vec![(Acao::BiosAsus, Ok(BIOS_NOVA))]);
    let etapas = alvos(&servico);
    assert_eq!(etapas.last(), Some(&(Alvo::Fabricante(2), true)));
    assert_eq!(etapas.iter().filter(|(_, firmware)| *firmware).count(), 1);
    let pendentes = servico.plano().unwrap().pendentes;
    assert!(
        pendentes.iter().any(|p| p.contains("BIOS 101")),
        "{pendentes:?}"
    );
}

#[test]
fn o_que_nao_tem_instalacao_automatica_fica_listado() {
    let (servico, _) = montar(vec![(Acao::Nvidia, Err("sem rede"))]);
    alvos(&servico);
    let pendentes = servico.plano().unwrap().pendentes;
    assert!(
        pendentes.iter().any(|p| p.contains("NVIDIA")),
        "{pendentes:?}"
    );
}

#[test]
fn busca_com_falha_esvazia_o_plano_anterior() {
    let (servico, _) = montar(vec![]);
    alvos(&servico);
    let (com_falha, _) = montar(vec![(Acao::Buscar, Err("sem rede"))]);
    assert!(com_falha.buscar_atualizacoes().is_err());
    assert!(com_falha.plano().unwrap().etapas.is_empty());
}

fn terminal(servico: &Servico, respostas: &str) -> (Result<bool, Erro>, String) {
    let mut saida = Vec::new();
    let r = atualizar_tudo(servico, &mut respostas.as_bytes(), &mut saida);
    (r, String::from_utf8(saida).unwrap())
}

fn quantas(chamadas: &Mutex<Vec<Acao>>, acao: Acao) -> usize {
    chamadas
        .lock()
        .unwrap()
        .iter()
        .filter(|a| **a == acao)
        .count()
}

#[test]
fn terminal_atualiza_tudo_com_as_duas_confirmacoes() {
    let (servico, chamadas) = montar(vec![]);
    let (r, texto) = terminal(&servico, "SIM\nFIRMWARE\n");
    assert_eq!(r, Ok(true), "{texto}");
    // Windows (drivers e firmware), Intel e NVIDIA.
    assert_eq!(quantas(&chamadas, Acao::Instalar), 2);
    assert_eq!(quantas(&chamadas, Acao::AssistenteIntel), 1);
    assert_eq!(quantas(&chamadas, Acao::Executar), 1);
}

#[test]
fn terminal_pula_o_firmware_sem_confirmacao() {
    let (servico, chamadas) = montar(vec![]);
    let (r, texto) = terminal(&servico, "SIM\nnao\n");
    assert_eq!(r, Ok(true));
    assert!(texto.contains("Firmware pulado"));
    assert_eq!(quantas(&chamadas, Acao::Instalar), 1);
}

#[test]
fn terminal_nao_faz_nada_se_cancelar() {
    let (servico, chamadas) = montar(vec![]);
    let (r, texto) = terminal(&servico, "nao\n");
    assert_eq!(r, Ok(true));
    assert!(texto.contains("Nada foi instalado"));
    assert_eq!(quantas(&chamadas, Acao::Instalar), 0);
    assert_eq!(quantas(&chamadas, Acao::Baixar), 0);
}

#[test]
fn terminal_continua_os_drivers_mas_nao_grava_firmware_depois_de_falha() {
    let (servico, chamadas) = montar(vec![(Acao::Baixar, Err("caiu a rede"))]);
    let (r, texto) = terminal(&servico, "SIM\nFIRMWARE\n");
    assert_eq!(r, Ok(false));
    assert!(texto.contains("caiu a rede") && texto.contains("pulado porque houve uma falha"));
    assert_eq!(quantas(&chamadas, Acao::Instalar), 1);
}

#[test]
fn terminal_mostra_item_do_windows_que_falhou() {
    let (servico, _) = montar(vec![(Acao::Instalar, Ok("item\t4\tDriver X\n"))]);
    let (r, texto) = terminal(&servico, "SIM\n");
    assert_eq!(r, Ok(false));
    assert!(texto.contains("Falhou: Driver X"), "{texto}");
}

#[test]
fn terminal_exige_administrador_antes_de_procurar() {
    let (servico, chamadas) = montar(vec![(Acao::Administrador, Ok("False"))]);
    assert_eq!(terminal(&servico, "").0, Err(Erro::SemAdministrador));
    assert_eq!(*chamadas.lock().unwrap(), vec![Acao::Administrador]);
}

#[test]
fn terminal_avisa_quando_nao_ha_o_que_fazer() {
    let (servico, _) = montar(vec![
        (Acao::Buscar, Ok("")),
        (Acao::Detectar, Ok("pc\tX\tY\n")),
    ]);
    let (r, texto) = terminal(&servico, "");
    assert_eq!(r, Ok(true));
    assert!(texto.contains("Nada para instalar"), "{texto}");
}
