//! Regras do programa: o que mostrar e quando é seguro instalar.

use crate::erro::Erro;
use crate::nucleo::atualizacoes::{self, Atualizacao};
use crate::nucleo::fabricantes;
use crate::nucleo::hardware::{self, Computador};
use crate::sistema::shell::{Acao, Shell};
use crate::web::json::{lista, objeto, texto};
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
}

impl Servico {
    pub fn new(shell: Box<dyn Shell>) -> Self {
        Self {
            shell,
            encontradas: Mutex::default(),
            instalando: Mutex::default(),
            computador: Mutex::default(),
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
        Ok(lista(
            fabricantes::verificar(self.shell.as_ref(), &pc)
                .iter()
                .map(|v| {
                    objeto(&[
                        ("componente", texto(&v.componente)),
                        ("tipo", texto(v.tipo)),
                        ("instalado", texto(&v.instalado)),
                        ("disponivel", texto(&v.disponivel)),
                        ("data", texto(&v.data)),
                        ("situacao", texto(v.situacao.codigo())),
                        ("url", link(v.url.as_deref())),
                        ("explicacao", texto(&v.explicacao)),
                    ])
                }),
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
