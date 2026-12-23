//! Regras do programa: o que mostrar e quando é seguro instalar.

use crate::erro::Erro;
use crate::nucleo::atualizacoes::{self, Atualizacao};
use crate::nucleo::download::{self, Pacote};
use crate::nucleo::fabricantes::{self, Verificacao};
use crate::nucleo::hardware::{self, Computador};
use crate::sistema::shell::{Acao, Shell};
use crate::web::json::{lista, objeto, texto};
use std::path::PathBuf;
use std::sync::Mutex;

pub const SCRIPT_ADMINISTRADOR: &str =
    "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent())\
     .IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)";
pub const SCRIPT_ENERGIA: &str = "Add-Type -AssemblyName System.Windows.Forms; \
     [System.Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus";
pub const SCRIPT_RESTAURACAO: &str =
    "Checkpoint-Computer -Description 'Zenite' -RestorePointType DEVICE_DRIVER_INSTALL";

pub struct Servico {
    shell: Box<dyn Shell>,
    /// Última busca. Só o que está aqui pode ser instalado.
    encontradas: Mutex<Vec<Atualizacao>>,
    instalando: Mutex<()>,
    /// Último inventário, para não ler o hardware duas vezes.
    computador: Mutex<Option<Computador>>,
    /// Última consulta aos fabricantes. Só o que está aqui pode ser baixado.
    ofertas: Mutex<Vec<Verificacao>>,
    progresso: Mutex<Progresso>,
    pasta: PathBuf,
}

#[derive(Default, Clone)]
struct Progresso {
    fase: &'static str,
    arquivo: PathBuf,
    total: u64,
}

impl Servico {
    pub fn new(shell: Box<dyn Shell>) -> Self {
        Self {
            shell,
            encontradas: Mutex::default(),
            instalando: Mutex::default(),
            computador: Mutex::default(),
            ofertas: Mutex::default(),
            progresso: Mutex::default(),
            pasta: std::env::temp_dir().join("zenite"),
        }
    }

    pub fn instalando(&self) -> bool {
        self.instalando.try_lock().is_err()
    }

    fn eh_administrador(&self) -> Result<bool, Erro> {
        let saida = self
            .shell
            .executar(Acao::Administrador, SCRIPT_ADMINISTRADOR)?;
        Ok(saida.trim() == "True")
    }

    fn exigir_energia(&self) -> Result<(), Erro> {
        let saida = self.shell.executar(Acao::Energia, SCRIPT_ENERGIA)?;
        if saida.trim() == "Online" {
            Ok(())
        } else {
            Err(Erro::SemEnergia)
        }
    }

    pub fn hardware(&self) -> Result<String, Erro> {
        let pc = hardware::detectar(self.shell.as_ref())?;
        let json = computador_json(&pc, self.eh_administrador()?);
        *self.computador.lock().map_err(trava_quebrada)? = Some(pc);
        Ok(json)
    }

    /// Versões mais novas de vídeo e BIOS informadas pelos fabricantes.
    pub fn fabricantes(&self) -> Result<String, Erro> {
        let conhecido = self.computador.lock().map_err(trava_quebrada)?.clone();
        let pc = match conhecido {
            Some(pc) => pc,
            None => hardware::detectar(self.shell.as_ref())?,
        };
        let achados = fabricantes::verificar(self.shell.as_ref(), &pc);
        let json = lista(achados.iter().enumerate().map(|(i, v)| {
            let acao = match v.pacote {
                Some(Pacote::Arquivo { .. }) => "instalar",
                Some(Pacote::AssistenteIntel) => "assistente",
                None => "",
            };
            objeto(&[
                ("id", i.to_string()),
                ("acao", texto(acao)),
                ("componente", texto(&v.componente)),
                ("tipo", texto(v.tipo)),
                ("instalado", texto(&v.instalado)),
                ("disponivel", texto(&v.disponivel)),
                ("data", texto(&v.data)),
                ("situacao", texto(v.situacao.codigo())),
                ("url", link(v.url.as_deref())),
                ("explicacao", texto(&v.explicacao)),
            ])
        }));
        *self.ofertas.lock().map_err(trava_quebrada)? = achados;
        Ok(json)
    }

    /// Quanto do download já chegou, para a barra de progresso.
    pub fn progresso(&self) -> Result<String, Erro> {
        let p = self.progresso.lock().map_err(trava_quebrada)?.clone();
        let baixado = std::fs::metadata(&p.arquivo).map_or(0, |m| m.len());
        Ok(objeto(&[
            ("fase", texto(p.fase)),
            ("baixado", baixado.to_string()),
            ("total", p.total.to_string()),
        ]))
    }

    fn fase(&self, fase: &'static str, arquivo: PathBuf, total: u64) {
        if let Ok(mut p) = self.progresso.lock() {
            *p = Progresso {
                fase,
                arquivo,
                total,
            };
        }
    }

    /// Baixa e instala a oferta `id` da última consulta aos fabricantes.
    pub fn instalar_do_fabricante(&self, id: &str, confirmacao: &str) -> Result<String, Erro> {
        let _trava = self
            .instalando
            .try_lock()
            .map_err(|_| Erro::InstalacaoEmAndamento)?;
        let oferta = self
            .ofertas
            .lock()
            .map_err(trava_quebrada)?
            .get(id.parse::<usize>().unwrap_or(usize::MAX))
            .cloned()
            .ok_or(Erro::AtualizacaoDesconhecida)?;
        let pacote = oferta.pacote.ok_or(Erro::AtualizacaoDesconhecida)?;
        let firmware = oferta.tipo == "BIOS";
        let palavra = if firmware { "FIRMWARE" } else { "SIM" };
        if confirmacao != palavra {
            return Err(Erro::Confirmacao(palavra));
        }
        if !self.eh_administrador()? {
            return Err(Erro::SemAdministrador);
        }
        if firmware {
            self.exigir_energia()?;
        }
        let resultado = self.aplicar(&pacote, firmware);
        self.fase("", PathBuf::new(), 0);
        let (mensagem, reiniciar) = resultado?;
        Ok(objeto(&[
            ("mensagem", texto(mensagem)),
            ("reiniciar", reiniciar.to_string()),
        ]))
    }

    fn aplicar(&self, pacote: &Pacote, firmware: bool) -> Result<(&'static str, bool), Erro> {
        self.fase("Criando ponto de restauração", PathBuf::new(), 0);
        self.shell
            .executar(Acao::PontoDeRestauracao, SCRIPT_RESTAURACAO)
            .map_err(|e| Erro::PontoDeRestauracao(e.to_string()))?;

        let Pacote::Arquivo { fabricante, url } = pacote else {
            self.fase("Instalando o assistente da Intel", PathBuf::new(), 0);
            self.shell
                .executar(Acao::AssistenteIntel, download::SCRIPT_ASSISTENTE_INTEL)?;
            return Ok((
                "Assistente da Intel instalado. Abra-o para instalar o driver de vídeo.",
                false,
            ));
        };

        let total = self
            .shell
            .executar(Acao::Tamanho, &download::script_tamanho(url))?
            .trim()
            .parse()
            .unwrap_or(0);
        let arquivo = self.pasta.join(format!("{fabricante:?}-instalador.exe"));
        self.fase("Baixando", arquivo.clone(), total);
        self.shell
            .executar(Acao::Baixar, &download::script_baixar(url, &arquivo))?;
        if firmware {
            // O download demora: confere de novo antes de gravar.
            self.exigir_energia()?;
        }
        self.fase("Conferindo a assinatura e instalando", PathBuf::new(), 0);
        let saida = self.shell.executar(
            Acao::Executar,
            &download::script_executar(*fabricante, &arquivo),
        )?;
        let codigo = saida.lines().last().unwrap_or_default().trim();
        // 1 e 3010: instalado, falta reiniciar.
        if !matches!(codigo, "0" | "1" | "3010") {
            return Err(Erro::Sistema(format!(
                "O instalador não concluiu (código {codigo})."
            )));
        }
        Ok((
            "Instalador concluído. Reinicie o computador para terminar.",
            true,
        ))
    }

    pub fn atualizacoes(&self) -> Result<String, Erro> {
        let achadas = atualizacoes::buscar(self.shell.as_ref())?;
        let json = lista(achadas.iter().map(|a| {
            objeto(&[
                ("id", texto(&a.id)),
                ("titulo", texto(&a.titulo)),
                ("classe", texto(&a.classe)),
                ("hardwareId", texto(&a.hardware_id)),
                ("data", texto(&a.data)),
                ("firmware", a.eh_firmware().to_string()),
            ])
        }));
        *self.encontradas.lock().map_err(trava_quebrada)? = achadas;
        Ok(json)
    }

    pub fn instalar(&self, ids: &[&str], confirmacao: &str) -> Result<String, Erro> {
        let _trava = self
            .instalando
            .try_lock()
            .map_err(|_| Erro::InstalacaoEmAndamento)?;

        let escolhidas: Vec<Atualizacao> = {
            let encontradas = self.encontradas.lock().map_err(trava_quebrada)?;
            ids.iter()
                .map(|id| {
                    encontradas
                        .iter()
                        .find(|a| a.id == *id)
                        .cloned()
                        .ok_or(Erro::AtualizacaoDesconhecida)
                })
                .collect::<Result<_, _>>()?
        };
        if escolhidas.is_empty() {
            return Err(Erro::NadaSelecionado);
        }

        let firmware = escolhidas.iter().any(Atualizacao::eh_firmware);
        let palavra = if firmware { "FIRMWARE" } else { "SIM" };
        if confirmacao != palavra {
            return Err(Erro::Confirmacao(palavra));
        }
        if !self.eh_administrador()? {
            return Err(Erro::SemAdministrador);
        }
        if firmware {
            self.exigir_energia()?;
        }
        self.shell
            .executar(Acao::PontoDeRestauracao, SCRIPT_RESTAURACAO)
            .map_err(|e| Erro::PontoDeRestauracao(e.to_string()))?;
        if firmware {
            // O ponto de restauração demora: confere de novo antes de gravar.
            self.exigir_energia()?;
        }

        let ids: Vec<&str> = escolhidas.iter().map(|a| a.id.as_str()).collect();
        let r = atualizacoes::instalar(self.shell.as_ref(), &ids)?;
        Ok(objeto(&[
            (
                "itens",
                lista(
                    r.itens
                        .iter()
                        .map(|(t, ok)| objeto(&[("titulo", texto(t)), ("ok", ok.to_string())])),
                ),
            ),
            ("reiniciar", r.reiniciar.to_string()),
        ]))
    }
}

fn trava_quebrada<T>(_: T) -> Erro {
    Erro::Sistema("Erro interno. Abra o Zênite novamente.".into())
}

fn link(url: Option<&str>) -> String {
    url.map(texto).unwrap_or_else(|| "null".into())
}

fn computador_json(pc: &Computador, administrador: bool) -> String {
    let dispositivos = lista(pc.dispositivos.iter().map(|d| {
        let categoria = d.categoria();
        let suporte = (categoria == "Vídeo")
            .then(|| hardware::suporte_video(&d.nome))
            .flatten();
        objeto(&[
            ("nome", texto(&d.nome)),
            ("categoria", texto(categoria)),
            ("fabricante", texto(&d.fabricante)),
            ("versao", texto(&d.versao)),
            ("data", texto(&d.data)),
            ("problema", d.problema.to_string()),
            (
                "hardwareIds",
                lista(d.hardware_ids.iter().map(|h| texto(h))),
            ),
            ("suporte", link(suporte)),
        ])
    }));
    objeto(&[
        ("fabricante", texto(&pc.fabricante)),
        ("modelo", texto(&pc.modelo)),
        ("placaMae", texto(&pc.placa_mae)),
        ("bios", texto(&pc.bios)),
        ("biosData", texto(&pc.bios_data)),
        ("suporte", link(hardware::suporte_fabricante(pc))),
        ("administrador", administrador.to_string()),
        ("dispositivos", dispositivos),
    ])
}
