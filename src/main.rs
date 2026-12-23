use std::net::TcpListener;
use std::process::{Command, ExitCode};
use std::sync::Arc;
use zenite::nucleo::proprio;
use zenite::nucleo::servico::Servico;
use zenite::sistema::demo::Demo;
use zenite::sistema::shell::{rodar, PowerShell, Shell};
use zenite::terminal;
use zenite::web::servidor::Servidor;

const SCRIPT_TOKEN: &str = "
$bytes = New-Object byte[] 24
[Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
-join ($bytes | ForEach-Object { $_.ToString('x2') })
";

fn main() -> ExitCode {
    match iniciar() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Erro: {e}");
            ExitCode::FAILURE
        }
    }
}

fn iniciar() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    const OPCOES: [&str; 4] = [
        "--demo",
        "--sem-janela",
        "--atualizar-tudo",
        "--atualizar-zenite",
    ];
    if let Some(a) = args.iter().find(|a| !OPCOES.contains(&a.as_str())) {
        return Err(format!("opção desconhecida: {a}. Use: {}.", OPCOES.join(", ")).into());
    }
    let tem = |opcao: &str| args.iter().any(|a| a == opcao);

    apagar_anterior();

    let shell: Box<dyn Shell> = if tem("--demo") {
        Box::new(Demo)
    } else {
        Box::new(PowerShell)
    };
    if tem("--atualizar-zenite") {
        let servico = Servico::new(shell);
        match servico.versao_nova()? {
            None => println!("Você já tem a versão mais recente ({}).", proprio::VERSAO),
            Some(tag) => {
                println!("Baixando o Zênite {tag}...");
                let destino = servico.atualizar_zenite()?;
                println!("Atualizado: {}", destino.display());
            }
        }
        return Ok(());
    }
    if tem("--atualizar-tudo") {
        let tudo_certo = terminal::atualizar_tudo(
            &Servico::new(shell),
            &mut std::io::stdin().lock(),
            &mut std::io::stdout(),
        )?;
        return if tudo_certo {
            Ok(())
        } else {
            Err("uma ou mais atualizações falharam.".into())
        };
    }
    let token = rodar(SCRIPT_TOKEN)?.trim().to_string();
    if token.len() != 48 {
        return Err("não foi possível gerar o token de segurança.".into());
    }
    let escuta = TcpListener::bind("127.0.0.1:0")?;
    let porta = escuta.local_addr()?.port();
    // O token vai depois do #, que o navegador não envia a nenhum servidor.
    let url = format!("http://127.0.0.1:{porta}/#{token}");

    println!("Zênite aberto. Deixe esta janela aberta enquanto usar o programa.");
    println!("{url}");
    if !tem("--sem-janela") {
        abrir_janela(&url);
    }
    let servidor = Arc::new(Servidor::new(Servico::new(shell), token, porta));
    Arc::clone(&servidor).servir(escuta);
    if let Some(novo) = servidor.reiniciar_em() {
        // Na demonstração nada é trocado, então reabre o próprio arquivo.
        let novo = if novo.exists() {
            novo
        } else {
            std::env::current_exe()?
        };
        Command::new(novo).args(&args).spawn()?;
    }
    Ok(())
}

/// Remove o executável deixado pela última atualização.
fn apagar_anterior() {
    let Ok(atual) = std::env::current_exe() else {
        return;
    };
    let antigo = atual.with_file_name(proprio::ANTERIOR);
    if antigo.exists() {
        // O processo antigo pode ainda estar terminando.
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_secs(3));
            let _ = std::fs::remove_file(antigo);
        });
    }
}

/// Janela sem barra de navegador pelo Edge; se não der, usa o navegador padrão.
fn abrir_janela(url: &str) {
    let edge = ["ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(std::env::var_os)
        .map(|p| std::path::Path::new(&p).join("Microsoft/Edge/Application/msedge.exe"))
        .find(|p| p.exists());
    let abriu = edge.is_some_and(|e| Command::new(e).arg(format!("--app={url}")).spawn().is_ok());
    if !abriu && Command::new("explorer.exe").arg(url).spawn().is_err() {
        println!("Abra o endereço acima no navegador.");
    }
}
