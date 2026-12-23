@echo off
rem Compila (na primeira vez) e abre o Zenite. Para instalar atualizacoes,
rem clique com o botao direito e escolha "Executar como administrador".
rem A pasta de compilacao curta evita o limite de 260 caracteres do Windows.
set "CARGO_TARGET_DIR=%LOCALAPPDATA%\zenite-build"
cargo run --release --manifest-path "%~dp0Cargo.toml" -- %*
if errorlevel 1 pause
