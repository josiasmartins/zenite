<img src="src/web/assets/logo.svg" width="96" alt="Logo do Zênite">

# Zênite

Mostra todo o hardware do PC, procura atualizações automaticamente e instala drivers e
firmware pelo Windows Update.

| Peça | Onde o Zênite procura | Instala sozinho? |
|---|---|---|
| Som, câmera, Bluetooth, rede e demais | Windows Update | Sim, após confirmação |
| Placa de vídeo NVIDIA | Windows Update e NVIDIA | Só o que vem do Windows Update |
| BIOS de placas ASUS | Windows Update e ASUS | Só o que vem do Windows Update |
| Vídeo AMD/Intel e BIOS de outras marcas | Windows Update | Mostra o link oficial |

## Usar

Baixe o `.exe` na [página de releases](https://github.com/josiasmartins/zenite/releases/latest)
e abra. O executável não é assinado, então o Windows SmartScreen pode avisar antes.

Para compilar a partir do código, abra `Abrir Zenite.cmd` (precisa do Rust).

Para instalar atualizações, execute como administrador.
A opção `--demo` usa um computador fictício e não altera nada.

Para publicar uma nova versão, atualize `version` no `Cargo.toml` e envie uma tag `vX.Y.Z`.
O GitHub Actions roda os testes, compila e cria a release.

## Arquitetura

```mermaid
flowchart TD
    usuario(["Usuário"]) --> tela["Interface<br/>web/assets"]
    tela -- "HTTP em 127.0.0.1 + token" --> servidor["Servidor local<br/>web/servidor.rs"]
    servidor --> servico["Regras e segurança<br/>nucleo/servico.rs"]
    servico --> hardware["Inventário de hardware<br/>nucleo/hardware.rs"]
    servico --> atualizacoes["Busca e instalação<br/>nucleo/atualizacoes.rs"]
    servico --> fabricantes["Vídeo e BIOS<br/>nucleo/fabricantes.rs"]
    fabricantes --> shell
    hardware --> shell{{"Trait Shell<br/>sistema/shell.rs"}}
    atualizacoes --> shell
    servico -- "admin, energia, restauração" --> shell
    shell -- "uso normal" --> ps["PowerShell"]
    shell -- "--demo" --> demo["Computador fictício<br/>sistema/demo.rs"]
    ps --> wmi[("WMI")]
    ps --> wu[("Windows Update")]
    ps --> marcas[("NVIDIA e ASUS")]
```

### Antes de instalar

```mermaid
flowchart TD
    a["Atualizações escolhidas"] --> b{"Confirmação correta<br/>e administrador?"}
    b -- não --> x["Nada é instalado"]
    b -- sim --> c{"Se for firmware:<br/>carregador conectado?"}
    c -- não --> x
    c -- sim --> d{"Ponto de restauração criado?"}
    d -- não --> x
    d -- sim --> e{"Se for firmware:<br/>carregador ainda conectado?"}
    e -- não --> x
    e -- sim --> f["Baixar e instalar"]
```

## Estrutura

```
src/
  main.rs        início do programa
  erro.rs        erros com mensagens para o usuário
  nucleo/        regras: hardware, atualizações e instalação segura
  sistema/       PowerShell e modo demonstração
  web/           servidor local, JSON e assets/ (interface e logo)
tests/           instalação, servidor, scripts do Windows e interface
```

## Verificar o código

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\zenite-build"
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
node --test tests/interface.test.js
```

## Limites

- As consultas à NVIDIA e à ASUS usam serviços dos sites delas, sem documentação oficial.
  Se mudarem, a peça aparece como "Confira no site". O modelo da peça é enviado a elas.
- Só funciona no Windows.
- O Windows cria por padrão no máximo um ponto de restauração a cada 24 horas. Se já
  houver um recente, a instalação segue sem criar outro.
