# ADR: renderer contínuo para óleo e impasto

- **Status:** integração Rust para EngineType::OilImpasto validada; Tauri compilado; lint TypeScript limpo; 155 testes JS/TS e 66 testes Rust aprovados; guard de grafo confirma runtime exclusivamente nativo; smoke test com stylus informado como executado pelo usuário, sem métricas anexadas nesta etapa
- **Data da decisão inicial:** 2026-11-28
- **Escopo:** motor Rust nativo e sessão ativa do Aladyn
- **Implementação:** `crates/aladyn-engine/src/brush/materials/swept_oil.rs`
- **Benchmark:** `crates/aladyn-engine/examples/oil_swept_renderer_benchmark.rs`
- **Resultados:** `artifacts/oil-swept-renderer-benchmark/`

## 1. Decisão arquitetural

O óleo/impasto usa uma geometria de traço contínuo (*swept stroke renderer*) em vez de uma sequência de stamps independentes. O renderer de dabs permanece como caminho padrão para lápis, tinta, marcadores, partículas, carimbos e os demais materiais.

A seleção acontece no motor Rust, dentro da sessão ativa. A UI continua enviando poses e parâmetros; não executa geometria, deposição, relevo ou mistura física. Tauri continua sendo a única ponte/runtime do aplicativo e Rust permanece como fonte única da verdade.

A integração é específica para depósitos normais de `EngineType::OilImpasto`. Presets ou dabs marcados como eraser continuam no caminho anterior de dabs.

## 2. Evidência que motivou a mudança

O preset de referência `Flat Oil Impasto` usa 36 px, opacidade 95%, flow 85%, hardness 75%, spacing 8%, grooves 55%, impasto 65%, specular 45%, viscosity 75%, paint depletion 15%, textura `canvas-weave` em 65% e wet mix 35%.

A inspeção do traço original mostrou contornos periódicos de dabs. O espaçamento original de 8% já correspondia a cerca de 2,88 px entre centros; a densidade não era o único problema.

O primeiro microbenchmark isolou a geometria:

| Trajetória | Dabs baseline | Dabs a 4% | Dabs a 2% |
|---|---:|---:|---:|
| Reta | 234 | 467 | 934 |
| Curva suave | 238 | 475 | 950 |
| Curvas fechadas | 285 | 570 | 1.139 |

Diminuir o espaçamento quase duplicava ou quadruplicava o trabalho sem eliminar a natureza de carimbo. Desligar as ranhuras reduzia a oscilação de relevo, mas também não unia os domes. O renderer nativo anterior não consumia `texture_id`, `texture_strength` ou `viscosity`.

**Conclusão:** reduzir globalmente o gap não era uma correção arquitetural. Era necessário varrer uma superfície entre poses e manter estado material durante o traço.

## 3. Geometria e estado material implementados

Arquivo principal: `crates/aladyn-engine/src/brush/materials/swept_oil.rs`.

O `OilSweptStrokeRenderer` mantém estado por sessão e por trilha gerada por simetria:

- `begin`: cria a pose inicial e desenha a tampa elíptica orientada de pen-down;
- `extend`: varre a seção entre poses estabilizadas adjacentes; as junções internas usam seções contínuas, sem tampas arredondadas por evento;
- `finish` / `finish_last`: desenha uma única tampa terminal no pen-up e limpa o estado transitório;
- `end`: cancela/libera uma sessão sem preservar buffers transitórios.

A geometria usa curva Hermite cúbica quando há curvatura suficiente e projeção simples para segmentos quase retos. A caixa de rasterização usa o suporte projetado da elipse e o casco convexo dos pontos de controle da curva. A orientação da ponta é mantida separada da tangente do percurso.

O material inclui:

- quadro da ponta e distância acumulada ao longo do traço;
- fase determinística das cerdas, ancorada à distância do percurso e contínua entre feixes;
- relevo, ranhuras e iluminação especular fundidos no `StrokeInkLedger`;
- buffer de opacidade por tile ativo, pertencente à sessão;
- wet pickup por pixel somente da camada-base anterior ao traço;
- depleção de tinta em função da distância percorrida;
- textura de papel aplicada à deposição e ao perfil de relevo;
- modulação por viscosidade: retenção de ranhuras/relevo e redução de wet pickup em viscosidade mais alta;
- seleção e alpha lock por pixel, respeitando pixels transparentes mesmo quando o tile contém outros pixels opacos.

As coordenadas subpixel relevantes são estabilizadas para reduzir diferenças numéricas entre subdivisões equivalentes. A fase das cerdas é função determinística da posição transversal e da distância do traço; não depende do frame nem reinicia em cada evento.

## 4. Integração na sessão ativa Rust

O dispatch foi ligado em `crates/aladyn-engine/src/boundary/mod.rs`, dentro de `ActiveStrokeSession`.

A escolha de renderer é encapsulada por `rasterize_active_stroke_dabs`:

- `OilImpasto` normal: mantém um `OilSweptStrokeRenderer` por trilha/dab de simetria e chama begin/extend;
- demais materiais e dabs erase: mantêm `BrushEngine::rasterize_dab_at_stroke_distance`.

Os caminhos abaixo foram conectados à mesma sessão:

1. pointer-down / `begin_stroke`;
2. movimento / `move_stroke`;
3. catch-up do estabilizador / `tick_stroke_catchup`;
4. flush de lookahead no pointer-up;
5. micro-taper terminal, mantendo a redução progressiva de raio/opacidade;
6. fechamento com `finish_last` antes do snapshot de histórico e commit da camada.

A cadência de poses para óleo deriva do tamanho efetivo sob pressão e do parâmetro de espaçamento. O valor de referência medido é 8 px para pincel de 36 px e spacing 8%; os limites de cadência são 2,5–18 px. Essa cadência é amostragem geométrica da superfície contínua, não gap entre stamps visíveis.

A geometria e a deposição permanecem inteiramente em Rust. Nenhuma lógica de pintura foi movida para TypeScript, WASM, bridge ou UI.

## 5. Benchmark final: qualidade e desempenho

O harness executa 36 combinações: 3 trajetórias × 12 variantes. Cada combinação tem uma execução de aquecimento, cinco medições e verificação de hash determinístico. O tempo reportado inclui geração de poses/dabs e rasterização nativa; não inclui UI, bridge, apresentação do canvas ou espera real do dispositivo.

Trajetórias por comprimento de arco:
- reta: 672 px;
- curva suave: 683,37 px;
- curvas fechadas: 819,67 px.

### 5.1 Renderer baseline contra Swept a 8 px

| Trajetória | Dab baseline | Swept 8 px | Variação |
|---|---:|---:|---:|
| Reta | 9,547 ms | 4,756 ms | 50,2% mais rápido |
| Curva suave | 10,767 ms | 8,440 ms | 21,6% mais rápido |
| Curvas fechadas | 12,192 ms | 10,228 ms | 16,1% mais rápido |

O Swept a 8 px utiliza aproximadamente 64% menos poses que o baseline (85 vs 235 na reta; 87 vs 239 na curva suave; 104 vs 286 nas curvas fechadas). O RMS de variação do relevo no eixo caiu de 0,0807 para 0,0061 na reta, de 0,0769 para 0,0364 na curva suave e de 0,0713 para 0,0428 nas curvas fechadas.

As variantes 4 px e 2,88 px também foram medidas. Elas aumentam a contagem de poses, sem produzir uma vantagem uniforme sobre 8 px. O intervalo de 8 px é o padrão de amostragem adotado pela conversão atual; os controles do usuário continuam influenciando a cadência de acordo com tamanho e spacing.

### 5.2 Textura e viscosidade

As variantes a 8 px com textura zero, viscosidade zero e viscosidade máxima alteraram o hash da imagem e o perfil de relevo, confirmando que os parâmetros agora são consumidos no Swept renderer.

Na reta, por exemplo:
- textura padrão: RMS de relevo 0,00609;
- textura zero: RMS 0,00128;
- viscosidade baixa: altura média de centro 0,5295;
- viscosidade alta: altura média de centro 0,6962.

Os valores são efeitos do modelo experimental implementado, não uma alegação de equivalência física completa com tinta a óleo real. A calibração visual de material continua passível de benchmark externo adicional.

### 5.3 Entrada variável: 30/60/120 Hz

Foram testadas as mesmas trajetórias com tamanho 36 px, velocidade de referência 1.000 px/s, pressão determinística entre 0,30 e 0,95 e tilt variável de até ±24°/±18°.

| Trajetória | 30 Hz | 60 Hz | 120 Hz |
|---|---:|---:|---:|
| Reta | 3,411 ms | 3,393 ms | 3,514 ms |
| Curva suave | 5,756 ms | 5,587 ms | 6,152 ms |
| Curvas fechadas | 8,367 ms | 7,708 ms | 7,735 ms |

Os relatórios pixel a pixel comparam 30↔60, 60↔120 e 30↔120 Hz na região pintada. A diferença média por canal foi inferior a 0,14 nível RGB em todos os casos; o p99 foi de 0 a 2 níveis. Existem diferenças máximas isoladas nas transições/extremidades, por isso a conclusão é equivalência visual muito próxima dentro da tolerância medida, não igualdade pixel a pixel.

### 5.4 Tamanho de pincel

Os tamanhos 12, 36 e 72 px foram testados a 60 Hz, com pressão e tilt variáveis.

| Tamanho | Reta | Curva suave | Curvas fechadas |
|---|---:|---:|---:|
| 12 px | 1,607 ms | 3,065 ms | 4,009 ms |
| 36 px | 3,393 ms | 5,587 ms | 7,708 ms |
| 72 px | 7,400 ms | 14,073 ms | 13,655 ms |

As larguras médias medidas mantiveram proporção aproximada de 1:3:6 entre os tamanhos, com pequenas diferenças ligadas à curvatura e pressão.

### 5.5 Trabalho por pixel/tile

O CSV também registra `tiles_visited`, `candidate_pixels`, `covered_pixels` e `deposited_pixels`. A otimização reduz consultas repetidas ao ledger, buffer de opacidade e scratch grid, usando uma consulta/acesso mutável por tile e acumulando dano pelos limites do segmento. A caixa delimitadora por suporte da elipse e casco convexo reduz pixels candidatos sem cortar a faixa varrida.

Artefatos:
- `oil-swept-results.csv`
- `oil-swept-report.json`
- `oil-swept-straight-matrix.png`
- `oil-swept-gentle_curve-matrix.png`
- `oil-swept-tight_turns-matrix.png`
- três arquivos `*-input-rate-parity.csv`

## 6. Validação automatizada

A suíte completa de `aladyn-engine` passou com **66 testes, 0 falhas**:
- 35 testes unitários;
- 28 testes de fundação;
- 3 testes de percurso/depleção.

Os 14 testes ligados ao Swept/óleo cobrem:
- cobertura reta, curva suave e curvas fechadas;
- equivalência de subdivisões colineares e estabilidade de amostragem curva;
- wet pickup sobre camada-base não uniforme;
- determinismo e continuidade da fase das cerdas;
- efeito observável de textura e viscosidade;
- alpha lock por pixel e seleção retangular;
- tampas de pen-down e pen-up;
- limpeza do estado no fim do traço;
- cadência para 12/36/72 px e limites.

Dois testes na fachada Rust cobrem:
- óleo real em ActiveStrokeSession, pintura, commit como um item de histórico, undo e redo com hash restaurado exatamente;
- G-Pen mantendo o renderer anterior de dabs e sem alocar estado Swept.

Validação de build:
- `cargo check --manifest-path crates/aladyn-engine/Cargo.toml`: passou;
- `cargo test --manifest-path crates/aladyn-engine/Cargo.toml`: passou;
- `cargo check --manifest-path src-tauri/Cargo.toml`: passou;
- `cargo build --manifest-path src-tauri/Cargo.toml`: passou, linkando `aladyn-studio-desktop`;
- `rustfmt --check` nos arquivos Rust alterados nesta etapa: passou;
- `git diff --check`: passou.

Avisos existentes que permaneceram:
- `serde-wasm-bindgen` não utilizado no manifest do engine;
- `bytemuck` não utilizado no manifest do host Tauri;
- avisos do Git sobre conversão LF/CRLF em arquivos já modificados.

## 7. Semântica de UI e pré-visualização

A alteração do renderer muda o significado do controle antes chamado “Espaçamento dos Dabs”:

- Para Oil Impasto, o Brush Studio apresenta **Cadência do Traço**. O valor continua salvo no campo spacingRatio, mas controla a cadência das poses enviadas ao swept renderer; não cria lacunas entre carimbos.
- O intervalo efetivo de UI para óleo foi limitado a 4–35%, coerente com o contrato Rust. Os demais pincéis mantêm “Espaçamento” e o limite anterior de 4–60%.
- A prévia local de óleo no Brush Studio e no painel mostra somente uma geometria contínua representativa, com linhas de cerdas ilustrativas. Ela não simula pigmento, textura física, relevo nem mistura; essas operações permanecem exclusivamente no renderer Rust. As outras prévias continuam usando o modelo visual de dabs.

Validação da UI e dos contratos:
- npm run lint / tsc --noEmit: passou sem erros.
- npm test: **155 testes, 17 suítes, 0 falhas, 0 ignorados**.
- npm run build / Vite production bundle: passou.
- native-runtime-boundary.test.ts: passou. O teste compila a entrada real src/main.tsx em memória com esbuild, inspeciona o grafo local resolvido e confirma presença de NativeEngineSessionClient / NativeStudioBridgeAdapter, sem alcançar o bridge legado, WASM, renderer de materiais TS, canvas/seleção/camadas TS ou o executor MCP legado.
- As 28 falhas de tipagem originais estavam em fixtures de src/engine/engine-arccc.test.ts. Foram corrigidas para os contratos atuais (DabInstance, OilImpastoParams, SelectionMask, PixelFormat, PointerSample e assinaturas de StudioBridge). Nenhum renderer, fachada de produção ou comportamento do motor foi alterado para satisfazer os testes.
- O usuário informou que executou o smoke test manual com stylus. Não foram anexados JSON de diagnóstico, tempos ou observações qualitativas nesta etapa; por isso a execução é registrada como informada, sem alegar um resultado quantitativo.
## 8. Critérios de aceitação e estado

| Critério | Estado |
|---|---|
| Sem repetição periódica de carimbos em reta e curvas | Passou nos benchmarks e matrizes |
| Sem lacunas centrais em reta, curva suave e curva fechada | Passou nos testes |
| Fase de cerdas determinística e contínua entre eventos | Passou nos testes |
| Pressão/tilt e 30/60/120 Hz | Passou dentro da tolerância de imagem medida |
| Tamanhos 12/36/72 px | Benchmark executado |
| Textura e viscosidade com efeito observável | Passou em testes e benchmark |
| Seleção e alpha lock | Passou na fachada/renderer |
| Begin/move/catch-up/flush/taper/finish em ActiveStrokeSession | Integrado e coberto pela fachada |
| Histórico, undo e redo | Passou em teste de integração |
| Outros materiais sem regressão de dispatch | G-Pen validado no caminho de dabs; suíte completa passou |
| Host Tauri compila e linka | Passou |
| Smoke test manual com stylus no app aberto | Executado pelo usuário; resultado não quantificado nesta etapa |

## 9. Decisão após integração

O Swept renderer foi conectado ao caminho Rust de produção para depósitos normais `OilImpasto`, mantendo o caminho de dabs para outros materiais e para eraser. A integração está validada por testes da fachada, suíte completa e build/link do host Tauri.

Após a confirmação do usuário de que executou o smoke test com stylus, a próxima verificação empírica é consolidar o resultado observado (pressão/tilt, latência percebida, textura e acabamento) com os diagnósticos exportados, caso estejam disponíveis. Nenhum resultado numérico ou qualitativo foi presumido nesta decisão.

## 10. Garantias de isolamento e estado do workspace

- Rust permanece SSOT para geometria, materiais e composição.
- Tauri permanece a única ponte/runtime do app.
- Não foi criado renderer paralelo em TypeScript/WASM.
- Presets e documentos do usuário não foram alterados.
- A sessão ativa usa a camada-base e o ledger existentes; o histórico continua sendo um snapshot atômico do traço.
- Os demais materiais continuam no renderer de dabs.
- Nenhum commit ou push foi realizado.
- Alterações pré-existentes e não relacionadas no workspace foram preservadas.

## 11. Fronteira de runtime e isolamento do engine

O teste src/bridge/native-runtime-boundary.test.ts verifica o grafo real de imports alcançável a partir de src/main.tsx, usando o metafile do esbuild sem emitir bundle para disco.

A auditoria encontrou uma dependência indireta relevante: src/bridge/boundary/contracts/index.ts importava enums e BezierLutCurve pelo barrel src/engine/index.ts. Esse barrel reexporta o núcleo completo do engine legado e fazia o bundle Tauri alcançar materiais de pintura, canvas, seleção e camadas TypeScript, apesar de a sessão de pintura ativa estar em Rust.

Correções realizadas:
- Os contratos agora importam valores puros diretamente de src/engine/core/math e src/engine/utils, sem atravessar src/engine/index.ts.
- TILE_SIZE foi isolado em src/engine/utils/tile-constants.ts; o módulo de canvas mantém seu reexport compatível e o adaptador Tauri lê a constante sem carregar SparseTileGrid.
- A calibração de pressão foi separada em src/engine/core/stroke/pressure-calibration.ts. A UI conserva somente normalização/estatística/sugestão de calibração; StrokeEngine, estabilização, interpolação e emissão de dabs ficam fora do bundle Tauri.
- O guard de runtime reprova se a entrada da aplicação voltar a alcançar src/bridge/core/bindings, src/engine/boundary, src/engine-wasm, materiais de pintura TS, canvas/seleção/camadas TS ou o executor MCP legado.
- O guard também usa uma whitelist positiva: utils e constantes de tile, math/viewport, color, texture, geometria de tip shapes e pressure-calibration. Qualquer novo módulo src/engine fora dessa lista falha o teste e exige revisão arquitetural.

O arquivo src/engine/engine-arccc.test.ts continua como suíte de referência de comportamentos antigos e seus cenários ainda exercitam a implementação de materiais TS apenas durante testes. Isso não significa que esse engine esteja no runtime do aplicativo: o grafo de produção verificado pelo esbuild permanece nativo e o executor Node MCP antigo continua fail-closed. A migração futura desses cenários para testes Rust/fachada permanece uma evolução de cobertura, não uma razão para recolocar um segundo engine na aplicação.

Validação nativa após o isolamento:
- cargo test --manifest-path crates/aladyn-engine/Cargo.toml: 66 testes aprovados (35 unitários, 28 fundação, 3 percurso/depleção).
- cargo build --manifest-path src-tauri/Cargo.toml: passou e linkou o host desktop.
- rustfmt --check nos arquivos Rust relevantes: passou.
- git diff --check: passou.
