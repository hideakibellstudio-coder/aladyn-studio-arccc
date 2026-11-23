# ADR-0001 — Adiar a escolha de runtime autoritativo do Engine
## Aladyn Studio / ARCcC v1.3.0

- **Status:** Aceita para M0; decisão final de runtime adiada para M1
- **Data:** 2026-11-02
- **Contexto:** congelamento de evidências M0
- **Responsáveis funcionais:** Engine, Bridge, UI e Desktop Host
- **Evidência:** `M0-RESULTS.md`, `ARCHITECTURE-INVENTORY.md`, `typescript-benchmark.json`, `wasm-benchmark.json`, `pixel-parity-report.json`

---

## 1. Contexto

O workspace mantém três caminhos que precisam ser distinguidos:

1. Engine de fallback em TypeScript (`src/engine`).
2. Engine Rust compilado para WASM (`crates/aladyn-engine` → `src/engine-wasm`).
3. Engine Rust dentro do host Tauri (`src-tauri/src/main.rs`, com `AppState` próprio).

O frontend inicializa WASM em `src/main.tsx`; `EngineBridgeClient` seleciona WASM se a memória foi inicializada, senão TypeScript. O runner `npm run mcp:audit` executa em processo Node novo e seleciona TypeScript fallback. O host Tauri inicializa outra instância de engine; não foi encontrado consumidor frontend para os comandos nativos de stroke/undo/redo.

Assim, não há evidência suficiente de um único caminho desktop nem de uma autoridade única de estado.

## 2. Evidência medida

Mesmo workload: G-Pen spiral, 120 amostras, documento 1024×768, dois aquecimentos e dez execuções medidas, Node v24.16.0, Windows 11.

| Métrica | TS fallback | Rust/WASM |
|---|---:|---:|
| Wall time mediano | 24,4959 ms | 19,3280 ms |
| Wall time p95 | 26,0323 ms | 19,8143 ms |
| Hash | `46cfaa28` | `04875c77` |
| Hash estável em dez execuções | Sim | Sim |
| Judge da Bridge | Passou | Falhou: métricas indefinidas |
| Pixels divergentes entre buffers finais | — | 1.560 / 786.432 (0,198364%) |

Os buffers compartilham 99,801636% dos pixels. O alfa é idêntico em todos os pixels comparados; a divergência está nos canais RGB, com delta máximo 7 e bounding box x=395..642, y=253..485.

O payload de telemetria WASM usa snake_case (`last_stroke_ms`, `avg_ms_per_dab`, `canvas_pixel_hash`, etc.), mas o consumidor TypeScript procura camelCase (`lastStrokeMs`, `avgMsPerDab`, `canvasPixelHash`). O juiz recebe undefined e o relatório de simulação não tem duração/hash/tiles. Os tempos internos brutos do WASM também estão quantizados em 0,05 ms e não são adequados para decisões de microperformance sem revisão da instrumentação.

A menor mediana de wall time do WASM é um sinal promissor para M1, mas não é suficiente para escolher runtime.

## 3. Decisão

**Não selecionar runtime autoritativo nem executar cutover durante M0.**

Manter os caminhos existentes inalterados para preservar a baseline. Qualquer proposta de runtime autoritativo deve ser decidida em M1 com evidência adicional.

A decisão não é “ficar com TypeScript” nem “migrar para WASM”. É **não escolher ainda**.

## 4. Critérios obrigatórios para decidir em M1

1. Corrigir o contrato da telemetria e provar por testes que os campos Rust/Serde chegam como números/valores válidos ao judge público.
2. Investigar a diferença RGB dos buffers e definir se é bug ou arredondamento aceitável; registrar tolerância, racional artístico e limites por capability. A decisão não pode transformar automaticamente 0,2% divergente em “bom o suficiente”.
3. Repetir o conjunto de cenários representativos nos três caminhos: TypeScript, Rust/WASM e Tauri nativo, com mesma semântica de documento, preset, estado, entrada, parâmetros e resolução.
4. Para Tauri, provar que a UI usa o host e a mesma autoridade de documento; compilar não é suficiente.
5. Medir wall time, custo do algoritmo, CPU, alocações, memória, cópias, marshalling, IPC, latency de pointer move/liftoff, cancelamento, undo/redo, composição e IO.
6. Preservar amostras brutas, warmups, distribuição (mediana/p95), ambiente, hashes dos binários, commit e resultados de golden.
7. Comparar também estabilidade de erros, determinismo e comportamento de edição, não apenas velocidade.
8. Atualizar esta ADR com evidências e decisão explícita antes de remover qualquer caminho.

## 5. Consequências

### Positivas

- Evita escolher arquitetura por um único número de benchmark.
- Mantém disponível o comportamento de referência enquanto paridade é investigada.
- Impede que resultados TypeScript sejam publicados como performance Rust/WASM ou Tauri.
- Torna explícito que o host desktop precisa demonstrar integração real.

### Custos

- A coexistência temporária dos runtimes permanece como dívida.
- A equipe precisa manter cenários equivalentes durante a fase de evidência.
- M1 terá trabalho adicional para corrigir telemetria, paridade e instrumentação.

### Proibições até decisão final

- Não apagar o fallback TypeScript.
- Não promover o host Tauri como runtime de desenho ativo sem prova de integração UI→Bridge→host.
- Não usar os 84 gates do runner Node como benchmark WASM.
- Não declarar paridade com base apenas em hash estável dentro de cada runtime.
- Não fazer cutover simultâneo de todos os módulos; a transição deverá ser por fatia vertical.

---

## 6. Revisão

A ADR deverá ser reaberta no fechamento de M1, quando todos os critérios acima tiverem evidência. Até lá, esta decisão permanece ativa.
