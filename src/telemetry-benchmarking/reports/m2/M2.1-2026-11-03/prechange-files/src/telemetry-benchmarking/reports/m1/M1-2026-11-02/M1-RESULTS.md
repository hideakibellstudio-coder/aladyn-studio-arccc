# M1 — Resultados de correção orientada por evidências

**Data:** 2026-11-02  
**M0 de referência:** `src/telemetry-benchmarking/reports/baselines/M0-2026-11-02/`  
**HEAD preservado:** `3cfe1d39f46de33276f5693e95f785d46dc213fc`  
**Escopo:** contrato/medição de telemetria, paridade de pressão e pixel parity TS ↔ Rust/WASM.

## 1. Decisão e limites

M1 corrige duas causas demonstradas por testes: a fronteira de telemetria Rust/WASM ↔ Bridge e a quantização de pressão na LUT Bézier TypeScript. A paridade RGBA do workload determinístico do M0 foi recuperada byte a byte.

**M1 não escolhe o runtime autoritativo.** Os dados medidos ainda não cobrem o mesmo caminho Tauri/UI/WebView, IPC, GPU, cold start ou tablet físico. A decisão de ownership/cutover continua adiada até haver comparação vertical equivalente e prova de uma única autoridade de estado.

M0 permaneceu intacto. A verificação posterior encontrou 37/37 hashes de artefatos M0 iguais ao inventário congelado. O SHA-256 de `evidence-artifact-hashes.csv` permanece `B6458AAF7F9ABB57AECDA516FD205FA90B3D572981A8211DC7AA33642941031A`.

## 2. Causa raiz da divergência de pixels

A comparação do preset G-Pen demonstrou uma diferença na semântica de pressão:

- O preset TypeScript criava uma curva Bézier linear habilitada, com pontos de controle `(0.33, 0.33)` e `(0.66, 0.66)`, em uma LUT de 256 entradas.
- O preset Rust não tinha uma curva equivalente e usava a pressão recebida diretamente.
- A implementação TypeScript consultava apenas o índice inferior da LUT (`floor`), quantizando o valor em passos de `1/255`.

No valor de pressão `0.72`, o caminho TypeScript antigo retornava aproximadamente `0.7176473141`, enquanto Rust usava `0.72`. Em 65.537 amostras uniformes de pressão, a consulta antiga apresentou erro máximo de identidade de aproximadamente `0.00392151`.

A primeira contraprova foi substituir temporariamente o floor por interpolação linear entre as duas entradas da LUT. Isso alinhou o dab isolado, igualou os dabs dos cenários de traço e reduziu a divergência de 1.560 pixels para poucos pixels de diferença unitária. A medição da LUT interpolada encontrou erro máximo de aproximadamente `2.66 × 10⁻⁷`.

A correção definitiva passou a interpolar entradas adjacentes. Além disso, quando ambos os pontos de controle satisfazem exatamente `p1.x = p1.y` e `p2.x = p2.y`, a curva paramétrica tem `X(t) = Y(t)` para todo `t`: trata-se matematicamente da identidade. Nesse caso, a função retorna a pressão limitada ao domínio diretamente, sem aproximá-la pela LUT. Não é uma tolerância visual: é a avaliação exata de uma curva identidade.

### Verificação de regressão

- Um dab, baixa pressão, tamanho fixo, taper e sem taper: buffers idênticos entre TS e WASM.
- Traço reto de 32 amostras: 745 dabs em ambos os runtimes após interpolação da LUT.
- Espiral de 120 amostras: 2.203 dabs em ambos os runtimes.
- Teste da curva identidade: 4.097 pontos; erro máximo final exatamente zero.

A hipótese transitória de que o taper fosse assimétrico foi rejeitada na inspeção completa: os dois caminhos têm tratamento de finalização/taper. Ela não foi usada como correção.

## 3. Paridade de imagem — resultado final

Comparação reproduzida no mesmo cenário do M0:

- Canvas: 1.024 × 768 = 786.432 pixels.
- RGBA: 3.145.728 bytes por buffer.
- M0: 1.560 pixels divergentes (0,198364%), delta máximo de canal 7.
- M1: **0 bytes divergentes, 0 pixels divergentes, delta máximo 0**.
- Camada ativa isolada: também **0 bytes e 0 pixels divergentes**.
- SHA-256 do RGBA TypeScript: `e9079d4312a5cf7df965070cd7e8b3e799dc2e1dc0d17f7ada2ef49ef9fe62dc`.
- SHA-256 do RGBA WASM: o mesmo `e9079d4312a5cf7df965070cd7e8b3e799dc2e1dc0d17f7ada2ef49ef9fe62dc`.
- Hash interno de canvas do workload: `04875c77`, estável em todas as repetições medidas.

O comparator e os buffers M1 estão nesta pasta. Os goldens M0 não foram sobrescritos.

## 4. Contrato de telemetria e medição

### Contrato

A serialização de Rust agora publica exatamente os nove campos camelCase usados pela Bridge:

`totalStrokes`, `totalDabs`, `lastStrokeMs`, `avgMsPerDab`, `lastCompositingMs`, `cowDetachments`, `activeTilesCount`, `allocatedMemoryKiB`, `canvasPixelHash`.

O campo `allocatedMemoryKiB` tem renomeação explícita para preservar a sigla `KiB`. A Bridge valida payload objeto, inteiros não negativos, números finitos não negativos e hash hexadecimal de oito dígitos; payload inválido falha na fronteira em vez de propagar propriedades `undefined`.

### Relógio e tempos

- WASM: relógio monotônico `performance.now()`.
- Host Rust: `std::time::Instant`.
- Armazenamento de telemetria: precisão de nanossegundos convertida para milissegundos.
- Stroke: acumula início, amostras/movimentos, catch-up e finalização.
- Composição: cronometra separadamente a composição efetiva dos layers.
- TS fallback: mantém medições reais e precisão de seis casas decimais.
- Removidos os valores sentinela fixos de `0,05 ms`.

O teste de serialização Rust cobre os nomes exatos, incluindo `KiB`; a integração Bridge valida todos os nove campos e confirma que o stroke reporta tempos reais.

### Build reprodutível dos bindings WASM

O script `engine:build` anterior anexava `getWasmMemory()` ao JavaScript gerado, mas não declarava a função no `.d.ts`. Isso era uma das falhas de type-check na Bridge e nos scripts de benchmark. O novo `scripts/append-wasm-memory-bridge.mjs` faz ambos os passos de forma idempotente, e o script foi integrado ao comando `npm run engine:build`.

## 5. Benchmarks controlados TS/WASM

Workload de referência: espiral determinística G-Pen com 120 amostras, canvas 1.024 × 768, duas aquecidas e dez repetições medidas, Node v24.16.0, Windows x64.

| Métrica | TS fallback | Rust/WASM |
|---|---:|---:|
| Wall time mediano do fluxo | 24,205 ms | 19,516 ms |
| Wall time p95 | 24,8687 ms | 20,0647 ms |
| Stroke interno mediano | 5,2494 ms | 7,15105 ms |
| Composição mediana | 0,2015 ms | 0,13475 ms |
| Hash do canvas | `04875c77` | `04875c77` |

Dez de dez hashes foram idênticos em cada runtime; o juiz Bridge passou em todas as amostras WASM e recebeu a telemetria com os nove campos válidos.

Esses números descrevem apenas esse processo Node e workload aquecido. O menor wall time agregado WASM não prova superioridade arquitetural: o stroke interno Rust medido foi maior que o TS nesta execução, e faltam os custos de WebView, GPU, cópia/marshalling, IPC/Tauri e cold startup. Nenhum cutover foi decidido.

## 6. Gates finais

| Gate | Resultado | Observação |
|---|---|---|
| `npm run test` | **PASS — 43/43** | Testes Engine/Bridge e regressões de pressão |
| `npm run engine:test` | **PASS — 21/21** | 2 testes novos de telemetria + 19 testes Rust de fundação |
| `npm run engine:build` | **PASS** | Rust release, wasm-bindgen e declaração de memória gerada |
| `cargo check --manifest-path src-tauri/Cargo.toml` | **PASS** | Compila host Tauri; não prova integração funcional |
| `npm run build` | **PASS** | Vite concluiu; chunk JavaScript de 646,37 kB continua acima do aviso de 500 kB |
| `npm run mcp:audit` | **PASS — 9 fluxos / 84 gates** | Continua executando TypeScript fallback; não é validação de WASM/Tauri |
| `npm run lint` | **FAIL — 29 diagnósticos** | 28 em `src/engine/engine-arccc.test.ts` (fixtures/tipos legados) e 1 comparação de literal `select` em `src/ui/core/canvas-viewport/index.tsx:508` |

A correção removeu do lint os erros de `getWasmMemory` e os dois erros de nulabilidade `Rect | null | undefined` na fronteira de stroke. O lint continua bloqueado por erros não abrangidos neste M1; não foram desativados arquivos, regras ou testes para ocultá-los.

Não executados: `npm run desktop:build`, validação funcional em WebView/Tauri e testes com mesa digitalizadora física.

Os logs integrais de gates estão nesta pasta: `npm-build.log`, `npm-test.log`, `engine-test.log`, `engine-build-final.log`, `tauri-cargo-check.log`, `mcp-audit-final.log` e `npm-lint-final.log`.

## 7. Arquivos de implementação alterados

- `crates/aladyn-engine/src/infra/mod.rs` — contrato serde, relógio monotônico, precisão e testes da telemetria.
- `crates/aladyn-engine/src/boundary/mod.rs` — medição de processamento de stroke e composição efetiva.
- `src/engine/boundary/index.ts` — tempos reais no fallback e nulabilidade explícita.
- `src/engine/infrastructure/index.ts` — preservação da precisão das medições TS.
- `src/bridge/core/bindings/index.ts` — parser/validador do contrato público.
- `src/bridge/rust-bridge.test.ts` — regressões do contrato e tempos observáveis.
- `src/engine/core/math/index.ts` — interpolação de LUT e caminho exato para curva identidade.
- `src/engine/engine-arccc.test.ts` — garantia de identidade exata da pressão.
- `scripts/append-wasm-memory-bridge.mjs` e `package.json` — geração idempotente do helper e declaração TypeScript.

Os arquivos WASM gerados foram regenerados. Nenhum arquivo dentro do M0 foi alterado.

## 8. Estado de conformidade e próximo gate arquitetural

A matriz ARCcC mantém a mesma contagem global: **4 conformes, 10 parciais, 16 não conformes e 2 não verificados**. A paridade do critério ARC-18 agora está comprovada por comparator e golden externo; ele permanece parcial porque P5 ainda não executa/persiste automaticamente essa comparação. A telemetria de runtime e as evidências dos critérios ARC-08, ARC-17, ARC-20 e ARC-21 melhoraram, mas suas lacunas de schema abrangente, integração do juiz e execução Tauri/hardware ainda não foram fechadas.

M1 fecha os defeitos empíricos de telemetria e TS/WASM pixel parity para o cenário testado. O próximo gate arquitetural deve ser uma fatia vertical Tauri de documento/stroke/undo/redo/save-load, com hashes compartilhados e estado único provado, seguida por benchmark equivalente do caminho desktop. A escolha do runtime vem depois dessa evidência, não antes.


## 9. Integridade do pacote e estado do repositório

- Inventário final M1: 72 arquivos/artefatos com SHA-256, manifesto em `M1-FINAL-CHECKSUMS.csv`; verificação de leitura posterior: 0 divergências.
- A linha do tempo M1 preserva o status inicial, o diff pré-alteração dos arquivos-alvo e seus hashes em `M1-initial-workspace-status.txt`, `M1-prechange-target-diff.patch` e `M1-PRECHANGE-CHECKSUMS.csv`.
- M0 foi verificado separadamente: 37/37 arquivos correspondem ao seu inventário SHA-256, sem qualquer divergência.
- HEAD permanece `3cfe1d39f46de33276f5693e95f785d46dc213fc`; nenhum arquivo está staged e nenhum commit/reset foi executado durante M1.
- O manifesto final exclui a si próprio do cálculo para evitar hash autorreferencial; seu SHA-256 foi recalculado e verificado após a última atualização do relatório.
