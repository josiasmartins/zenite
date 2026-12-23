//! Servidor local que entrega a interface. Escuta só em 127.0.0.1 e a API
//! exige o token desta execução, para que outros sites não a acionem.

use crate::erro::Erro;
use crate::nucleo::servico::Servico;
use crate::web::json::{objeto, texto};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

const HTML: &str = include_str!("assets/index.html");
const CSS: &str = include_str!("assets/estilo.css");
const LOGICA: &str = include_str!("assets/logica.js");
const JS: &str = include_str!("assets/app.js");
const LOGO: &str = include_str!("assets/logo.svg");

const LIMITE_CABECALHO: u64 = 16 * 1024;
const LIMITE_CORPO: usize = 8 * 1024;

pub struct Pedido {
    pub metodo: String,
    pub caminho: String,
    pub host: String,
    pub token: String,
    pub corpo: String,
}

pub struct Resposta {
    pub status: u16,
    pub tipo: &'static str,
    pub corpo: String,
}

pub struct Servidor {
    servico: Servico,
    token: String,
    porta: u16,
    encerrar: AtomicBool,
}

fn resposta(status: u16, tipo: &'static str, corpo: impl Into<String>) -> Resposta {
    Resposta {
        status,
        tipo,
        corpo: corpo.into(),
    }
}

fn erro(status: u16, mensagem: &str) -> Resposta {
    resposta(
        status,
        "application/json",
        objeto(&[("erro", texto(mensagem))]),
    )
}

fn status(e: &Erro) -> u16 {
    match e {
        Erro::Sistema(_) | Erro::PontoDeRestauracao(_) => 500,
        Erro::SemAdministrador => 403,
        Erro::InstalacaoEmAndamento => 409,
        Erro::Confirmacao(_)
        | Erro::NadaSelecionado
        | Erro::AtualizacaoDesconhecida
        | Erro::IdInvalido(_)
        | Erro::SemEnergia => 400,
    }
}

/// Lê `chave=valor&...`. Os valores aceitos (GUIDs e palavras) não usam escape.
fn campo<'a>(corpo: &'a str, chave: &str) -> &'a str {
    corpo
        .split('&')
        .filter_map(|par| par.split_once('='))
        .find(|(c, _)| *c == chave)
        .map_or("", |(_, v)| v)
}

impl Servidor {
    pub fn new(servico: Servico, token: String, porta: u16) -> Self {
        Self {
            servico,
            token,
            porta,
            encerrar: AtomicBool::new(false),
        }
    }

    /// Executável a reabrir, se o Zênite acabou de se atualizar.
    pub fn reiniciar_em(&self) -> Option<PathBuf> {
        self.servico.reiniciar_em()
    }

    pub fn responder(&self, p: &Pedido) -> Resposta {
        if p.host != format!("127.0.0.1:{}", self.porta) {
            return erro(403, "Host não permitido.");
        }
        if p.metodo == "GET" {
            match p.caminho.as_str() {
                "/" => return resposta(200, "text/html", HTML),
                "/estilo.css" => return resposta(200, "text/css", CSS),
                "/logica.js" => return resposta(200, "text/javascript", LOGICA),
                "/app.js" => return resposta(200, "text/javascript", JS),
                "/logo.svg" => return resposta(200, "image/svg+xml", LOGO),
                _ => {}
            }
        }
        if !p.caminho.starts_with("/api/") {
            return erro(404, "Página não encontrada.");
        }
        if p.token != self.token {
            return erro(403, "Acesso negado. Abra o Zênite novamente.");
        }
        let resultado = match (p.metodo.as_str(), p.caminho.as_str()) {
            ("GET", "/api/hardware") => self.servico.hardware(),
            ("GET", "/api/atualizacoes") => self.servico.atualizacoes(),
            ("GET", "/api/fabricantes") => self.servico.fabricantes(),
            ("GET", "/api/plano") => self.servico.plano_json(),
            ("GET", "/api/progresso") => self.servico.progresso(),
            ("GET", "/api/versao") => self.servico.versao_json(),
            // Depois da troca, este processo encerra e o novo é aberto.
            ("POST", "/api/atualizar-zenite") => self.servico.atualizar_zenite().map(|_| {
                self.encerrar.store(true, Ordering::SeqCst);
                "{}".into()
            }),
            ("POST", "/api/fabricante") => self
                .servico
                .instalar_do_fabricante(campo(&p.corpo, "id"), campo(&p.corpo, "confirmacao")),
            ("POST", "/api/instalar") => {
                let ids: Vec<&str> = campo(&p.corpo, "ids")
                    .split(',')
                    .filter(|i| !i.is_empty())
                    .collect();
                self.servico.instalar(&ids, campo(&p.corpo, "confirmacao"))
            }
            ("POST", "/api/sair") => {
                if self.servico.instalando() {
                    Err(Erro::InstalacaoEmAndamento)
                } else {
                    self.encerrar.store(true, Ordering::SeqCst);
                    Ok("{}".into())
                }
            }
            _ => return erro(404, "Página não encontrada."),
        };
        match resultado {
            Ok(json) => resposta(200, "application/json", json),
            Err(e) => erro(status(&e), &e.to_string()),
        }
    }

    fn atender(&self, mut conexao: TcpStream) -> std::io::Result<()> {
        conexao.set_read_timeout(Some(Duration::from_secs(10)))?;
        let Some(pedido) = ler_pedido(&conexao)? else {
            return Ok(());
        };
        let r = self.responder(&pedido);
        write!(
            conexao,
            "HTTP/1.1 {} {}\r\nContent-Type: {}; charset=utf-8\r\nContent-Length: {}\r\n\
             Cache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\n\
             Content-Security-Policy: default-src 'self'; frame-ancestors 'none'\r\n\
             Connection: close\r\n\r\n",
            r.status,
            if r.status == 200 { "OK" } else { "Erro" },
            r.tipo,
            r.corpo.len()
        )?;
        conexao.write_all(r.corpo.as_bytes())
    }

    /// Atende conexões até a interface pedir para encerrar.
    pub fn servir(self: Arc<Self>, escuta: TcpListener) {
        for conexao in escuta.incoming() {
            if self.encerrar.load(Ordering::SeqCst) {
                break;
            }
            let Ok(conexao) = conexao else { continue };
            let servidor = Arc::clone(&self);
            std::thread::spawn(move || {
                // Uma conexão perdida não deve derrubar o programa.
                let _ = servidor.atender(conexao);
                if servidor.encerrar.load(Ordering::SeqCst) {
                    // Acorda o laço principal para ele perceber o encerramento.
                    let _ = TcpStream::connect(("127.0.0.1", servidor.porta));
                }
            });
        }
    }
}

fn ler_pedido(conexao: &TcpStream) -> std::io::Result<Option<Pedido>> {
    let mut leitor = BufReader::new(conexao);
    let mut cabecalho = (&mut leitor).take(LIMITE_CABECALHO);
    let mut linha = String::new();
    cabecalho.read_line(&mut linha)?;
    let mut partes = linha.split_whitespace();
    let (Some(metodo), Some(caminho)) = (partes.next(), partes.next()) else {
        return Ok(None);
    };
    let mut pedido = Pedido {
        metodo: metodo.into(),
        caminho: caminho.into(),
        host: String::new(),
        token: String::new(),
        corpo: String::new(),
    };
    let mut tamanho = 0;
    loop {
        let mut linha = String::new();
        if cabecalho.read_line(&mut linha)? == 0 {
            return Ok(None);
        }
        let Some((nome, valor)) = linha.trim_end().split_once(':') else {
            break;
        };
        let valor = valor.trim();
        match nome.to_ascii_lowercase().as_str() {
            "host" => pedido.host = valor.into(),
            "x-token" => pedido.token = valor.into(),
            "content-length" => tamanho = valor.parse().unwrap_or(usize::MAX),
            _ => {}
        }
    }
    if tamanho > LIMITE_CORPO {
        return Ok(None);
    }
    let mut corpo = vec![0; tamanho];
    leitor.read_exact(&mut corpo)?;
    pedido.corpo = String::from_utf8_lossy(&corpo).into_owned();
    Ok(Some(pedido))
}
