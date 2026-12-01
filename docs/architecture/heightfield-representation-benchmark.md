# Benchmark comparativo de representações persistentes de Heightfield

**Data:** 2026-12-01
**Baseline:** 9c76c27 — docs(architecture): audit persistent heightfield state
**Branch:** feature/tauri-only-runtime
**Ambiente:** Windows; Intel Core i5-11400 (6 núcleos / 12 threads); rustc 1.100.0; cargo 1.100.0
**Execução:** cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_representation_benchmark

## 1. Escopo e isolamento

Esta etapa compara alternativas de armazenamento sem conectar Heightfield à pintura, à layer, ao histórico, à composição ou ao formato .lumen.

O harness foi criado em:

crates/aladyn-engine/examples/heightfield_representation_benchmark.rs

Foram comparados:

- f16 binary16 (armazenado em u16) e f32;
- plano de altura separado (SoA/sidecar) e pixel RGBA8+altura intercalado (AoS);
- valores grandes inline em HashMap, Box, Vec e Arc<Vec>;
- snapshots COW com 50 versões retidas e uma tile alterada por versão;
- percurso de leitura por pixel, incluindo altura central, quatro vizinhos e alpha;
- erro de quantização em faixas numéricas diferentes e comportamento de acumulação sintética.

**Nenhuma estrutura de produção foi modificada.** O benchmark usa dados sintéticos determinísticos, modelos próprios de tile e Arc::make_mut. Ele não substitui testes com SparseTileGrid, LayerStackSnapshot, renderer real, serializador, GPU ou documentos de produção.

## 2. Método e limites de medição

- Tile: 128 × 128 pixels (16.384 amostras).
- Cor: RGBA8, 65.536 bytes por tile.
- Altura: 32.768 bytes em f16 ou 65.536 bytes em f32.
- Memória: delta de bytes solicitados ao allocator do processo por um GlobalAlloc instrumentado. Não é RSS, memória residente, fragmentação real do allocator ou memória GPU.
- CPU: build release; sete amostras por caso; mediana reportada.
- COW: sete execuções; cada execução retém 50 snapshots e altera um tile por versão; a mediana do tempo total é reportada.
- Precisão: um milhão de amostras determinísticas por faixa.
- O codec binary16 implementado no harness não adiciona dependências ao crate. Os testes verificam casos de fronteira, empate round-to-nearest-even e ida/volta exata de todos os valores binary16 finitos e infinitos. Payloads NaN não são comparados bit a bit.

O tempo de conversão f16 é uma linha de base escalar em software. Não usa SIMD, F16C, shader, GPU nem uma biblioteca otimizada de half-float. Portanto, é evidência do custo desta implementação de referência, não do melhor custo possível de f16 na arquitetura final.

## 3. Precisão numérica: f16 contra f32

O renderer de óleo limita impasto_depth e bristle_grooves a [0,1]. O relevo de cerdas é sin(phase) × grooves × 0,40; a cúpula tem máximo 1, e os fatores de máscara, carga e retenção não aumentam esse resultado. A faixa [0,1.4] foi incluída como perfil de referência para a altura transitória atual. Isso não determina a unidade nem a faixa física de um futuro volume persistente que acumule camadas de tinta.

| Faixa de amostras | Erro absoluto máximo | Erro absoluto médio | RMS | Erro relativo máximo |
|---|---:|---:|---:|---:|
| [0,1] | 0,000244141 | 0,000081495 | 0,000106661 | 0,3963% |
| [0,1.4] | 0,000488281 | 0,000127950 | 0,000175635 | 0,7967% |
| [0,4] | 0,000976562 | 0,000325979 | 0,000426644 | 1,4680% |
| [0,16] | 0,003906250 | 0,001303917 | 0,001706577 | 1,3699% |

### 3.1 O algoritmo de acumulação muda a conclusão

Dois ensaios sintéticos de 256 depósitos ilustram comportamentos diferentes:

| Regra de atualização | f32 | f16 quantizado a cada passo | Diferença |
|---|---:|---:|---:|
| Soma de 256 depósitos de 0,001 | 0,256000251 | 0,251953125 | 0,004047126 |
| Máximo entre 256 depósitos | 0,993368447 | 0,993164062 | 0,000204384 |

A soma apresenta deriva acumulada visível no valor numérico do ensaio. O máximo não acumula erro da mesma maneira: o desvio final é compatível com a quantização do valor vencedor.

Esses ensaios **não escolhem** soma, máximo, saturação, compactação ou outro modelo físico. Eles demonstram que não é correto aprovar f16 antes de definir o contrato de acumulação entre pinceladas.

## 4. Memória: SoA/sidecar contra AoS intercalado

Os números abaixo representam o conjunto completo de cor + altura, incluindo os mapas e buffers solicitados ao allocator. Não representam somente o payload teórico.

| Tiles ativos | SoA f16 | AoS RGBA8+f16 | SoA f32 | AoS RGBA8+f32 |
|---:|---:|---:|---:|---:|
| 1 | 96,29 KiB | 96,14 KiB | 128,29 KiB | 128,14 KiB |
| 4 | 384,55 KiB | 384,27 KiB | 512,55 KiB | 512,27 KiB |
| 16 | 1.538,09 KiB | 1.537,05 KiB | 2.050,09 KiB | 2.049,05 KiB |
| 64 | 6.152,28 KiB | 6.148,14 KiB | 8.200,28 KiB | 8.196,14 KiB |
| 256 | 24.609,03 KiB | 24.592,52 KiB | 32.801,03 KiB | 32.784,52 KiB |

A diferença de memória entre SoA e AoS é pequena no documento sem histórico, porque os dois layouts guardam essencialmente os mesmos bytes de cor e altura. O SoA paga um overhead adicional por manter um segundo mapa; o AoS mantém um mapa e um payload por tile.

A economia dominante vem da precisão: f16 reduz pela metade o canal de altura em relação ao f32. Para 256 tiles, a diferença entre as duas precisões é aproximadamente 8 MiB de payload de altura.

## 5. Layout do mapa: valor inline contra armazenamento indireto

O teste armazena somente um canal de altura em cada estrutura. Valores inline fazem o próprio bucket do HashMap reservar espaço para o tile inteiro. Em mapas pequenos, a capacidade reservada causa desperdício elevado.

| Tiles | f16 inline | f16 Box | f32 inline | f32 Box |
|---:|---:|---:|---:|---:|
| 1 | 128,04 KiB | 32,08 KiB | 256,04 KiB | 64,08 KiB |
| 16 | 1.024,17 KiB | 512,55 KiB | 2.048,17 KiB | 1.024,55 KiB |
| 256 | 16.386,52 KiB | 8.200,52 KiB | 32.770,52 KiB | 16.392,52 KiB |

Vec e Arc<Vec> ficaram próximos ao custo de Box, com pequenas diferenças de cabeçalho, controle de referência e capacidade. O resultado confirma que valores de tile grandes não devem ser armazenados inline em um mapa hash sem uma justificativa mensurada.

Isso é relevante para o ledger transitório existente, mas **não é uma recomendação isolada para trocar sua estrutura**: este ensaio mede alocação, não localidade de cache, fragmentação, throughput de acesso aleatório, custo de construção ou concorrência.

## 6. COW e retenção de 50 snapshots

Cada execução começa com um documento de base já alocado. Depois, mantém 50 snapshots e aplica uma escrita em uma tile por versão. O SoA usa um mapa de cor e outro mapa de altura; ambos os mapas são clonados por snapshot, mas o backing RGBA permanece compartilhado. O AoS usa um mapa com RGBA e altura juntos, de modo que uma escrita de altura destaca o tile inteiro.

| Cenário | SoA f16 | AoS f16 | SoA f32 | AoS f32 |
|---|---:|---:|---:|---:|
| 1 tile — bytes adicionais retidos | 1.614,84 KiB | 4.808,40 KiB | 3.214,84 KiB | 6.408,40 KiB |
| 256 tiles — bytes adicionais retidos | 2.458,20 KiB | 5.230,08 KiB | 4.058,20 KiB | 6.830,08 KiB |
| 1 tile — mediana clone+detach | 0,484 ms | 1,614 ms | 0,871 ms | 1,484 ms |
| 256 tiles — mediana clone+detach | 0,835 ms | 1,811 ms | 1,485 ms | 2,103 ms |

No cenário de um tile, o sidecar f16 retém aproximadamente um terço dos bytes adicionais do AoS f16. Isso ocorre porque o detach copia somente 32 KiB de altura, em vez de copiar os 96 KiB combinados de RGBA8+f16. Para f32, a comparação correspondente é 64 KiB de altura contra 128 KiB do tile combinado.

Com 256 tiles, o SoA também paga mais metadados por duplicar mapas em cada snapshot, por isso a vantagem cai. Ainda assim, neste ensaio, o custo de copiar somente o canal alterado continuou menor que destacar cor e altura juntos.

Os tempos são medianas de sete execuções do modelo sintético. Não devem ser tratados como previsão do tempo de undo/redo do Aladyn: faltam o objeto de layer real, árvore de grupos, metadados, múltiplas tiles sujas, concorrência e pressão de memória do aplicativo.

## 7. Leitura de CPU: varredura de vizinhança

O percurso lê altura central, esquerda, direita, acima e abaixo, além de alpha. É uma carga de leitura simples que aproxima uma etapa local de avaliação de superfície; não calcula o compositor completo, iluminação física, máscaras, blending ou saída GPU.

| Tiles | Formato | SoA mediana | AoS mediana | AoS / SoA |
|---:|---|---:|---:|---:|
| 64 | f16 escalar | 6,145 ms | 6,705 ms | 1,091× |
| 64 | f32 | 1,376 ms | 1,466 ms | 1,065× |
| 256 | f16 escalar | 24,654 ms | 26,668 ms | 1,082× |
| 256 | f32 | 5,521 ms | 6,423 ms | 1,163× |

O SoA venceu o AoS nesta varredura específica por aproximadamente 6–16%. A decodificação escalar f16 foi aproximadamente 4,3–4,6 vezes mais lenta que a leitura f32 no mesmo harness. Este custo pode mudar substancialmente com uma implementação vetorizada ou hardware apropriado, ainda não avaliada.

O benchmark não mediu escrita de dab, atualização esparsa, tiles sujas, cache frio, multi-thread ou GPU. Portanto, não há evidência suficiente para declarar SoA universalmente mais rápido.

## 8. Conclusões suportadas pelos dados

1. **f16 é uma opção de economia relevante de memória**, mas a decisão depende da unidade, faixa física, acumulação entre strokes, tolerância visual e custo de conversão. O erro para o perfil atual até 1,4 é pequeno em valor absoluto neste teste; a deriva no ensaio aditivo mostra que isso não basta para aprovar f16 em qualquer algoritmo.
2. **Um sidecar de altura com COW independente é promissor para edição**, pois uma escrita de altura não precisa destacar o tile RGBA. O benefício é mais expressivo quando poucas tiles mudam entre snapshots.
3. **AoS não economizou memória materialmente no documento base** e fez o detach copiar os canais que não mudaram. Pode continuar sendo útil para outras cargas de leitura, mas este ensaio não mostrou vantagem na varredura medida.
4. **Tiles grandes inline em HashMap têm custo de capacidade elevado.** O armazenamento indireto reduz muito o heap solicitado; o custo de cache e acesso precisa ser medido antes de escolher Box, Vec ou Arc.
5. **Nenhuma representação está aprovada para produção.** O benchmark compara estruturas, não prova equivalência visual ou comportamento correto no ciclo de vida do documento.

## 9. Lacunas antes de escolher a arquitetura

Próximas evidências necessárias:

- medir strokes reais do renderer de óleo em cenas pequenas, médias e grandes, com distribuição de tiles e regiões sujas representativas;
- comparar escrita localizada, leitura completa, vizinhança, recomposição e leitura mista cor+altura;
- repetir a comparação f16 com conversão vetorizada/hardware, sem misturar o resultado com o codec escalar desta referência;
- definir se o volume é máximo, soma, deposição limitada, transporte ou outro contrato entre pinceladas, e testar centenas/milhares de atualizações;
- definir o comportamento de smudge, blur, borracha, aquarela, lápis, clipping, máscaras, opacity, alpha lock e grupos sobre a altura;
- medir serialização/deserialização, tamanho do .lumen, pico de memória, migração de documentos antigos e recuperação após payload inválido;
- medir undo/redo, cancelamento, merge/flatten e reabertura com o modelo real de documento;
- comparar hashes e diffs de cor e altura em trajetórias determinísticas, diferentes taxas de eventos, pressão e simetria.

**Decisão desta etapa:** manter o estado arquitetural em aberto. O caminho de investigação mais promissor é um canal sidecar com backing e COW próprios; f16 continua candidato condicionado a uma política de acumulação e a um benchmark de conversão otimizada. Não conectar nenhuma dessas estruturas ao caminho de pintura ainda.

## 10. Validação

- cargo fmt --manifest-path crates/aladyn-engine/Cargo.toml -- --check: passou.
- cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_representation_benchmark: passou; codec e matriz de benchmark concluídos.
- cargo test --manifest-path crates/aladyn-engine/Cargo.toml: 99 + 32 + 3 testes passaram.
- cargo test --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling: 100 + 32 + 3 testes passaram.
- git diff --check: passou.
- Nenhuma dependência foi adicionada.
- Nenhum arquivo do caminho de pintura, layer, history, compositor ou IO foi alterado.
