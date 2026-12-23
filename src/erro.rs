use std::fmt;

/// Tudo o que pode dar errado. As mensagens são mostradas ao usuário.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Erro {
    /// Falha ao conversar com o Windows.
    Sistema(String),
    PontoDeRestauracao(String),
    Confirmacao(&'static str),
    NadaSelecionado,
    AtualizacaoDesconhecida,
    IdInvalido(String),
    InstalacaoEmAndamento,
    SemAdministrador,
    SemEnergia,
}

impl fmt::Display for Erro {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sistema(detalhe) => f.write_str(detalhe),
            Self::PontoDeRestauracao(detalhe) => {
                write!(f, "Sem ponto de restauração, nada foi instalado. {detalhe}")
            }
            Self::Confirmacao(palavra) => write!(f, "Digite {palavra} para confirmar."),
            Self::NadaSelecionado => f.write_str("Nenhuma atualização selecionada."),
            Self::AtualizacaoDesconhecida => {
                f.write_str("Atualização desconhecida. Verifique novamente.")
            }
            Self::IdInvalido(id) => write!(f, "ID inesperado: {id}"),
            Self::InstalacaoEmAndamento => f.write_str("Já existe uma instalação em andamento."),
            Self::SemAdministrador => {
                f.write_str("Feche o Zênite e abra como administrador para instalar.")
            }
            Self::SemEnergia => f.write_str("Conecte o carregador antes de atualizar o firmware."),
        }
    }
}

impl std::error::Error for Erro {}
