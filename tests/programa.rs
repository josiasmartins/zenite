//! O executável de verdade, no modo de demonstração: opções, servidor e reabertura.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Output, Stdio};
use std::time::{Duration, Instant};

const PROGRAMA: &str = env!("CARGO_BIN_EXE_zenite");

fn executar(args: &[&str], entrada: &str) -> Output {
    let mut filho = Command::new(PROGRAMA)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    filho
        .stdin
        .take()
        .unwrap()
        .write_all(entrada.as_bytes())
        .unwrap();
    filho.wait_with_output().unwrap()
}

fn texto(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn opcao_desconhecida_encerra_com_erro() {
    let r = executar(&["--apagar-tudo"], "");
    assert!(!r.status.success());
    assert!(texto(&r.stderr).contains("--atualizar-zenite"));
}

#[test]
fn atualizar_tudo_pelo_terminal() {
    let r = executar(&["--demo", "--atualizar-tudo"], "SIM\nFIRMWARE\n");
    let saida = texto(&r.stdout);
    assert!(r.status.success(), "{saida}");
    assert!(saida.contains("Terminado. Reinicie"), "{saida}");

    let r = executar(&["--demo", "--atualizar-tudo"], "nao\n");
    assert!(r.status.success());
    assert!(texto(&r.stdout).contains("Nada foi instalado"));
}

#[test]
fn atualizar_o_zenite_pelo_terminal() {
    let r = executar(&["--demo", "--atualizar-zenite"], "");
    let saida = texto(&r.stdout);
    assert!(r.status.success(), "{saida}");
    assert!(saida.contains("Baixando o Zênite v99.0.0") && saida.contains("Atualizado:"));
}

/// Programa aberto sem janela. É derrubado se o teste falhar no meio.
struct Aberto {
    processo: Child,
    saida: BufReader<ChildStdout>,
}

impl Aberto {
    fn abrir(programa: &Path) -> Self {
        let mut processo = Command::new(programa)
            .args(["--demo", "--sem-janela"])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let saida = BufReader::new(processo.stdout.take().unwrap());
        Self { processo, saida }
    }

    /// Porta e token do próximo endereço que o programa mostrar.
    fn endereco(&mut self) -> (u16, String) {
        loop {
            let mut linha = String::new();
            assert_ne!(self.saida.read_line(&mut linha).unwrap(), 0, "sem endereço");
            if let Some(resto) = linha.trim().strip_prefix("http://127.0.0.1:") {
                let (porta, token) = resto.split_once("/#").unwrap();
                return (porta.parse().unwrap(), token.to_string());
            }
        }
    }
}

impl Drop for Aberto {
    fn drop(&mut self) {
        let _ = self.processo.kill();
        let _ = self.processo.wait();
    }
}

fn pedir((porta, token): &(u16, String), metodo: &str, caminho: &str) -> String {
    let mut c = TcpStream::connect(("127.0.0.1", *porta)).unwrap();
    write!(
        c,
        "{metodo} {caminho} HTTP/1.1\r\nHost: 127.0.0.1:{porta}\r\nX-Token: {token}\r\n\
         Content-Length: 0\r\n\r\n"
    )
    .unwrap();
    let mut resposta = String::new();
    c.read_to_string(&mut resposta).unwrap();
    resposta
}

#[test]
fn abre_o_servidor_com_token_e_encerra_quando_pedido() {
    let mut app = Aberto::abrir(Path::new(PROGRAMA));
    let endereco = app.endereco();
    assert_eq!(endereco.1.len(), 48);
    assert!(pedir(&endereco, "GET", "/api/hardware").starts_with("HTTP/1.1 200"));
    pedir(&endereco, "POST", "/api/sair");
    assert!(app.processo.wait().unwrap().success());
}

#[test]
fn depois_de_se_atualizar_reabre_sozinho() {
    let mut app = Aberto::abrir(Path::new(PROGRAMA));
    let primeiro = app.endereco();
    let r = pedir(&primeiro, "POST", "/api/atualizar-zenite");
    assert!(r.starts_with("HTTP/1.1 200"), "{r}");
    assert!(app.processo.wait().unwrap().success());
    // O novo processo escreve na mesma saída, com outro token.
    let segundo = app.endereco();
    assert_ne!(primeiro.1, segundo.1);
    pedir(&segundo, "POST", "/api/sair");
}

#[test]
fn apaga_o_executavel_deixado_pela_atualizacao_anterior() {
    let pasta = std::env::temp_dir().join(format!("zenite-limpeza-{}", std::process::id()));
    std::fs::create_dir_all(&pasta).unwrap();
    let copia: PathBuf = pasta.join("zenite.exe");
    std::fs::copy(PROGRAMA, &copia).unwrap();
    let antigo = pasta.join("zenite-anterior.tmp");
    std::fs::write(&antigo, b"antigo").unwrap();

    let mut app = Aberto::abrir(&copia);
    let endereco = app.endereco();
    let prazo = Instant::now() + Duration::from_secs(20);
    while antigo.exists() && Instant::now() < prazo {
        std::thread::sleep(Duration::from_millis(200));
    }
    assert!(!antigo.exists());
    pedir(&endereco, "POST", "/api/sair");
    app.processo.wait().unwrap();
    std::fs::remove_dir_all(&pasta).unwrap();
}
