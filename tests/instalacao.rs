//! Regras de instalação, com um Windows falso que registra o que foi pedido.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use zenite::erro::Erro;
use zenite::nucleo::servico::Servico;
use zenite::sistema::demo::{Demo, ID_BLUETOOTH, ID_FIRMWARE, ID_SOM};
use zenite::sistema::shell::{Acao, Shell};

#[derive(Default, Clone)]
struct Falso {
    respostas: HashMap<&'static str, Result<String, Erro>>,
    chamadas: Arc<Mutex<Vec<Acao>>>,
}

impl Falso {
    fn com(mut self, acao: &'static str, resposta: Result<&str, &str>) -> Self {
        self.respostas
            .insert(acao, resposta.map(String::from).map_err(sistema));
        self
    }
}

impl Shell for Falso {
    fn executar(&self, acao: Acao, script: &str) -> Result<String, Erro> {
        self.chamadas.lock().unwrap().push(acao);
        match self.respostas.get(format!("{acao:?}").as_str()) {
            Some(r) => r.clone(),
            None => Demo.executar(acao, script),
        }
    }
}

fn sistema(mensagem: &str) -> Erro {
    Erro::Sistema(mensagem.into())
}

fn preparar(falso: Falso) -> (Servico, Arc<Mutex<Vec<Acao>>>) {
    let chamadas = falso.chamadas.clone();
    let app = Servico::new(Box::new(falso));
    app.atualizacoes().unwrap();
    chamadas.lock().unwrap().clear();
    (app, chamadas)
}

fn instalou(chamadas: &Mutex<Vec<Acao>>) -> bool {
    chamadas.lock().unwrap().contains(&Acao::Instalar)
}

#[test]
fn instala_drivers_depois_do_ponto_de_restauracao() {
    let (app, chamadas) = preparar(Falso::default());
    let json = app.instalar(&[ID_SOM, ID_BLUETOOTH], "SIM").unwrap();
    assert!(json.contains(r#""ok":true"#) && json.contains(r#""reiniciar":true"#));
    assert_eq!(
        *chamadas.lock().unwrap(),
        vec![
            Acao::Administrador,
            Acao::PontoDeRestauracao,
            Acao::Instalar
        ]
    );
}

#[test]
fn firmware_confere_a_energia_antes_e_depois_do_ponto() {
    let (app, chamadas) = preparar(Falso::default());
    app.instalar(&[ID_FIRMWARE], "FIRMWARE").unwrap();
    assert_eq!(
        *chamadas.lock().unwrap(),
        vec![
            Acao::Administrador,
            Acao::Energia,
            Acao::PontoDeRestauracao,
            Acao::Energia,
            Acao::Instalar
        ]
    );
}

#[test]
fn recusa_confirmacao_errada() {
    let (app, chamadas) = preparar(Falso::default());
    assert_eq!(
        app.instalar(&[ID_SOM], "sim"),
        Err(Erro::Confirmacao("SIM"))
    );
    assert_eq!(
        app.instalar(&[ID_FIRMWARE], "SIM"),
        Err(Erro::Confirmacao("FIRMWARE"))
    );
    assert!(!instalou(&chamadas));
}

#[test]
fn recusa_sem_administrador() {
    let (app, chamadas) = preparar(Falso::default().com("Administrador", Ok("False")));
    assert_eq!(app.instalar(&[ID_SOM], "SIM"), Err(Erro::SemAdministrador));
    assert!(!instalou(&chamadas));
}

#[test]
fn recusa_firmware_na_bateria() {
    let (app, chamadas) = preparar(Falso::default().com("Energia", Ok("Offline")));
    assert_eq!(
        app.instalar(&[ID_FIRMWARE], "FIRMWARE"),
        Err(Erro::SemEnergia)
    );
    assert!(!instalou(&chamadas));
}

#[test]
fn nao_instala_se_o_ponto_de_restauracao_falhar() {
    let (app, chamadas) =
        preparar(Falso::default().com("PontoDeRestauracao", Err("proteção desligada")));
    let erro = app.instalar(&[ID_SOM], "SIM").unwrap_err();
    assert!(matches!(erro, Erro::PontoDeRestauracao(_)));
    assert!(!instalou(&chamadas));
}

#[test]
fn recusa_lista_vazia_ou_id_desconhecido() {
    let (app, chamadas) = preparar(Falso::default());
    assert_eq!(app.instalar(&[], "SIM"), Err(Erro::NadaSelecionado));
    assert_eq!(
        app.instalar(&["44444444-4444-4444-4444-444444444444"], "SIM"),
        Err(Erro::AtualizacaoDesconhecida)
    );
    assert!(!instalou(&chamadas));
}

#[test]
fn informa_item_que_falhou() {
    let falso = Falso::default().com("Instalar", Ok("item\t4\tDriver X\nreiniciar\t0\t\n"));
    let (app, _) = preparar(falso);
    let json = app.instalar(&[ID_SOM], "SIM").unwrap();
    assert!(json.contains(r#""ok":false"#) && json.contains(r#""reiniciar":false"#));
}

#[test]
fn erros_do_windows_chegam_a_interface() {
    let app = Servico::new(Box::new(
        Falso::default()
            .com("Buscar", Err("sem internet"))
            .com("Detectar", Err("WMI parado")),
    ));
    assert_eq!(app.atualizacoes(), Err(sistema("sem internet")));
    assert_eq!(app.hardware(), Err(sistema("WMI parado")));
}

#[test]
fn hardware_traz_todas_as_categorias() {
    let json = Servico::new(Box::new(Demo)).hardware().unwrap();
    for categoria in [
        "Vídeo",
        "Som",
        "Câmera",
        "Bluetooth",
        "Rede",
        "Armazenamento",
        "Outros",
    ] {
        assert!(json.contains(categoria), "faltou {categoria}");
    }
}

fn fabricantes(falso: Falso) -> String {
    Servico::new(Box::new(falso)).fabricantes().unwrap()
}

#[test]
fn avisa_video_desatualizado_e_bios_em_dia() {
    let json = fabricantes(Falso::default());
    assert!(json.contains(r#""instalado":"566.07","disponivel":"621.47""#));
    assert!(json.contains(r#""instalado":"100","disponivel":"100""#));
    assert!(json.contains("desatualizado") && json.contains("emDia"));
    // A Intel não tem consulta automática.
    assert!(json.contains("naoVerificado"));
}

#[test]
fn falha_de_internet_nao_derruba_a_verificacao() {
    let json = fabricantes(
        Falso::default()
            .com("Nvidia", Err("sem rede"))
            .com("BiosAsus", Err("sem rede")),
    );
    assert!(json.contains("Não consegui falar com a NVIDIA"));
    assert!(json.contains("Não consegui falar com a ASUS"));
}

#[test]
fn ignora_link_que_nao_e_da_nvidia() {
    let json =
        fabricantes(Falso::default().com("Nvidia", Ok("621.47\thoje\thttps://golpe.test/x\n")));
    assert!(!json.contains("golpe.test"));
}
