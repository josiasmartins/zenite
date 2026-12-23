<img src="src/web/assets/logo.svg" width="96" alt="Logo do Zênite">

# Zênite

Mostra todo o hardware do PC, procura atualizações automaticamente e instala drivers e
firmware pelo Windows Update.

| Peça | Onde o Zênite procura | Instala sozinho? |
|---|---|---|
| Som, câmera, Bluetooth, rede e demais | Windows Update | Sim, após confirmação |
| Placa de vídeo NVIDIA | Windows Update e NVIDIA | Sim: baixa e instala |
| BIOS de placas ASUS | Windows Update e ASUS | Sim: baixa e abre o instalador da ASUS |
| Vídeo Intel e AMD, rede, som, Bluetooth e demais peças | Windows Update e Catálogo do Microsoft Update | Baixa, confere o hash e instala |
| Vídeo AMD e BIOS de outras marcas | Windows Update | Não: mostra o link oficial |

Antes de abrir um arquivo baixado, o Zênite confere se o endereço é do fabricante e se a
assinatura digital é válida e pertence a ele.

## Usar

Baixe o `.exe` na [página de releases](https://github.com/josiasmartins/zenite/releases/latest)
e abra. O executável não é assinado, então o Windows SmartScreen pode avisar antes.

Para compilar a partir do código, abra `Abrir Zenite.cmd` (precisa do Rust).

Para instalar atualizações, execute como administrador.

Fora a NVIDIA e a ASUS, o Zênite procura cada peça no Catálogo do Microsoft Update, pela
identificação dela. O catálogo não tem API documentada e bloqueia por alguns minutos quem
consulta demais; nesse caso a tela avisa quantas peças ficaram sem resposta. A ficha completa
do computador (processador, memória, vídeo, discos e Windows) fica no topo da tela.

O botão **Atualizar tudo** instala, nesta ordem: drivers do Windows Update, drivers dos
fabricantes e, por último, uma etapa de BIOS/firmware com confirmação separada.

Quando sai uma versão nova, o Zênite avisa na tela. Um clique baixa o executável da release,
confere o SHA-256 publicado, troca o arquivo e reabre. Sem a tela:

```powershell
.\zenite.exe --atualizar-zenite
```

Para saber se há versão nova, o Zênite consulta a API do GitHub ao abrir. O hash detecta
download corrompido, mas não substitui uma assinatura digital, que o executável não tem.

O mesmo plano roda sem a tela, em um terminal aberto como administrador:

```powershell
.\zenite.exe --atualizar-tudo
```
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
    servico --> download["Download assinado<br/>nucleo/download.rs"]
    download --> shell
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
  terminal.rs    atualização direta (--atualizar-tudo)
tests/           instalação, servidor, scripts do Windows e interface
```

## Verificar o código

```powershell
$env:CARGO_TARGET_DIR = "$env:LOCALAPPDATA\zenite-build"
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
node --test tests/interface.test.js tests/tela.test.js
```

## Limites

- As consultas à NVIDIA e à ASUS usam serviços dos sites delas, sem documentação oficial.
  Se mudarem, a peça aparece como "Confira no site". O modelo da peça é enviado a elas.
- Só funciona no Windows.
- O Windows cria por padrão no máximo um ponto de restauração a cada 24 horas. Se já
  houver um recente, a instalação segue sem criar outro.
- Se a Proteção do Sistema estiver desligada, o Zênite a liga no disco do Windows antes
  de instalar. Ela passa a usar parte do espaço em disco.
