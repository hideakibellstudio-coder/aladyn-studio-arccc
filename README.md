# Aladyn Studio — ARCcC Digital Painting Engine

O Aladyn Studio é um aplicativo desktop Windows construído com **Tauri v2, Rust e React**. O único runtime de produto é o aplicativo nativo Tauri.

## Arquitetura de execução

React UI (WebView2)
  -> NativeStudioBridgeAdapter
  -> NativeEngineSessionClient
  -> Tauri IPC protocol v2 (FIFO, revisions, ACK/resync)
  -> NativeEngineSession (Tauri host)
  -> crates/aladyn-engine (Rust — autoridade do documento)

- Rust é o único owner do documento, pixels, camadas, seleção e histórico.
- A UI recebe uma bridge já instalada. O bootstrap não importa React antes de validar a sessão nativa.
- O protocolo nativo versionado serializa mutações, mantém cache RGBA8 derivado e exige ressincronização quando a resposta IPC é incerta.
- Amostras coalescidas de caneta são preservadas e enviadas em batches limitados pelo protocolo.
- Se o host Tauri ou o bootstrap nativo falhar, o aplicativo mostra erro recuperável. Não existe fallback automático para navegador, WASM ou motor TypeScript.

O Vite continua no projeto somente como servidor local de desenvolvimento e empacotamento dos assets React dentro do Tauri. Não é um segundo modo de produto.

## Executar no Windows

Pré-requisitos: Node.js, Rust/Cargo, ferramentas de build C++ do Visual Studio e WebView2 Runtime.

Na raiz do projeto, execute INICIAR.bat. O launcher oferece apenas operações Tauri:

- Executar desktop: npm run desktop:dev
- Compilar desktop: npm run desktop:build

Também é possível usar:

    npm install
    npm start
    npm run desktop:build

npm start inicia Tauri. O script npm run dev é chamado pelo beforeDevCommand do Tauri e não deve ser usado como produto de navegador.

O executável de produção é gerado em:
src-tauri/target/release/aladyn-studio-desktop.exe

## Validação

    npm test
    npm run lint
    cargo test --manifest-path crates/aladyn-engine/Cargo.toml
    cargo test --manifest-path src-tauri/Cargo.toml
    npm run build

A suíte ainda contém testes de paridade históricos do facade TypeScript/WASM e o executor MCP TypeScript usado como referência. Eles não são caminhos de execução do aplicativo desktop. O runner MCP de CLI foi desativado e o Developer Inspector agora informa a ausência do harness nativo em vez de executar simulações TypeScript. As jornadas MCP só devem ser reativadas depois que um harness Rust/Tauri real exercitar a sessão por IPC.

## Estado de homologação que exige atenção

A bridge nativa e o bootstrap Tauri são o caminho ativo da UI. A validação de build e testes locais não substitui um smoke test de ponta a ponta em WebView2 nem a verificação de hardware real.

Em particular, o inventário de tablets em src-tauri/src/tablet_win32.rs ainda não comprova captura física de WM_POINTER; dispositivos/níveis anunciados por fixtures ou dados estáticos não devem ser tratados como evidência de pressão, tilt ou continuidade reais.

O código TypeScript/WASM antigo permanece temporariamente como referência dos testes de paridade. Ele não é carregado pelo grafo de produção do Tauri e só deve ser removido depois que a cobertura comportamental relevante estiver reproduzida contra Rust e IPC nativo.
