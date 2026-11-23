# M2 — Autoridade única do Engine no Tauri
**Data:** 2026-11-02  
**Workspace:** Aladyn Studio — ARCcC v1.3.0  
**Commit observado:** `3cfe1d39f46de33276f5693e95f785d46dc213fc`  
**Disposição:** auditoria arquitetural concluída; gate de integração de estado único bloqueado.

## 1. Objetivo e critério de aprovação

M2 verifica se a UI desktop e o host Tauri operam sobre a mesma instância/documento do Engine, e se o percurso de documento, stroke, cancelamento, Undo/Redo, persistência e leitura de pixels percorre uma autoridade única.

Não basta que os comandos nativos estejam compilados ou registados. A aprovação requer evidência de execução em que ações iniciadas na UI alterem o Engine que o host consulta, e em que ambos observem o mesmo estado e o mesmo hash de pixels. Criar duas engines e sincronizar parcialmente os seus resultados não satisfaz o critério.

## 2. Resultado executivo

**ARC-12 continua Não Conforme (NC).** O código contém duas instâncias distintas e dois caminhos de estado:

1. **WebView/UI:** `studioBridgeInstance` cria um `EngineBridgeClient(1024, 768, false, false)`. O cliente escolhe Rust/WASM quando `getWasmMemory()` está disponível e usa a fachada TypeScript como fallback. Canvas, comandos de edição, criação/abertura de documentos e exportação operam por esse objeto local.
2. **Host Tauri:** `AppState` mantém outro `AladynPaintingEngineFacade` dentro de `Mutex`, inicializado por `AladynPaintingEngineFacade::new(1024, 768, true, true)`. Essa instância começa com documento aberto e arte inicial, ao contrário da UI.

Os comandos Tauri de stroke, Undo e Redo existem e estão registados, mas não são invocados pelo código da UI. O adaptador `TauriDesktopBridge` não tem consumidor em `src/ui`. Portanto, o desenho visível no percurso atual não é prova de mutação da instância alojada em `AppState`.

**Não foi introduzida uma ligação parcial.** O caminho atual da UI é síncrono; o adaptador Tauri usa `invoke` assíncrono. A UI também mantém o ciclo completo de documento e os pixels no cliente local. Ligar só os comandos de stroke criaria uma terceira combinação de ownership, não uma autoridade única.

## 3. Mapa de autoridade observado

| Operação | Caminho efetivo da UI | Estado consultado/mutado |
|---|---|---|
| Pointer down/move/up | `CanvasViewport` → `EngineBridgeClient` | Instância WASM local ou fallback TS |
| Cancelar stroke | `CanvasViewport` / atalhos → `bridge.cancelActiveStroke()` | Instância local |
| Undo/Redo | TopBar e Floating Toolbar → `bridge.undo()/redo()` | Instância local |
| Novo documento | Dialog → `bridge.createDocument()` | Instância local |
| Abrir .lumen | `FileReader` → `bridge.importLumenJson()` | Instância local |
| Abrir imagem raster | `FileReader` + canvas 2D → `bridge.importRasterImageRgba()` | Instância local |
| Exportar .lumen | `bridge.exportLumenJson()` → Blob/download do browser | Instância local |
| Exportar .png | `bridge.renderExportBuffer()` → Blob/download do browser | Instância local |
| Comandos nativos de stroke | Tauri `native_begin/continue/end_stroke` | Instância em `AppState`, sem consumidor UI |
| Undo/Redo nativos | Tauri `native_undo/redo` | Instância em `AppState`, sem consumidor UI |
| Gravação nativa de bytes | Adaptador declara `saveArtworkNative` → `save_artwork_file` | Bytes fornecidos pelo chamador; não serializa o Engine |
| Estatísticas nativas | Adaptador declara `getNativeEngineStats` | Instância em `AppState`; adaptador sem consumidor UI |

A camada Rust interna já possui métodos de documento e exportação — por exemplo, `create_document`, `import_lumen_package`, `export_lumen_package` e `render_export_buffer`. Isso não os torna acessíveis à UI: não há comandos Tauri equivalentes expostos em `main.rs` para criar/abrir/fechar/importar/exportar o documento ou obter o buffer de pixels compostos.

A gravação/leitura genérica `save_artwork_file(path, data)` / `read_artwork_file(path)` apenas recebe/devolve bytes. Não representa uma API nativa de serialização do documento e não prova que os bytes vieram do Engine de `AppState`.

## 4. Incompatibilidade de contratos

`EngineBridgeClient` fornece mutações síncronas (`pointerDown`, `pointerMove`, `pointerUp`, `createDocument`, `importLumenJson`, `exportLumenJson`). Já o adaptador Tauri invoca o host através de métodos `async` e `await tauri.core.invoke(...)`.

Uma autoridade nativa única exige redesenhar o contrato público da Bridge para suportar comandos assíncronos, ordenação de eventos de alta frequência, confirmação/erro, snapshots, ciclo de documento, Undo/Redo, cancelamento e transporte de regiões de pixels/dano. Também precisa de uma política explícita para backpressure e para evitar que o viewport renderize um estado antigo enquanto o comando seguinte já alterou o Engine.

Não é correto manter o cliente WASM a gerir documento/camadas enquanto se redireciona apenas o stroke para Rust. Essa composição pode fazer o utilizador ver pixels num estado e o host consultar outro.

## 5. Execução desktop e gates

### Build de produção

`npm run desktop:build` terminou com **exit code 0**. O Vite concluiu o bundle em 8,67 s, com 1.720 módulos transformados. O build Tauri compilou `aladyn-studio-desktop v2.2.0` e `aladyn-engine v1.3.0` em `release`, produziu o executável e concluiu os dois empacotadores Windows:

| Artefacto | Tamanho |
|---|---:|
| `aladyn-studio-desktop.exe` | 67,54 MiB |
| MSI `Aladyn Studio_2.2.0_x64_en-US.msi` | 58,84 MiB |
| NSIS `Aladyn Studio_2.2.0_x64-setup.exe` | 57,90 MiB |

O bundle JS permaneceu em 646,37 kB e o alerta de chunk acima de 500 kB continua presente. Não foi feita otimização especulativa.

### Smoke de inicialização

O executável foi iniciado diretamente no desktop registado. O processo foi observado como responsivo; o log registou `AppState ready`, a criação/mostra da janela `main`, `RunEvent::Ready` e dimensões da janela de 1440×900. O log termina com `CloseRequested`, `Destroyed` e `ExitRequested`, sem registo de panic. O encerramento é registado como evento normal; a causa externa que originou o pedido de fecho não foi determinada.

Foi tentada a ativação de uma porta WebView2 de debugging através de argumentos adicionais, mas não surgiu listener na porta 9222. Assim, não foi possível consultar o runtime JavaScript interno nem capturar um traço de IPC/estado do WebView nesta sessão.

### Matriz de gates M2

| Gate | Resultado | Evidência / limite |
|---|---|---|
| Auditoria estática reproduzível | **PASS — 14/14** | Script identifica instâncias, chamadas UI, comandos Tauri, assinaturas e ausência de API nativa de documento/pixels |
| Build Vite dentro de Tauri | **PASS** | Bundle de produção concluído |
| Compilação Tauri release | **PASS** | Executável desktop gerado |
| Empacotamento Windows | **PASS** | MSI e NSIS gerados |
| Arranque do host/janela | **PASS — smoke limitado** | Processo responsivo; `Ready`, janela `main` e log de encerramento normal |
| Pointer UI → AppState | **NC / não demonstrado** | UI não invoca comandos nativos de stroke |
| Cancelar/Undo/Redo no mesmo estado | **NC / não demonstrado** | Não existe percurso UI para esses comandos Tauri |
| Criar/abrir/fechar documento via host | **NC / API ausente** | Comandos não expostos por `main.rs` |
| Guardar/reabrir documento pela mesma instância | **NC / não demonstrado** | O fluxo UI serializa/importa no cliente local e usa download do browser |
| Hash de pixels UI = host | **Não executado** | Sem transporte de pixels/consulta ao buffer do AppState |
| Benchmark desktop equivalente | **Não executado** | Não há caminho desktop funcional de referência com estado único |

O smoke de arranque valida o host Tauri e a criação da janela, não valida que o conteúdo React tenha concluído o desenho nem que os comandos IPC alterem a mesma instância que a UI apresenta.

## 6. Decisão arquitetural que fica aberta

M2 não escolhe WASM nem Engine nativo. Identifica duas arquiteturas possíveis para a próxima prova, ambas com uma única autoridade de estado:

### Opção A — Engine no WebView (WASM) como autoridade

- A instância WASM do `EngineBridgeClient` permanece dona do documento, histórico, camadas e pixels.
- Tauri fica responsável por capacidades de plataforma: janela, sistema de ficheiros, diálogo, descoberta/captura real de tablet e serviços do sistema.
- Remover ou reduzir a instância Engine de `AppState`; estatísticas e operações nativas devem consultar apenas serviços que tenham ownership explícito, sem afirmar que são o Engine.
- Vantagem a medir: preserva as APIs síncronas e o caminho de dados já usados pela UI.
- Custo/risco a medir: memória/limites WASM, acesso à GPU, cópias para exportação e acesso a recursos nativos.

### Opção B — Engine Rust no host Tauri como autoridade

- `AppState` torna-se o único owner do documento/histórico/pixels.
- A Bridge passa a cliente IPC assíncrono e com contrato versionado: comandos ordenados, confirmação/erro, snapshots, estado de Undo/Redo, cancelamento, lifecycle de documento, import/export e leitura de regiões sujas/pixels.
- A UI não instancia um segundo `WasmAladynEngineFacade` nem um fallback TS para o mesmo documento.
- A amostragem de strokes precisa de protocolo de batching/backpressure e medição real do custo de serialização/cópia/IPC, sem descartar amostras de caneta.
- Vantagem a medir: ownership nativo explícito e acesso direto a APIs de plataforma.
- Custo/risco a medir: latência IPC, transporte de pixels, sincronização React/viewport, gestão de ciclo de vida e robustez em falha do host.

### Próximo gate recomendado

Executar um spike comparável para A e B antes de um ADR/cutover. O contrato mínimo de prova deve incluir: criar documento vazio; um workload determinístico de stroke; cancelamento; Undo e Redo; serializar; fechar; reabrir; comparar RGBA/hash no ponto de origem e no ponto de leitura. Medir cold start, wall time total, stroke interno, composição, bytes alocados, cópias/IPC e latência p50/p95, mantendo workload e protocolo constantes.

Critério arquitetural obrigatório: apenas um owner mutável do documento. Qualquer cache/espelho do outro lado deve ser derivado, identificável por versão/revisão e não aceitar mutações concorrentes.

## 7. Integridade e preservação do workspace

- O snapshot pré-alteração contém cópias dos 11 ficheiros-alvo, o diff Git dos mesmos, o status inicial e os SHA-256 prévios.
- A verificação posterior comparou cada cópia com o ficheiro vivo: **11/11 hashes iguais; zero ficheiros-fonte-alvo alterados por M2**. O resultado está em M2-POSTCHANGE-SOURCE-CHECKS.csv.
- M0 continua com 37/37 artefactos válidos; o manifesto M0 continua com SHA-256 B6458AAF7F9ABB57AECDA516FD205FA90B3D572981A8211DC7AA33642941031A.
- O manifesto final M1 permanece com SHA-256 47F1C23F14651E0FF897E2B6A77BAE360607900C72BFA93F41831004997889B0.
- O HEAD continuou em 3cfe1d39f46de33276f5693e95f785d46dc213fc durante o M2.
- Não houve staging, commit, reset ou push. As alterações/deleções preexistentes no repositório pai foram preservadas.

M2 adiciona somente evidências e documentação: auditoria reproduzível, resultados, metadados do build desktop, logs, cópias prévias e atualização da matriz. M2-FINAL-CHECKSUMS.csv fecha a integridade dos artefactos do pacote; o próprio manifesto é excluído do seu conteúdo para evitar autorreferência.

## 8. Limites e disposição final

M2 encerra a investigação de autoridade com uma conclusão negativa bem delimitada: o desktop compila e inicia, mas a UI e o host não partilham hoje uma instância/documento. A evidência não autoriza escolher WASM nem Rust como runtime definitivo; autoriza apenas abrir um spike de arquitetura com critérios equivalentes para as duas opções.

Não declarar ARC-12 conforme, não declarar a fatia vertical concluída e não usar os resultados de M1 (paridade WASM/TS num workload Node) como substituto de paridade WebView/Tauri. A próxima aprovação exige um único owner mutável e uma prova E2E de documento, stroke, cancelamento, Undo/Redo, persistência e hash idêntico.
