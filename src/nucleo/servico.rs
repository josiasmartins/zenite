//! Regras do programa: o que mostrar e quando é seguro instalar.

use crate::erro::Erro;
use crate::nucleo::atualizacoes::{self, Atualizacao, Resultado};
use crate::nucleo::download::{self, Pacote};
use crate::nucleo::fabricantes::{self, Verificacao};
use crate::nucleo::hardware::{self, Computador};
use crate::nucleo::plano::{self, Alvo, Plano};
use crate::nucleo::proprio;
use crate::sistema::shell::{Acao, Shell};
use crate::web::json::{lista, objeto, texto};
use std::path::PathBuf;
use std::sync::Mutex;

pub const SCRIPT_ADMINISTRADOR: &str =
    "([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent())\
     .IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)";
pub const SCRIPT_ENERGIA: &str = "Add-Type -AssemblyName System.Windows.Forms; \
     [System.Windows.Forms.SystemInformation]::PowerStatus.PowerLineStatus";
/// Com a Proteção do Sistema desligada (comum no Windows 11) o ponto não é criado,
/// então ela é ligada no disco do Windows. A tela e o terminal avisam antes.
pub const SCRIPT_RESTAURACAO: &str = "
function Criar-Ponto { Checkpoint-Computer -Description 'Zenite' -RestorePointType DEVICE_DRIVER_INSTALL }
try { Criar-Ponto }
catch {
    Enable-ComputerRestore -Drive ($env:SystemDrive + '\\')
    Criar-Ponto
}";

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
    /// O arquivo do Zênite em execução.
    executavel: PathBuf,
    /// Preenchido depois que o Zênite se atualiza: é o que deve ser reaberto.
    reiniciar: Mutex<Option<PathBuf>>,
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
            executavel: std::env::current_exe().unwrap_or_default(),
            reiniciar: Mutex::default(),
        }
    }

    pub fn versao_nova(&self) -> Result<Option<String>, Erro> {
        proprio::versao_nova(self.shell.as_ref(), proprio::VERSAO)
    }

    pub fn versao_json(&self) -> Result<String, Erro> {
        let nova = self.versao_nova()?;
        Ok(objeto(&[
            ("atual", texto(proprio::VERSAO)),
            ("nova", link(nova.as_deref())),
        ]))
    }

    pub fn reiniciar_em(&self) -> Option<PathBuf> {
        self.reiniciar.lock().ok()?.clone()
    }

    /// Baixa a última release, confere o hash e troca o executável.
    pub fn atualizar_zenite(&self) -> Result<PathBuf, Erro> {
        let _trava = self
            .instalando
            .try_lock()
            .map_err(|_| Erro::InstalacaoEmAndamento)?;
        let tag = self
            .versao_nova()?
            .ok_or_else(|| Erro::Sistema("Você já tem a versão mais recente.".into()))?;
        let resultado = self.substituir(&tag);
        self.fase("", PathBuf::new(), 0);
        let destino = resultado?;
        *self.reiniciar.lock().map_err(trava_quebrada)? = Some(destino.clone());
        Ok(destino)
    }

    fn substituir(&self, tag: &str) -> Result<PathBuf, Erro> {
        let atual = &self.executavel;
        let (exe, sha) = proprio::enderecos(tag);
        // Ao lado do executável: a troca é só renomear, no mesmo disco.
        let novo = atual.with_file_name("zenite-novo.tmp");
        let hash = atual.with_file_name("zenite-novo.sha256.tmp");
        self.baixar_para(&exe, &novo)?;
        self.shell
            .executar(Acao::Baixar, &download::script_baixar(&sha, &hash))?;
        self.fase("Conferindo e trocando o programa", PathBuf::new(), 0);
        let destino = proprio::destino(atual, tag);
        self.shell.executar(
            Acao::Trocar,
            &proprio::script_trocar(&novo, &hash, atual, &destino),
        )?;
        Ok(destino)
    }

    pub fn instalando(&self) -> bool {
        self.instalando.try_lock().is_err()
    }

    pub fn eh_administrador(&self) -> Result<bool, Erro> {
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

    /// Consulta os fabricantes e guarda o resultado para instalar depois.
    pub fn consultar_fabricantes(&self) -> Result<Vec<Verificacao>, Erro> {
        let conhecido = self.computador.lock().map_err(trava_quebrada)?.clone();
        let pc = match conhecido {
            Some(pc) => pc,
            None => hardware::detectar(self.shell.as_ref())?,
        };
        let achados = fabricantes::verificar(self.shell.as_ref(), &pc);
        *self.ofertas.lock().map_err(trava_quebrada)? = achados.clone();
        Ok(achados)
    }

    /// Versões mais novas de vídeo e BIOS informadas pelos fabricantes.
    pub fn fabricantes(&self) -> Result<String, Erro> {
        let achados = self.consultar_fabricantes()?;
        Ok(lista(achados.iter().enumerate().map(|(i, v)| {
            let acao = match v.pacote {
                Some(_) => "instalar",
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
        })))
    }

    /// O que o "Atualizar tudo" faria com o resultado das últimas consultas.
    pub fn plano(&self) -> Result<Plano, Erro> {
        let atualizacoes = self.encontradas.lock().map_err(trava_quebrada)?;
        let ofertas = self.ofertas.lock().map_err(trava_quebrada)?;
        Ok(plano::montar(&atualizacoes, &ofertas))
    }

    pub fn plano_json(&self) -> Result<String, Erro> {
        let p = self.plano()?;
        let etapas = lista(p.etapas.iter().map(|e| {
            let (alvo, ids, id) = match &e.alvo {
                Alvo::Windows(ids) => ("windows", ids.clone(), 0),
                Alvo::Fabricante(i) => ("fabricante", Vec::new(), *i),
            };
            objeto(&[
                ("alvo", texto(alvo)),
                ("ids", lista(ids.iter().map(|i| texto(i)))),
                ("id", id.to_string()),
                ("nome", texto(&e.nome)),
                ("itens", lista(e.itens.iter().map(|i| texto(i)))),
                ("firmware", e.firmware.to_string()),
            ])
        }));
        Ok(objeto(&[
            ("etapas", etapas),
            ("pendentes", lista(p.pendentes.iter().map(|i| texto(i)))),
        ]))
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

    pub fn instalar_do_fabricante(&self, id: &str, confirmacao: &str) -> Result<String, Erro> {
        let id = id.parse().unwrap_or(usize::MAX);
        let (mensagem, reiniciar) = self.instalar_oferta(id, confirmacao)?;
        Ok(objeto(&[
            ("mensagem", texto(mensagem)),
            ("reiniciar", reiniciar.to_string()),
        ]))
    }

    /// Baixa e instala a oferta `id` da última consulta aos fabricantes.
    pub fn instalar_oferta(
        &self,
        id: usize,
        confirmacao: &str,
    ) -> Result<(&'static str, bool), Erro> {
        let _trava = self
            .instalando
            .try_lock()
            .map_err(|_| Erro::InstalacaoEmAndamento)?;
        let oferta = self
            .ofertas
            .lock()
            .map_err(trava_quebrada)?
            .get(id)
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
        resultado
    }

    fn aplicar(&self, pacote: &Pacote, firmware: bool) -> Result<(&'static str, bool), Erro> {
        self.fase("Criando ponto de restauração", PathBuf::new(), 0);
        self.shell
            .executar(Acao::PontoDeRestauracao, SCRIPT_RESTAURACAO)
            .map_err(|e| Erro::PontoDeRestauracao(e.to_string()))?;

        match pacote {
            Pacote::Arquivo { fabricante, url } => {
                let nome = format!("{fabricante:?}-instalador.exe");
                let arquivo = self.baixar(url, &nome)?;
                if firmware {
                    // O download demora: confere de novo antes de gravar.
                    self.exigir_energia()?;
                }
                self.fase("Conferindo a assinatura e instalando", PathBuf::new(), 0);
                let script = download::script_executar(*fabricante, &arquivo);
                // 1 e 3010: instalado, falta reiniciar.
                self.executar_instalador(&script, &["0", "1", "3010"])?;
                Ok((
                    "Instalador concluído. Reinicie o computador para terminar.",
                    true,
                ))
            }
            Pacote::Catalogo { id } => {
                let resposta = self
                    .shell
                    .executar(Acao::CatalogoLink, &download::script_link(id))?;
                let (url, hash) = download::link_do_catalogo(&resposta).ok_or_else(|| {
                    Erro::Sistema("A Microsoft não informou um link válido para o driver.".into())
                })?;
                let arquivo = self.baixar(&url, "driver.cab")?;
                self.fase("Conferindo e instalando o driver", PathBuf::new(), 0);
                let script = download::script_instalar_cab(&arquivo, &hash);
                // 259: o Windows não aplicou porque o driver atual já é o melhor para a peça.
                let codigo = self.executar_instalador(&script, &["0", "3010", "259"])?;
                Ok(match codigo.as_str() {
                    "259" => (
                        "O Windows manteve o driver atual: este pacote não se aplica a esta peça.",
                        false,
                    ),
                    "3010" => (
                        "Driver instalado. Reinicie o computador para terminar.",
                        true,
                    ),
                    _ => ("Driver instalado.", false),
                })
            }
        }
    }

    fn baixar(&self, url: &str, nome: &str) -> Result<PathBuf, Erro> {
        let arquivo = self.pasta.join(nome);
        self.baixar_para(url, &arquivo)?;
        Ok(arquivo)
    }

    fn baixar_para(&self, url: &str, arquivo: &std::path::Path) -> Result<(), Erro> {
        let total = self
            .shell
            .executar(Acao::Tamanho, &download::script_tamanho(url))?
            .trim()
            .parse()
            .unwrap_or(0);
        self.fase("Baixando", arquivo.to_path_buf(), total);
        self.shell
            .executar(Acao::Baixar, &download::script_baixar(url, arquivo))?;
        Ok(())
    }

    fn executar_instalador(&self, script: &str, aceitos: &[&str]) -> Result<String, Erro> {
        let saida = self.shell.executar(Acao::Executar, script)?;
        let codigo = saida.lines().last().unwrap_or_default().trim().to_string();
        if aceitos.contains(&codigo.as_str()) {
            Ok(codigo)
        } else {
            Err(Erro::Sistema(format!(
                "O instalador não concluiu (código {codigo})."
            )))
        }
    }

    /// Consulta o Windows Update e guarda o resultado para instalar depois.
    pub fn buscar_atualizacoes(&self) -> Result<Vec<Atualizacao>, Erro> {
        // Se a busca falhar, a lista anterior não vale mais.
        self.encontradas.lock().map_err(trava_quebrada)?.clear();
        let achadas = atualizacoes::buscar(self.shell.as_ref())?;
        *self.encontradas.lock().map_err(trava_quebrada)? = achadas.clone();
        Ok(achadas)
    }

    pub fn atualizacoes(&self) -> Result<String, Erro> {
        let achadas = self.buscar_atualizacoes()?;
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
        Ok(json)
    }

    pub fn instalar(&self, ids: &[&str], confirmacao: &str) -> Result<String, Erro> {
        let r = self.instalar_ids(ids, confirmacao)?;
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

    /// Instala atualizações do Windows Update achadas na última busca.
    pub fn instalar_ids(&self, ids: &[&str], confirmacao: &str) -> Result<Resultado, Erro> {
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
        atualizacoes::instalar(self.shell.as_ref(), &ids)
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
        (
            "ficha",
            lista(
                pc.ficha
                    .iter()
                    .map(|(r, v)| objeto(&[("rotulo", texto(r)), ("valor", texto(v))])),
            ),
        ),
        ("dispositivos", dispositivos),
    ])
}
