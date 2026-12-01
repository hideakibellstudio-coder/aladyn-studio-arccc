# Benchmark de Heightfield com strokes reais de óleo

**Data:** 2026-12-01
**Baseline:** 16193d7 — bench(architecture): compare heightfield storage layouts
**Branch:** feature/tauri-only-runtime
**Ambiente:** Windows; Intel Core i5-11400 (6 núcleos / 12 threads); rustc 1.100.0; cargo 1.100.0
**Natureza:** benchmark do renderer real e estruturas candidatas isoladas; nenhuma integração com documento ou caminho de pintura em produção.

## 1. Objetivo e implementação

A etapa anterior comparou representações com dados sintéticos. Esta bateria usa o próprio OilSweptStrokeRenderer, BrushEngine e StrokeInkLedger do Aladyn para produzir a referência de altura e cor.

Harness:

crates/aladyn-engine/examples/heightfield_oil_workload_benchmark.rs

O benchmark não injeta Heightfield na layer. Ele executa uma pincelada real, lê o coverage f32 transitório do ledger e a tile RGBA produzida pelo renderer; só então cria as estruturas candidatas para medir memória, precisão, COW e leitura.

Foram comparados:

- sidecar/SoA: mapa de tiles RGBA separado do mapa de tiles de altura;
- AoS: cada pixel armazena RGBA8 e altura juntos;
- altura f16 binary16 (armazenada como u16) e f32;
- retenção de 50 snapshots COW, alterando somente altura;
- leitura de vizinhança central para estimar o custo de acessar superfície e alpha;
- erro de quantização da altura e do gradiente central da superfície.

**Nenhuma estrutura de produção foi conectada ao documento, layer, histórico, compositor ou formato .lumen.** Não houve modificação em oil.rs, swept_oil.rs, ledger.rs, layer/mod.rs, history/mod.rs ou IO.

## 2. Matriz real de strokes

Canvas de 1024 × 768 pixels; tiles de 128 × 128; preset flat-oil-impasto.

| Dimensão | Cenários |
|---|---|
| Trajetórias | reta, curva ampla, curvas fechadas |
| Diâmetro do pincel | 18, 42 e 84 px |
| Frequência de entrada | 60 e 120 Hz |
| Total | 18 combinações |

As três trajetórias usam tabelas de comprimento de arco determinísticas. Todas as sequências mantêm o endpoint final exato. A pressão e a inclinação variam deterministicamente ao longo da distância. O preset usa impasto_depth=0.65, bristle_grooves=0.55, viscosity=0.75, texture_strength=0.65, wet_mix=0.35 e paint_depletion=0.

### Repetibilidade

Cada cena executa uma renderização de aquecimento e cinco renderizações medidas. O hash FNV-1a de todos os bytes RGBA e de todos os valores f32 brutos do Heightfield é comparado entre as cinco repetições e com a referência. **Os 18 cenários passaram na igualdade bit a bit.**

A mediana de renderização observada variou aproximadamente de 3,9 ms a 86,1 ms, dependendo da geometria, diâmetro e frequência. Isso mede somente o renderer Rust e a geração de dados deste harness, não o tempo completo de interação com UI, bridge, apresentação GPU ou sincronização do dispositivo de entrada.

## 3. Ocupação real do ledger e relação com a cor

| Métrica | Mínimo observado | Máximo observado |
|---|---:|---:|
| Tiles com ledger | 16 | 44 |
| Pixels com altura ativa (coverage > 0,002) | 8.917 | 193.696 |
| Densidade de pixels ativos nas tiles alocadas | 3,40% | 26,87% |
| Altura média entre pixels ativos | 0,4065 | 0,4156 |
| Percentil 95 da altura ativa | 0,6672 | 0,6815 |
| Pico de altura | 0,7068 | 0,7304 |

A ocupação variou com o tamanho do pincel e o percurso: tiles alocadas não significam tiles densamente preenchidas. A densidade esparsa torna relevante manter tiles de altura independentes, com política clara para tiles sem relevo e para remoção de tiles vazias.

Em todas as 18 cenas:

- pixels com coverage > 0,002 e alpha zero: **0**;
- pixels com alpha visível e coverage <= 0,002: **0**.

Essa equivalência é uma propriedade observada do renderer e do conjunto de parâmetros testado. Não define um contrato universal para outros materiais, camadas, máscaras, opacidade, clipping ou alturas físicas futuras.

## 4. Precisão f16 na altura efetivamente produzida

Comparando cada valor de coverage f32 do renderer real com o valor quantizado para binary16 e reconstruído para f32:

| Métrica | Faixa entre as 18 cenas |
|---|---:|
| Erro absoluto máximo por cena | 0,000244081–0,000244141 |
| Erro absoluto médio | 0,000002569–0,000020411 |
| Erro RMS | 0,000018235–0,000051251 |
| Erro máximo / maior altura da cena | 0,033427%–0,034535% |

O intervalo atual de altura é favorável à representação f16 neste perfil. Isso não aprova f16 para um volume persistente com valores acumulados entre múltiplas pinceladas: o modelo de deposição, a faixa/unidade física e a política de compactação ainda não existem.

### 4.1 Sensibilidade do gradiente

A altura é usada para derivar inclinações; portanto, erro de valor por pixel não é a única medida relevante. O harness calcula diferenças centrais em x e y, com vizinhos dentro da mesma tile, para f32 e para f16 reconstruído. O erro reportado é a magnitude do vetor de diferença entre os dois gradientes:

| Métrica | Faixa entre as cenas |
|---|---:|
| Erro máximo do vetor de gradiente | 0,000289685–0,000325364 |
| Erro médio do vetor de gradiente | 0,000002144–0,000022012 |
| Erro RMS do vetor de gradiente | 0,000014900–0,000051273 |

Os maiores valores continuam pequenos em relação às inclinações de referência observadas nestas cenas. Isso é uma evidência positiva para testar f16 numa representação de relevo semelhante à atual, mas ainda não mede erro angular de normal, iluminação especular, difusa, aliasing de relevo ou diferença visual após relighting.

**Limite importante:** a leitura de vizinhos do gradiente foi feita somente no interior de cada tile. Gradientes que atravessam fronteiras entre tiles ainda precisam de um teste específico com vizinhos corretos entre tiles, incluindo tiles ausentes e bordas do documento.

## 5. Memória das estruturas candidatas sobre strokes reais

Os números são bytes solicitados ao allocator para construir as estruturas candidatas, com a cor RGBA e a altura observada no renderer real. Não são RSS, memória residente nem memória GPU.

| Tiles | Sidecar f16 | AoS RGBA8+f16 | Sidecar f32 | AoS RGBA8+f32 |
|---:|---:|---:|---:|---:|
| 16 | 1.538,34 KiB | 1.537,17 KiB | 2.050,34 KiB | 2.049,17 KiB |
| 20 | 1.922,66 KiB | 1.921,33 KiB | 2.562,66 KiB | 2.561,33 KiB |
| 21 | 2.018,73 KiB | 2.017,37 KiB | 2.690,73 KiB | 2.689,37 KiB |
| 22 | 2.114,81 KiB | 2.113,41 KiB | 2.818,81 KiB | 2.817,41 KiB |
| 29 | 2.788,42 KiB | 2.786,21 KiB | 3.716,42 KiB | 3.714,21 KiB |
| 42 | 4.037,44 KiB | 4.034,72 KiB | 5.381,44 KiB | 5.378,72 KiB |
| 43 | 4.133,52 KiB | 4.130,76 KiB | 5.509,52 KiB | 5.506,76 KiB |
| 44 | 4.229,59 KiB | 4.226,80 KiB | 5.637,59 KiB | 5.634,80 KiB |

No documento base, sidecar e AoS custam praticamente o mesmo. O sidecar mantém dois mapas e paga um pequeno overhead adicional; o AoS mantém um único mapa. A diferença dominante vem da precisão: f16 usa metade do payload de altura do f32 (32 KiB contra 64 KiB por tile).

Portanto, **a justificativa do sidecar não é reduzir materialmente a memória do documento sem histórico**. Seu valor aparece quando a altura muda independentemente da cor e o sistema precisa reter versões.

## 6. Histórico COW: alterar altura sem copiar RGBA

A simulação cria a estrutura a partir das tiles reais, retém 50 snapshots e, em cada versão, altera um pixel de altura em cada tile ativa. O benchmark inclui dois aquecimentos e nove medições para tempo. A memória reportada é a retenção adicional durante snapshots/detach, excluindo o armazenamento candidato inicial.

| Tiles | Sidecar f16 | AoS f16 | Sidecar f32 | AoS f32 |
|---:|---:|---:|---:|---:|
| 16 | 25.690 KiB | 76.860 KiB | 51.290 KiB | 102.460 KiB |
| 20 | 32.098 KiB | 96.068 KiB | 64.098 KiB | 128.068 KiB |
| 21 | 33.700 KiB | 100.870 KiB | 67.300 KiB | 134.470 KiB |
| 22 | 35.302 KiB | 105.672 KiB | 70.502 KiB | 140.872 KiB |
| 29 | 46.569 KiB | 139.312 KiB | 92.969 KiB | 185.712 KiB |
| 42 | 67.394 KiB | 201.738 KiB | 134.594 KiB | 268.938 KiB |
| 43 | 68.996 KiB | 206.540 KiB | 137.796 KiB | 275.340 KiB |
| 44 | 70.598 KiB | 211.342 KiB | 140.998 KiB | 281.742 KiB |

A redução de retenção observada foi de aproximadamente:

- **66,6% para f16**: o detach do sidecar copia a altura de 2 bytes/pixel, em vez de copiar RGBA8 + altura (6 bytes/pixel);
- **50% para f32**: o detach copia a altura de 4 bytes/pixel, em vez do combinado RGBA8 + altura (8 bytes/pixel).

Esse é o resultado mais forte desta bateria. Ele mostra uma vantagem estrutural real do COW independente quando a edição é restrita à altura. O benefício diminui ou pode mudar quando operações alteram cor e altura juntas, ou quando o custo de manter dois mapas por snapshot passa a dominar.

Os tempos medidos também favoreceram o sidecar nos casos maiores, mas são sensíveis ao allocator, cache e pressão de memória da máquina. Como exemplo, no cenário de 44 tiles, a mediana observada ficou na ordem de 5–6 ms para sidecar f16 e 40–41 ms para AoS f16; para f32, aproximadamente 17–18 ms e 53–55 ms. Esses tempos pertencem ao modelo sintético de snapshots sobre tiles reais; não são latências medidas do HistoryEngine completo.

## 7. Leitura de CPU: resultado não universal

A leitura percorre altura central, vizinhos esquerda/direita/acima/abaixo e alpha. Foram feitas uma leitura de aquecimento e nove medições por formato/layout.

Na maioria dos cenários, SoA/sidecar foi ligeiramente mais rápido; houve casos próximos de empate e variação entre execuções. A diferença variou com a quantidade de tiles e o perfil. O resultado não demonstra uma vitória universal de qualquer layout.

A leitura f16 converte binary16 para f32 em software escalar. Não usa SIMD/F16C, shader ou GPU. O custo observado é um limite de referência para este codec, não a estimativa de uma implementação otimizada de produção. Também não mede o caminho completo de iluminação, recomposição, leitura mista de materiais ou escrita de dab.

**Conclusão de CPU:** não escolher a representação apenas por esta varredura. A vantagem mais clara do sidecar, até aqui, é a retenção COW quando só a altura muda.

## 8. Conclusões sustentadas e decisões ainda abertas

### Evidências positivas

1. O renderer de óleo produz uma altura transitória consistente com o alpha visível nas 18 cenas testadas.
2. A quantização f16 introduziu erros absolutos pequenos na faixa de altura atual, tanto no valor quanto no gradiente central medido.
3. O sidecar evita copiar RGBA quando apenas altura muda. Com 50 snapshots, a retenção caiu cerca de dois terços em f16 e metade em f32, comparada ao AoS.
4. A memória base de SoA e AoS foi praticamente igual; o ganho de sidecar vem do ciclo de edição/histórico, não do primeiro armazenamento.
5. As leituras de CPU ficaram próximas e não apontam um vencedor universal.

### O que não está decidido

- **Unidade física:** a altura atual é um sinal normalizado de renderer; não está definida como espessura física, micrômetros, depósito por stroke ou relevo consolidado.
- **Acumulação:** max protege sobreposições na mesma sessão; não define a combinação física entre pinceladas sucessivas. Soma, limite, compactação, fusão e redistribuição ainda exigem contrato e benchmark.
- **Materiais:** comportamento de smudge, blur, borracha, aquarela, lápis, tinta e inker sobre uma superfície persistente ainda não foi definido.
- **Composição:** blend modes, opacity, clipping, alpha-lock, seleção, máscaras, grupos, merge e flatten precisam de semântica explícita para altura.
- **Ciclo de vida:** undo/redo real, cancelamento, duplicação de layer, serialização, reabertura, migração do formato e recuperação ainda não foram testados com Heightfield.
- **Qualidade de superfície:** faltam erro de normal/iluminação, costuras entre tiles, filtros/LOD e inspeção visual comparativa.
- **Otimização de precisão:** falta comparar f16 escalar com conversão SIMD/F16C e caminho de shader/GPU, sem misturar essas medições.

### Direção de investigação

A evidência atual sustenta manter **sidecar com backing/COW independente** como candidato prioritário para a próxima prova arquitetural. f16 também deve permanecer candidato, agora com validação contra a saída do renderer real, mas condicionado a uma política de acumulação persistente e teste de iluminação/normal.

Isto **não é aprovação para produção**. O próximo passo correto é definir as semânticas físicas e de edição, depois testar um protótipo descartável de surface store com os ciclos de vida e operações reais, sem migrar ainda o documento principal.

## 9. Limites da bateria

- O allocator mede bytes de heap solicitados; não mede RSS, fragmentação, memória de GPU ou stack.
- O COW modela snapshots de mapas Arc e escrita de altura; não mede o LayerStackSnapshot completo nem a árvore real de camadas.
- A leitura de gradiente não cruza limites de tile.
- O benchmark não persiste Heightfield, não serializa documentos, não compõe layers e não realiza relighting visual comparativo.
- O dataset contém 18 strokes determinísticos de um preset de óleo, não uma amostra de todos os materiais ou de todos os padrões de uso.

## 10. Validação

- cargo fmt --manifest-path crates/aladyn-engine/Cargo.toml -- --check: passou.
- cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_workload_benchmark: passou em 18 cenários; hashes RGBA+altura estáveis entre repetições; codec binary16 exaustivo passou.
- cargo test --manifest-path crates/aladyn-engine/Cargo.toml: 99 + 32 + 3 testes passaram.
- cargo test --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling: 100 + 32 + 3 testes passaram.
- Nenhuma dependência foi adicionada.
- Nenhum caminho de pintura, layer, history, compositor ou IO foi alterado.
