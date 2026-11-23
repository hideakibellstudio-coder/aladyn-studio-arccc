# Aladyn Studio — Guia de Build Desktop Nativo

## Plataforma oficial

O único runtime de produto é Tauri v2 no Windows.

A interface é React executada dentro de WebView2. Vite serve os assets localmente durante o desenvolvimento e gera os assets de produção consumidos pelo Tauri; não há modo de produto independente no navegador.

A autoridade do documento está no host Rust:

- Engine: crates/aladyn-engine
- Owner de sessão: src-tauri/src/native_session.rs
- Host Tauri: src-tauri/src/main.rs
- Cliente protocol v2: src/bridge/native-session-client.ts
- Adapter entregue à UI: src/bridge/native-studio-bridge-adapter.ts

O bootstrap exige sessão nativa válida, frame RGBA8 completo e versões de protocolo/contrato compatíveis antes de importar a aplicação React. A falha encerra a inicialização com mensagem recuperável; não muda para navegador, WASM ou engine TypeScript.

## Requisitos no Windows

- Node.js
- Rust toolchain (rustup, cargo)
- Visual Studio C++ Build Tools
- WebView2 Runtime

O launcher INICIAR.bat valida Node e Cargo e oferece apenas:

1. Executar o desktop em desenvolvimento com Tauri.
2. Compilar o executável de produção com Tauri.

Não existe fallback web quando Cargo está ausente.

## Comandos

    npm install
    npm start
    npm run desktop:dev
    npm run desktop:build

npm start é um alias para tauri dev. O comando interno npm run dev inicia Vite em loopback e é utilizado pelo beforeDevCommand de Tauri.

Build de produção:

    npm run desktop:build

Saída esperada:
src-tauri/target/release/aladyn-studio-desktop.exe

## Testes

    npm test
    npm run lint
    cargo test --manifest-path crates/aladyn-engine/Cargo.toml
    cargo test --manifest-path src-tauri/Cargo.toml
    npm run build

A suíte atual ainda inclui testes históricos de paridade TypeScript/WASM e o executor MCP TypeScript usado como referência. Eles não representam um runtime alternativo do produto. O runner MCP de CLI foi desativado e o Developer Inspector não executa mais essas simulações. As jornadas MCP exigem um harness que exercite Rust/Tauri real.

## Limites de validação de hardware

O código de enumeração em src-tauri/src/tablet_win32.rs ainda contém dados estáticos e não comprova por si só captura física WM_POINTER. A aceitação de pressão, tilt, sequência de amostras e latência exige teste em mesa digitalizadora real; não inferir 8192 níveis reais a partir de metadados ou fixtures.

## Princípio de migração

Não remover o código de paridade TypeScript/WASM só por não fazer parte do bundle desktop. Primeiro, reproduzir seus invariantes contra o owner Rust e IPC nativo, demonstrar equivalência relevante e depois aposentar as implementações de referência em uma mudança isolada e verificável.
