# M0 — Congelamento de Evidências
## Aladyn Studio / ARCcC v1.3.0

**Data:** 2026-11-02  
**Norma:** ARCcC v1.3.0, manifesto de 2026-10-23  
**Status:** baseline de workspace congelada; benchmarks comparáveis de TypeScript e Rust/WASM capturados; Tauri nativo e hardware físico ainda não homologados.

---

## 1. Decisão executiva

M0 preserva um estado identificável do workspace, registra o ambiente, os diffs existentes, hashes de arquivos, resultados de gates, benchmarks e imagens de referência. Nenhum arquivo-fonte da aplicação foi alterado durante esta etapa.

**Não foi escolhida uma engine autoritativa e não foi executado cutover.** A decisão fica para M1, depois de corrigir e medir as divergências observadas.

Há três fatos que impedem escolher um runtime agora:

1. O caminho Rust/WASM tem menor tempo medido neste workload, mas o buffer final não apresenta paridade exata com o fallback TypeScript.
2. O payload de telemetria Rust usa chaves `snake_case`; a Bridge/judge espera propriedades `camelCase`. O juiz recebe `undefined` e o relatório de simulação WASM perde métricas.
3. O host Tauri compila, mas não há evidência de que a UI consuma os comandos nativos de desenho; a sessão desktop pode estar usando outra instância de engine.

O baseline atual é uma **fotografia experimental do workspace modificado existente**, não uma afirmação de que o commit HEAD sozinho produziu os resultados.

---

## 2. Identidade do snapshot

| Campo | Valor |
|---|---|
| Repositório Git raiz | `Z:/DEV REPOS/+ Lumenia Remake` |
| Workspace | `Nova pasta/aladyn-studio-—-arccc-digital-painting-engine/` |
| Branch | `master` |
| Commit HEAD | `3cfe1d39f46de33276f5693e95f785d46dc213fc` |
| Estado inicial do workspace | 12 arquivos rastreados modificados + 1 artefato pré-existente não rastreado |
| Entradas de status no repositório pai | 204 |
| Arquivos rastreados no workspace | 195 |
| Arquivo pré-existente não rastreado incluído na hash list | matriz de conformidade |
| Inventário SHA-256 inicial | 195 arquivos rastreados sem divergência; 1 matriz pré-existente foi atualizada intencionalmente durante M0 |
| Patch binário do workspace vs HEAD | `workspace-diff-from-HEAD.patch` |
| SHA-256 do patch | `CDEA111F38C1C83FEB6FD79FCB8AD909BCA72FF7B863F2ACC5E9FFC3C13B9BDE` |
| Diff staged inicial | vazio |
| Arquivo de manifesto | `snapshot-manifest.json` |

O Git root é um diretório pai que contém outros projetos. O status do pai foi preservado separadamente em `parent-repository-status.txt`; alterações e exclusões em diretórios irmãos não foram atribuídas ao workspace Aladyn.

A pasta M0 foi criada depois da fotografia inicial e, por isso, seus arquivos não pertencem ao inventário inicial. A matriz de conformidade já existia no início de M0 e foi incluída como a única entrada não rastreada; ela foi atualizada intencionalmente depois, ao reclassificar ARC-18/20/21. Os hashes inicial e atual dessa matriz são documentados na seção de integridade. Os hashes finais dos artefatos M0 estão em `evidence-artifact-hashes.csv`.

### Integridade após os gates

Depois dos comandos de validação e benchmarks:

- SHA-256 do diff rastreado atual = SHA-256 do patch congelado.
- Os 195 arquivos rastreados do inventário inicial foram recalculados; divergências: 0.
- A única entrada não rastreada pré-existente era a matriz ARCcC. Ela foi atualizada intencionalmente em M0 para refletir a nova evidência: SHA-256 no congelamento `CDFED0605BA33862BF1FE8ECB7D54C7965FB25FB03D95604CDCF80CDF95C5515`; SHA-256 após atualização `41D2F402026B513417D78319294ECF89EC6AF58DE261A84EC29D07F4393150E1`.
- A divergência dessa única entrada é uma alteração documental intencional e está identificada; não é uma alteração de código-fonte.
- Nenhum arquivo-fonte rastreado mudou durante M0.

Os novos relatórios/scripts foram adicionados apenas ao diretório de evidências P5.

---

## 3. Ambiente experimental

| Componente | Ambiente |
|---|---|
| Sistema operacional | Windows 11 Home Single Language, build 26200, 64-bit |
| CPU | Intel Core i5-11400 @ 2.60 GHz, 12 processadores lógicos |
| RAM visível | 21.262.274.560 bytes (~19,8 GiB) |
| GPU discreta | AMD Radeon RX 580 2048SP, driver 31.0.21925.1001 |
| GPU integrada | Intel UHD Graphics 730, driver 30.0.101.1273 |
| Node | v24.16.0 |
| npm | 11.13.0 |
| Bun | não instalado |
| Rustc | 1.95.0 |
| Cargo | 1.95.0 |
| wasm-bindgen | 0.2.100 |
| Targets Rust instalados | wasm32-unknown-unknown; x86_64-pc-windows-msvc |

O ambiente integral está em `environment.txt`. A GPU/CPU registradas identificam a máquina; o benchmark atual é majoritariamente CPU/runtime e **não** é uma medição do compositor GPU do WebView.

---

## 4. Gates executados

| Gate | Resultado | Evidência |
|---|---|---|
| `npm run lint` | **Falhou — exit 1** | `npm-lint.log` |
| `npm run test` | **43 passou / 0 falhou — exit 0** | `npm-test.log` |
| `npm run engine:test` | **19 passou / 0 falhou — exit 0** | `rust-engine-test.log` |
| `cargo check --manifest-path src-tauri/Cargo.toml` | **Passou — exit 0** | `tauri-cargo-check.log` |
| `npm run build` | **Passou — exit 0** | `vite-production-build.log` |
| `npm run mcp:audit` | **9 fluxos / 84 gates — exit 0** | `mcp-audit-typescript-fallback.log` |

### Interpretação

O type-check continua falhando. Entre os diagnósticos observados estão import ausente de `getWasmMemory` na tipagem gerada, incompatibilidades de nulabilidade, tipos de `DabInstance`, `OilImpastoParams`, `SelectionMask`, `PixelFormat`, chamadas com assinaturas divergentes e comparação de ferramenta inválida no viewport.

Os 43 testes TypeScript e os 19 testes Rust passam, mas isso não substitui o type-check integral.

O build Vite emite alerta porque o chunk principal ultrapassa 500 kB. Não houve divisão de bundle nesta etapa.

**Nota de integridade da coleta:** uma primeira tentativa de arquivar os logs ocorreu sem definir o diretório de trabalho e executou comandos fora do workspace. Seus exit codes foram descartados e a tentativa foi documentada em `invalid-capture-attempt-note.md`. A coleta válida foi repetida com `Set-Location` explícito; os logs finais e `gate-results.txt` correspondem à execução correta.

---

## 5. Benchmark controlado: TypeScript fallback × Rust/WASM

### Protocolo comum

- Canvas: 1024 × 768.
- Fluxo: G-Pen, espiral determinística, 120 amostras.
- 2 iterações de aquecimento.
- 10 iterações medidas.
- Mesmo host Windows, Node v24.16.0 e orquestração `mcpExecutePracticalFlow`.
- Métricas de parede medidas com `performance.now()`.
- Hash e imagem capturados do buffer final de cada runtime.

### Resultados

| Métrica | TypeScript fallback | Rust/WASM |
|---|---:|---:|
| Runtime efetivamente selecionado | TypeScript | Rust/WASM |
| Confirmação do runtime | `isWasmAccelerated=false` | `isWasmAccelerated=true` |
| Mediana wall time do fluxo | **24,4959 ms** | **19,3280 ms** |
| p95 wall time | 26,0323 ms | 19,8143 ms |
| Mínimo wall time | 23,7431 ms | 19,0407 ms |
| Máximo wall time | 26,6404 ms | 19,8349 ms |
| Stroke interno reportado | mediana 5,3475 ms | não disponível pela Bridge |
| Hash do buffer/telemetria | `46cfaa28` | `04875c77` |
| Estabilidade do hash nas 10 execuções | 10/10 iguais | 10/10 iguais |
| Tiles ativos | 7 | 7 (telemetria bruta) |
| Memória alocada reportada | 448 KiB | 448 KiB (telemetria bruta) |
| Judge da Bridge | todos os gates aplicáveis passaram | falhou por métricas `undefined` |

A mediana wall time observada foi aproximadamente 21,1% menor no caminho WASM para este workload. **Isso não é, isoladamente, uma decisão de arquitetura.** O resultado WASM ainda tem contrato de telemetria quebrado e paridade de pixels não exata. Também não foram medidos cold-start, WebView compositor ou caminho IPC/Tauri.

### Defeito confirmado de schema da telemetria

O Rust/Serde entrega chaves como:

- `last_stroke_ms`
- `avg_ms_per_dab`
- `last_compositing_ms`
- `active_tiles_count`
- `allocated_memory_kib`
- `canvas_pixel_hash`

A Bridge/judge TypeScript lê:

- `lastStrokeMs`
- `avgMsPerDab`
- `lastCompositingMs`
- `activeTilesCount`
- `allocatedMemoryKiB`
- `canvasPixelHash`

O juiz recebe `undefined`; o relatório WASM não preenche `strokeDurationMs`, hash e contagem de tiles. O benchmark WASM leu o payload bruto apenas para preservar evidência. **Nenhuma correção de schema foi aplicada em M0.**

Os valores temporais brutos do WASM foram quantizados em 0,05 ms para duração de stroke/composição e 0 para média por dab. Eles não são uma medição suficientemente resolvida para comparar microssegundos; a comparação temporal apresentada usa a medição externa de wall time.

Arquivos:
- `typescript-benchmark.json`
- `wasm-benchmark.json`
- `benchmark-typescript.ts`
- `benchmark-wasm.ts`

---

## 6. Paridade de pixels e golden buffers

Ambos os runtimes foram executados no mesmo workload e o buffer final RGBA de 1024×768 foi preservado:

- `typescript-golden.rgba` e `typescript-golden.png`
- `wasm-golden.rgba` e `wasm-golden.png`

### Comparação exata

| Métrica | Resultado |
|---|---:|
| Pixels totais | 786.432 |
| Pixels idênticos | 784.872 |
| Pixels divergentes | **1.560 (0,198364%)** |
| Bytes RGBA divergentes | 3.650 de 3.145.728 |
| Bounding box de divergência | x=395..642, y=253..485 (248×233) |
| Bytes/canais R divergentes | 683 |
| Bytes/canais G divergentes | 1.493 |
| Bytes/canais B divergentes | 1.474 |
| Bytes/canais A divergentes | **0** |
| Pixels com alfa divergente | **0** |
| Delta absoluto máximo por canal | 7 |
| Erro absoluto médio por canal | 0,002442 |

Conclusão: 99,801636% dos pixels são idênticos, mas a paridade **não** é bit-exact. As diferenças estão numa região delimitada do traço, com alfa idêntico e pequenos desvios RGB. O relatório inclui amostras de coordenadas e valores por canal.

Não foi inferida a causa raiz. O próximo diagnóstico deverá investigar arredondamento/coverage, LUT de cor, blend e diferenças de ponto flutuante, sem alterar o baseline.

Arquivos:
- `pixel-parity-report.json`
- `compare-golden-buffers.mjs`
- `png-artifact-helper.ts`

---

## 7. Tauri nativo e hardware — pendente

`cargo check` passou, mas isso não prova que a aplicação desktop desenha pelo estado do host nativo.

A inspeção anterior identificou:
- O host Tauri cria uma instância `AladynPaintingEngineFacade` dentro de `AppState`.
- A UI cria seu próprio `EngineBridgeClient`, que seleciona WASM ou TypeScript fallback.
- Os comandos nativos de stroke/undo/redo não tinham consumidores encontrados no frontend.
- A integração Win32 tablet observada devolve capacidades e dispositivos codificados; não foi comprovada captura real de WM_POINTER.

M0 **não** executou `npm run desktop:build`, teste manual do EXE, nem teste físico de Huion/Wacom. Nenhum benchmark Tauri nativo é apresentado.

---

## 8. Limitações e escopo do M0

M0 entregou snapshot, ambiente, logs, benchmarks dos caminhos TypeScript e Rust/WASM, buffers golden e comparação pixel a pixel. O escopo ainda não inclui:

- baseline e integração funcional do Tauri nativo;
- medição de latência IPC e cópia/marshalling entre WebView e host;
- hardware físico de mesa digitalizadora;
- benchmark 4K repetido com distribuição estatística para cada runtime;
- correção do type-check, schema de telemetria ou divergência pixel a pixel;
- decisão de engine autoritativa, cutover ou remoção de caminho.

Essas lacunas permanecem abertas deliberadamente. M0 não é autorização para reescrever ou otimizar.

---

## 9. Gate para entrar em M1

M1 deve produzir evidência comparável entre os candidatos e decidir a propriedade do estado. Antes do cutover:

1. corrigir o mapeamento tipado de telemetria e provar que o juiz recebe números finitos;
2. explicar e resolver a divergência visual ou definir uma tolerância aprovada, com justificativa por domínio;
3. benchmarkar o mesmo workload e documento nos três caminhos: TypeScript, Rust/WASM e Tauri nativo (se o host desktop for mantido);
4. medir wall time, CPU, memória, cópias, serialização, IPC, stroke latency, liftoff, cancelamento, undo/redo e persistência;
5. validar hashes/golden e semântica de erro, não somente tempo;
6. registrar ADR baseado nas medições;
7. demonstrar uma fatia vertical com uma única autoridade de estado por documento.

**M0 preserva o estado e a evidência. M1 decide a arquitetura.**
