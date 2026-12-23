//! Servidor de ponta a ponta, por uma conexão de verdade.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread::JoinHandle;
use zenite::nucleo::servico::Servico;
use zenite::sistema::demo::{Demo, ID_SOM};
use zenite::web::servidor::Servidor;

fn ligar() -> (u16, JoinHandle<()>) {
    let escuta = TcpListener::bind("127.0.0.1:0").unwrap();
    let porta = escuta.local_addr().unwrap().port();
    let servidor = Arc::new(Servidor::new(
        Servico::new(Box::new(Demo)),
        "segredo".into(),
        porta,
    ));
    (porta, std::thread::spawn(move || servidor.servir(escuta)))
}

fn pedir(porta: u16, metodo: &str, caminho: &str, token: &str, corpo: &str) -> String {
    let host = format!("127.0.0.1:{porta}");
    pedir_como(porta, &host, metodo, caminho, token, corpo)
}

fn pedir_como(
    porta: u16,
    host: &str,
    metodo: &str,
    caminho: &str,
    token: &str,
    corpo: &str,
) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", porta)).unwrap();
    write!(
        c,
        "{metodo} {caminho} HTTP/1.1\r\nHost: {host}\r\nX-Token: {token}\r\n\
         Content-Length: {}\r\n\r\n{corpo}",
        corpo.len()
    )
    .unwrap();
    let mut resposta = String::new();
    c.read_to_string(&mut resposta).unwrap();
    resposta
}

#[test]
fn entrega_a_interface() {
    let (porta, _) = ligar();
    for (caminho, trecho) in [
        ("/", "<title>Zênite</title>"),
        ("/estilo.css", "--laranja"),
        ("/logica.js", "contarCategorias"),
        ("/app.js", "verificar()"),
        ("/logo.svg", "<svg"),
    ] {
        let r = pedir(porta, "GET", caminho, "", "");
        assert!(
            r.starts_with("HTTP/1.1 200") && r.contains(trecho),
            "{caminho}"
        );
        assert!(r.contains("Content-Security-Policy"));
    }
    assert!(pedir(porta, "GET", "/nada", "", "").starts_with("HTTP/1.1 404"));
    assert!(pedir(porta, "GET", "/api/nada", "segredo", "").starts_with("HTTP/1.1 404"));
}

#[test]
fn api_exige_token_e_host_local() {
    let (porta, _) = ligar();
    for caminho in ["/api/hardware", "/api/atualizacoes", "/api/fabricantes"] {
        assert!(pedir(porta, "GET", caminho, "errado", "").starts_with("HTTP/1.1 403"));
    }
    assert!(pedir(porta, "POST", "/api/sair", "", "").starts_with("HTTP/1.1 403"));
    let r = pedir_como(
        porta,
        "site-malicioso.test",
        "GET",
        "/api/hardware",
        "segredo",
        "",
    );
    assert!(r.starts_with("HTTP/1.1 403"));
}

#[test]
fn fluxo_completo_verificar_e_instalar() {
    let (porta, _) = ligar();
    let hw = pedir(porta, "GET", "/api/hardware", "segredo", "");
    assert!(hw.contains("Webcam HD") && hw.contains("Adaptador Bluetooth"));
    let lista = pedir(porta, "GET", "/api/atualizacoes", "segredo", "");
    assert!(lista.contains(ID_SOM) && lista.contains(r#""firmware":true"#));
    let fab = pedir(porta, "GET", "/api/fabricantes", "segredo", "");
    assert!(fab.contains(r#""disponivel":"621.47""#) && fab.contains("BIOS"));
    let corpo = format!("ids={ID_SOM}&confirmacao=SIM");
    let r = pedir(porta, "POST", "/api/instalar", "segredo", &corpo);
    assert!(r.starts_with("HTTP/1.1 200") && r.contains(r#""ok":true"#));
    let r = pedir(
        porta,
        "POST",
        "/api/instalar",
        "segredo",
        "ids=&confirmacao=SIM",
    );
    assert!(r.starts_with("HTTP/1.1 400") && r.contains("erro"));
}

#[test]
fn encerra_quando_a_interface_pede() {
    let (porta, linha) = ligar();
    assert!(pedir(porta, "POST", "/api/sair", "segredo", "").starts_with("HTTP/1.1 200"));
    linha.join().unwrap();
}

#[test]
fn entrega_o_plano() {
    let (porta, _) = ligar();
    pedir(porta, "GET", "/api/atualizacoes", "segredo", "");
    pedir(porta, "GET", "/api/fabricantes", "segredo", "");
    let r = pedir(porta, "GET", "/api/plano", "segredo", "");
    assert!(r.contains(r#""alvo":"windows""#) && r.contains(r#""alvo":"fabricante""#));
    assert!(pedir(porta, "GET", "/api/plano", "", "").starts_with("HTTP/1.1 403"));
}

#[test]
fn atualiza_o_zenite_e_encerra_para_reabrir() {
    let (porta, servidor) = ligar();
    let r = pedir(porta, "GET", "/api/versao", "segredo", "");
    assert!(r.contains(r#""nova":"v99.0.0""#), "{r}");
    assert!(pedir(porta, "POST", "/api/atualizar-zenite", "", "").starts_with("HTTP/1.1 403"));
    let r = pedir(porta, "POST", "/api/atualizar-zenite", "segredo", "");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    servidor.join().unwrap();
}

#[test]
fn instala_do_fabricante_e_informa_o_andamento() {
    let (porta, _) = ligar();
    pedir(porta, "GET", "/api/fabricantes", "segredo", "");
    let r = pedir(
        porta,
        "POST",
        "/api/fabricante",
        "segredo",
        "id=1&confirmacao=",
    );
    assert!(r.starts_with("HTTP/1.1 400"), "{r}");
    let r = pedir(
        porta,
        "POST",
        "/api/fabricante",
        "segredo",
        "id=1&confirmacao=SIM",
    );
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    let r = pedir(porta, "GET", "/api/progresso", "segredo", "");
    assert!(
        r.contains(r#""fase":"""#) && r.contains(r#""total":0"#),
        "{r}"
    );
    assert!(pedir(porta, "GET", "/api/nada", "segredo", "").starts_with("HTTP/1.1 404"));
}
