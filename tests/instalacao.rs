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
    assert!(json.contains("32.0.101.7092"), "a Intel vem do catálogo");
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
    let json = fabricantes(Falso::default().com(
        "Nvidia",
        Ok("621.47\thoje\thttps://golpe.test/x\thttps://golpe.test/v.exe\n"),
    ));
    assert!(!json.contains("golpe.test"));
}

const BIOS_NOVA: &str = "101\t2026/01/01\thttps://dlcdnets.asus.com/b.exe\n";

/// No computador de demonstração: 0 é a Intel, 1 a NVIDIA e 2 a BIOS.
fn com_ofertas(falso: Falso) -> (Servico, Arc<Mutex<Vec<Acao>>>) {
    let chamadas = falso.chamadas.clone();
    let app = Servico::new(Box::new(falso));
    app.fabricantes().unwrap();
    chamadas.lock().unwrap().clear();
    (app, chamadas)
}

#[test]
fn baixa_e_instala_o_driver_de_video() {
    let (app, chamadas) = com_ofertas(Falso::default());
    let json = app.instalar_do_fabricante("1", "SIM").unwrap();
    assert!(json.contains(r#""reiniciar":true"#));
    assert_eq!(
        *chamadas.lock().unwrap(),
        vec![
            Acao::Administrador,
            Acao::PontoDeRestauracao,
            Acao::Tamanho,
            Acao::Baixar,
            Acao::Executar
        ]
    );
    assert!(app.progresso().unwrap().contains(r#""fase":"""#));
}

#[test]
fn bios_exige_carregador_antes_e_depois_do_download() {
    let (app, chamadas) = com_ofertas(Falso::default().com("BiosAsus", Ok(BIOS_NOVA)));
    app.instalar_do_fabricante("2", "FIRMWARE").unwrap();
    assert_eq!(
        *chamadas.lock().unwrap(),
        vec![
            Acao::Administrador,
            Acao::Energia,
            Acao::PontoDeRestauracao,
            Acao::Tamanho,
            Acao::Baixar,
            Acao::Energia,
            Acao::Executar
        ]
    );
}

#[test]
fn intel_e_baixada_do_catalogo_sem_outros_programas() {
    let (app, chamadas) = com_ofertas(Falso::default());
    let r = app.instalar_do_fabricante("0", "SIM").unwrap();
    assert!(r.contains("Driver instalado"), "{r}");
    assert_eq!(
        *chamadas.lock().unwrap(),
        vec![
            Acao::Administrador,
            Acao::PontoDeRestauracao,
            Acao::CatalogoLink,
            Acao::Tamanho,
            Acao::Baixar,
            Acao::Executar
        ]
    );
}

#[test]
fn explica_quando_o_windows_mantem_o_driver_atual() {
    let (app, _) = com_ofertas(Falso::default().com("Executar", Ok("259")));
    let r = app.instalar_do_fabricante("0", "SIM").unwrap();
    assert!(r.contains("manteve o driver atual"), "{r}");
}

#[test]
fn link_de_fora_da_microsoft_nao_e_baixado() {
    let (app, chamadas) =
        com_ofertas(Falso::default().com("CatalogoLink", Ok("https://golpe.test/a.cab\tAb=")));
    assert!(app.instalar_do_fabricante("0", "SIM").is_err());
    assert!(!chamadas.lock().unwrap().contains(&Acao::Baixar));
}

#[test]
fn nao_baixa_sem_confirmacao_administrador_ou_oferta() {
    let (app, chamadas) = com_ofertas(Falso::default());
    assert_eq!(
        app.instalar_do_fabricante("1", ""),
        Err(Erro::Confirmacao("SIM"))
    );
    // A BIOS em dia não oferece nada para baixar.
    for id in ["2", "9", "x"] {
        assert_eq!(
            app.instalar_do_fabricante(id, "SIM"),
            Err(Erro::AtualizacaoDesconhecida)
        );
    }
    assert!(chamadas.lock().unwrap().is_empty());

    let (app, chamadas) = com_ofertas(Falso::default().com("Administrador", Ok("False")));
    assert_eq!(
        app.instalar_do_fabricante("1", "SIM"),
        Err(Erro::SemAdministrador)
    );
    assert!(!chamadas.lock().unwrap().contains(&Acao::Baixar));
}

#[test]
fn para_no_download_com_falha_e_no_instalador_com_erro() {
    let (app, chamadas) = com_ofertas(Falso::default().com("Baixar", Err("sem rede")));
    assert_eq!(
        app.instalar_do_fabricante("1", "SIM"),
        Err(sistema("sem rede"))
    );
    assert!(!chamadas.lock().unwrap().contains(&Acao::Executar));

    let (app, _) = com_ofertas(Falso::default().com("Executar", Ok("-1\n")));
    let erro = app.instalar_do_fabricante("1", "SIM").unwrap_err();
    assert!(erro.to_string().contains("código -1"));
}

#[test]
fn qualquer_peca_com_driver_novo_vira_oferta() {
    let pc = "dev\tNet\tWi-Fi\tIntel\t1.0.0.0\t2024-01-01\t0\tPCI\\x\tPCI\\VEN_8086&DEV_2725\n";
    let linha = "0\tid-wifi\tWindows 11\t9/2/2026\t2.0.0.0\n";
    let falso = Falso::default()
        .com("Detectar", Ok(pc))
        .com("Catalogo", Ok(linha));
    let app = Servico::new(Box::new(falso));
    let ofertas = app.consultar_fabricantes().unwrap();
    let wifi = ofertas.iter().find(|o| o.componente == "Wi-Fi").unwrap();
    assert_eq!((wifi.tipo, wifi.disponivel.as_str()), ("Rede", "2.0.0.0"));
    assert!(wifi.pacote.is_some());
}

#[test]
fn catalogo_fora_do_ar_nao_vira_em_dia() {
    let app = Servico::new(Box::new(Falso::default().com("Catalogo", Err("sem rede"))));
    let ofertas = app.consultar_fabricantes().unwrap();
    let intel = ofertas
        .iter()
        .find(|o| o.componente.contains("Intel"))
        .unwrap();
    assert!(
        intel.explicacao.contains("Não consegui consultar"),
        "{}",
        intel.explicacao
    );
}

#[test]
fn atualiza_o_proprio_zenite_na_ordem_certa() {
    let (app, chamadas) = preparar(Falso::default());
    assert!(app.atualizar_zenite().is_ok());
    assert!(app.reiniciar_em().is_some());
    assert_eq!(
        *chamadas.lock().unwrap(),
        vec![
            Acao::Versao,
            Acao::Tamanho,
            Acao::Baixar,
            Acao::Baixar,
            Acao::Trocar
        ]
    );
}

#[test]
fn nao_reabre_se_a_troca_falhar_ou_nao_houver_versao_nova() {
    let (app, _) = preparar(Falso::default().com("Trocar", Err("hash diferente")));
    assert_eq!(app.atualizar_zenite(), Err(sistema("hash diferente")));
    assert_eq!(app.reiniciar_em(), None);

    let (app, chamadas) = preparar(Falso::default().com("Versao", Ok("v0.0.1")));
    assert!(app.atualizar_zenite().is_err());
    assert_eq!(*chamadas.lock().unwrap(), vec![Acao::Versao]);
}
