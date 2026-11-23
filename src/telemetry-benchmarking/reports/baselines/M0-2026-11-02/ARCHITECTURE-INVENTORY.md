# Inventário de Arquitetura — Aladyn Studio
## Snapshot M0 / ARCcC v1.3.0 — 2026-11-02

Este inventário descreve a arquitetura **observada no workspace**, e não uma árvore-alvo. Responsabilidades descritas em comentários/README foram confrontadas com imports, inicialização e testes sempre que possível.

---

## 1. Topologia física observada

| Fronteira / runtime | Local atual | Evidência de entrada | Observação |
|---|---|---|---|
| UI React | `src/ui/` | `src/App.tsx` → `src/ui/index.ts` | Views, viewport, painéis, dialogs, estado visual. |
| Engine de fallback TypeScript | `src/engine/` | `src/engine/index.ts`, `src/engine/boundary/index.ts` | Implementação de engine disponível quando WASM não está inicializado. |
| Engine Rust / crate | `crates/aladyn-engine/` | `src/lib.rs`, `src/boundary/mod.rs` | Crate `cdylib` + `rlib`; dependência do host Tauri e compilação WASM. |
| Artefato WASM gerado | `src/engine-wasm/` | import em `src/main.tsx` | JS/d.ts/WASM gerados; artefato binário observado com 555.285 bytes. |
| Bridge funcional | `src/bridge/` | `src/bridge/index.ts`, `core/bindings/index.ts` | Contratos TypeScript, cliente de engine e bindings WASM/fallback. |
| Adaptador desktop Tauri | `src/bridge/tauri/` | `TauriDesktopBridge` | Adaptador definido, mas não foi encontrado consumidor do frontend nos comandos nativos de desenho. |
| Host desktop | `src-tauri/` | `src-tauri/src/main.rs` | Inicializa seu próprio `AppState` com `AladynPaintingEngineFacade`; registra comandos IPC. |
| Pilar 4 | `src/mcp-practical-vision/` | `index.ts`, `runner.ts` | Catálogo/fluxos estáticos de simulação; execução CLI por `npm run mcp:audit`. |
| Pilar 5 | `src/telemetry-benchmarking/` | `index.ts`, `baselines/` | Juiz de métricas e arquivos de orçamento; M0 adiciona relatórios experimentais em `reports/baselines/`. |

Na raiz do workspace também existem `App.tsx`/bootstrap, Vite, package manifests, `crates/` e `src-tauri/`. Portanto, a topologia real não é literalmente os cinco diretórios soberanos diretamente na raiz descritos no desenho de referência. A arquitetura precisa justificar a disposição por runtime e a relação entre crate Rust, WebAssembly e host Tauri.

---

## 2. Caminhos de execução observados

### 2.1 Browser / Vite

```text
src/main.tsx
  ├─ initWasm() de src/engine-wasm/aladyn_engine.js
  └─ React createRoot(App)
       └─ src/ui
            └─ src/ui/infrastructure/bridge-client
                 └─ src/bridge
                      └─ EngineBridgeClient
                           ├─ WasmAladynEngineFacade, se WASM já inicializado
                           └─ AladynPaintingEngineFacade TypeScript, caso contrário
```

`EngineBridgeClient` contém a decisão condicional de runtime em `src/bridge/core/bindings/index.ts:186–215`. O carregamento de WASM está em `src/main.tsx`.

### 2.2 Runner headless atual

```text
npm run mcp:audit
  └─ tsx src/mcp-practical-vision/runner.ts
       └─ new EngineBridgeClient(...)
            └─ EngineBridgeClient seleciona TypeScript fallback
                 └─ mcpExecutePracticalFlow(...)
                      └─ TelemetryBenchmarkJudge
```

Em processo Node novo, sem `initSync` ou `initWasm`, a sonda retornou `isWasmAccelerated=false`. Portanto, os 84 gates do runner original medem o fallback TypeScript, não o Rust/WASM.

### 2.3 Rust/WASM medido em M0

```text
Node benchmark
  ├─ initSync({ module: wasmBytes })
  ├─ EngineBridgeClient (isWasmAccelerated=true)
  ├─ mcpExecutePracticalFlow(...)
  └─ leitura bruta get_telemetry_snapshot_json()
       └─ snake_case do Serde Rust
```

A medição foi feita pela fachada WASM no runtime Node. Não é medição de WebView/WebGL, IPC, nem host Tauri.

### 2.4 Host Tauri atual

```text
src-tauri/src/main.rs
  ├─ AppState { Mutex<AladynPaintingEngineFacade> }
  ├─ AladynPaintingEngineFacade::new(...)
  └─ invoke_handler
       ├─ native_begin_stroke
       ├─ native_continue_stroke
       ├─ native_end_stroke
       ├─ native_undo / native_redo
       ├─ save_artwork_file / read_artwork_file
       └─ query_tablets / get_native_engine_stats
```

O host cria sua própria instância e registra comandos Tauri. A busca de referências do frontend não encontrou consumidores para os comandos nativos de stroke/undo/redo. O adaptador `src/bridge/tauri/index.ts` define chamadas para query de tablets, stats e save, mas não foi encontrado consumidor desta classe no restante da UI.

**Conclusão:** compilação Tauri é comprovada; caminho de pintura pela instância nativa compartilhada com a UI não é.

---

## 3. Donos de estado e fronteiras

| Estado / capacidade | Proprietário observado | Consumidor | Risco / questão em aberto |
|---|---|---|---|
| Documento, layers, brush, history no caminho Web | Instância interna do `EngineBridgeClient` | UI por snapshot/bridge | Seleção WASM ou TypeScript muda conforme inicialização. |
| Estado interno WASM | `WasmAladynEngineFacade` | Bridge | Snapshot bruto JSON usa snake_case e quebra o contrato camelCase. |
| Estado interno TypeScript | `AladynPaintingEngineFacade` / `EngineDocumentContext` | Bridge | Implementação paralela precisa paridade funcional e golden. |
| Estado desktop nativo | `AppState.engine` em Tauri | Comandos IPC nativos | Não provado que seja a instância usada na pintura da UI. |
| Estado visual / view model | UI React e `useStudioBridge` | Widgets e canvas | Deve permanecer view model, sem fonte de verdade independente para documento. |
| Telemetria | Engine → JSON/snapshot → Bridge → P5 | MCP/judge/inspector | Mapeamento de nome incompatível; juiz não vê métricas WASM. |

---

## 4. Dependências relevantes observadas

### Violações ou pontos de acoplamento

1. `src/ui/core/canvas-viewport/webgl-viewport-renderer.ts` importa `Point2D` e `Rect` diretamente de `src/engine`.
2. `src/bridge/index.ts` reexporta classes concretas do engine, como `BrushEngine`, `SparseTileGrid`, `ColorEngine` e outras.
3. `src/bridge/boundary/contracts/index.ts` importa definições do engine; o contrato compartilhado não está independente da implementação.
4. `src/ui/infrastructure/bridge-client/index.ts` importa não só Bridge, mas também MCP Practical Vision e Telemetry Benchmarking.
5. O catálogo `ARCCC_MODULE_CATALOG` fica em `src/bridge/core/bindings/index.ts`; o Pilar 4 não descobre dinamicamente manifestos.
6. `src/mcp-practical-vision/index.ts` conhece os comandos concretos do domínio e também o juiz P5.

Isso não significa que todas as dependências entre pilares devam ser mecanicamente zeradas. Exige-se contrato público pequeno, direção de dependência deliberada e ausência de acesso a implementação privada.

---

## 5. Hotspots e decomposição

| Arquivo | Linhas observadas | Responsabilidade que parece acumular |
|---|---:|---|
| `src/engine/boundary/index.ts` | 1.471 | Lifecycle de documento, stroke, flood fill, composição, histórico, IO e fachada. |
| `src/engine/core/layer/index.ts` | 1.390 | Árvore de layers, grupo, blend, scratch, composição e merge. |
| `src/bridge/core/bindings/index.ts` | 1.330 | EngineBridgeClient, adaptação runtime, snapshot, operações, catálogo. |
| `src/mcp-practical-vision/index.ts` | 1.111 | Nove jornadas/casos de simulação e seus gates específicos. |
| `src/ui/core/dialogs/brush-studio-dialog.tsx` | 1.448 | Interface e estado complexo do Brush Studio. |
| `src/ui/core/top-bar/index.tsx` | 1.045 | Menu/ações superiores e integração de UI. |
| `src/engine/engine-arccc.test.ts` | 1.919 | Muitos cenários de engine agrupados num único arquivo de teste. |

A extração deve ser por responsabilidade e contrato real, com paridade/golden. Contagem de linhas é sinal para investigação, não algoritmo automático de decomposição.

---

## 6. Artefatos governança existentes e ausentes

| Artefato | Estado em M0 | Nota |
|---|---|---|
| ARCcC v1.3.0 local | Existe | Documento normativo está dentro de `public/assets/aistudio/`. |
| Manifestos dos cinco pilares | Existem | O schema de simulação diverge da seção 17.2.2. |
| README de cada pilar | Parcial | README raiz ainda é template genérico do AI Studio. |
| Performance budgets | Existem | Não equivalem a amostras reproduzíveis com proveniência. |
| Memory budget | Existe | Exportado pelo juiz, mas não aplicado ao gate atual. |
| Golden buffers TS/WASM | Criados em M0 | Um workload; comparação exata diverge em 1.560 pixels. |
| Relatórios M0 | Criados em M0 | Manuais, não persistência automática do runner. |
| Inventário Keep/Move/Rewrite/Extract/Delete/Defer | Ausente antes de M0 | Registro inicial aparece no debt register separado. |
| ADRs | Ausentes antes de M0 | ADR-0001 documenta somente o não-cutover e o método de decisão. |
| CI ARCcC | Não encontrado | Gates ainda executados manualmente. |
| MCP server real | Não comprovado | Runner TS local não é prova de servidor MCP/transporte. |

---

## 7. Consequências para M1

M1 não deve começar movendo pastas nem selecionando Rust por preferência. Deve:

1. corrigir o contrato da telemetria em uma branch/patch isolado, com teste de contrato snake_case → schema público;
2. reproduzir os golden e localizar a origem dos deltas RGB;
3. medir TypeScript, WASM e Tauri com mesma semântica de documento e operação;
4. provar a integração UI → Bridge → runtime desktop, se Tauri continuar candidato;
5. produzir ADR atualizado com custo total: tempo, memória, cópias, conversões, estabilidade, integração e manutenção;
6. só então decidir runtime/owner e construir a fatia de cutover.

A topologia real, o inventário de estado e os riscos em M0 devem permanecer como referência até que M1 apresente evidência substituta.
