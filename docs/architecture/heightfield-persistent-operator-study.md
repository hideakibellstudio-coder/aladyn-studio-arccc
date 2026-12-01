# Estudo de operadores para Heightfield persistente

**Data:** 2026-12-01
**Branch:** feature/tauri-only-runtime
**Baseline:** 1cbf72a — benchmark do Heightfield com strokes reais
**Harness:** crates/aladyn-engine/examples/heightfield_persistent_operator_study.rs
**Escopo:** pesquisa numérica isolada; nenhuma regra foi integrada ao renderer, layer, histórico, compositor ou documento.

## 1. Pergunta desta etapa

O renderer de óleo atual combina coverage por max durante uma única sessão. Essa regra evita que dabs sobrepostos multipliquem a altura dentro do mesmo stroke, mas não define como strokes independentes constroem uma superfície persistente.

Este estudo compara:

1. fusão idempotente por máximo;
2. soma linear sem limite;
3. soma com teto normalizado em 1;
4. união probabilística saturante;
5. armazenamento em profundidade óptica, convertendo a cobertura de entrada antes de acumular.

Também testa dois operadores de redistribuição — splatting bilinear e difusão — e uma operação subtrativa de borracha.

## 2. Carga real do renderer

O harness usa BrushEngine, OilSweptStrokeRenderer e StrokeInkLedger do próprio Aladyn. Cada saída é expandida para um campo denso de 1024 × 768 pixels antes dos operadores serem aplicados.

Foram renderizadas dez cargas independentes: cinco trajetórias (horizontal, vertical, broad_curve, tight_turns, top_edge) com pincéis de 42 e 84 px. O input foi amostrado a 60 Hz. A pressão e a inclinação variam deterministicamente ao longo da trajetória. Cada workload foi renderizado repetidamente e validado por hash f32.

Cargas principais usadas nos operadores:

| Stroke real | Pixels ativos | Massa integral ΣH | Pico |
|---|---:|---:|---:|
| Horizontal 42 px | 20.565 | 8.537,124 | 0,706762 |
| Vertical 42 px | 14.617 | 6.053,626 | 0,695420 |
| Curva ampla 42 px | 39.766 | 16.505,305 | 0,720031 |
| Curvas fechadas 42 px | 97.015 | 40.303,180 | 0,727824 |
| Borda superior 84 px | 37.585 | 16.393,524 | 0,710345 |

Referência usada para repetição: horizontal 42 px, 20.565 pixels ativos (2,615% do canvas), altura média ativa 0,41513, p95 0,67603, p99 0,69330 e gradiente RMS 0,014636.

## 3. Operadores de deposição

### 3.1 Definições testadas

Para altura normalizada H e nova cobertura D:

- Max union: H' = max(H, D)
- Additive unbounded: H' = H + D
- Additive cap one: H' = min(H + D, 1)
- Probabilistic union: H' = H + D - H·D = 1 - (1-H)(1-D)
- Optical-depth encoded: converte a entrada para τD = -ln(1-D), soma profundidades e reconstrói H = 1-exp(-τ)

Foram aplicadas 1, 2, 5, 10, 25 e 50 pinceladas independentes com a mesma máscara espacial. A força de deposição foi variada em 0,25, 0,50 e 1,00. A força é um fator experimental; não é uma unidade física de tinta.

### 3.2 Resultado com força 1,00

| Operador | Strokes | Massa ΣH | Pico | Pixels ativos saturados (H ≥ 0,99) |
|---|---:|---:|---:|---:|
| Max | 1 | 8.537,124 | 0,706762 | 0% |
| Max | 50 | 8.537,124 | 0,706762 | 0% |
| Additive | 1 | 8.537,124 | 0,706762 | 0% |
| Additive | 2 | 17.074,249 | 1,413524 | 39,19% |
| Additive | 10 | 85.371,245 | 7,067618 | 93,34% |
| Additive | 50 | 426.856,222 | 35,338089 | 98,05% |
| Additive cap 1 | 2 | 15.688,679 | 1,000000 | 39,19% |
| Additive cap 1 | 10 | 19.813,470 | 1,000000 | 93,34% |
| Additive cap 1 | 50 | 20.339,903 | 1,000000 | 98,05% |
| Probabilistic union | 2 | 12.867,629 | 0,914011 | 0% |
| Probabilistic union | 5 | 17.474,768 | 0,997832 | 14,79% |
| Probabilistic union | 10 | 19.122,406 | 0,999995 | 64,58% |
| Probabilistic union | 50 | 20.207,986 | 1,000000 | 94,18% |

A regra max é idempotente: repetir o mesmo stroke não acrescenta volume. Isso é coerente com a fusão de dabs dentro da sessão atual, mas não produz acúmulo entre strokes independentes.

A soma ilimitada preserva crescimento linear do integral, mas o valor deixa rapidamente o intervalo [0,1]. Se o campo for usado diretamente para iluminação ou normalização de relevo, essa representação exige uma unidade física/calibração diferente, e não apenas um teto arbitrário.

A soma limitada atinge o teto em pixels de alta cobertura já na segunda aplicação. Em 10 strokes, 93,34% dos pixels que receberam tinta estão saturados. O teto evita valores fora de faixa, mas destrói a resolução de diferenças de altura nos pontos que atingem 1.

A união probabilística aumenta a cobertura com uma curva suave, mas ainda satura em repetição prolongada. Com força 1,00, quase 65% dos pixels ativos já estão acima de 0,99 após dez strokes.

Com força 0,25, 50 strokes ainda levam 67,00% dos pixels ativos da união probabilística acima de 0,99. A redução da força apenas retarda a saturação; não resolve o problema para um histórico de pintura muito longo.

### 3.3 Profundidade óptica não é uma nova regra de fusão

A conversão correta é:

τ = -ln(1-H)
τ' = τ + (-ln(1-D))
H' = 1-exp(-τ')

Algebricamente, isso equivale a:

H' = 1-(1-H)(1-D)

Portanto, armazenamento em profundidade óptica e união probabilística produzem o mesmo campo normalizado. A diferença é a representação intermediária e o custo das conversões, não o resultado físico.

Na execução release validada, a união probabilística levou 9,557 ms para 50 aplicações; a rota óptica explícita, incluindo ln_1p por depósito e reconstrução para altura, levou 110,147 ms nesse harness escalar. Isso é um custo deste protótipo e implementação, não uma afirmação sobre LUT, SIMD, GPU ou uma implementação de produção. A forma explícita pode ser útil para uma representação em profundidade, mas não deve ser tratada como uma regra de acumulação diferente.

## 4. Fusão de strokes diferentes e invariantes

A fusão foi testada entre strokes reais horizontal, vertical e curva ampla. A sobreposição espacial observada foi:

| Par | Pixels com altura ativa em ambos |
|---|---:|
| Horizontal × vertical | 537 |
| Horizontal × curva ampla | 2.288 |
| Vertical × curva ampla | 495 |

As quatro regras de fusão testadas — máximo, soma, soma limitada e união probabilística — foram comutativas e associativas para valores não negativos, dentro da tolerância f32 adotada. A formulação óptica convertida também passou as propriedades; sua diferença máxima para a união probabilística ficou dentro da precisão de ponto flutuante.

Diferença ao aplicar duas vezes o mesmo stroke sobre si:

| Operador | Diferença máxima em relação ao stroke único |
|---|---:|
| Max union | 0 |
| Additive unbounded | 0,706761777 |
| Additive cap 1 | 0,499984801 |
| Probabilistic union | 0,250000030 |
| Optical-depth encoded | 0,250000030 |

A idempotência exclusiva do máximo é uma propriedade importante para distinguir o problema de sobreposição de dabs dentro do stroke do problema de construção de altura entre strokes independentes.

**Limite semântico:** comutatividade e associatividade matemáticas não provam que uma regra represente tinta a óleo. Elas apenas tornam replay, ordem de histórico e composição determinísticos. A regra fisicamente correta depende da unidade de altura, da quantidade de material transferida e das interações entre materiais.

## 5. Redistribuição: advecção, difusão e remoção

### 5.1 Splatting bilinear (sondagem de smudge)

O protótipo desloca o campo por um vetor subpixel e distribui cada pixel de origem entre quatro vizinhos por bilinear forward splatting. Foram incluídas duas políticas de fronteira:

- clip_outside_canvas: descarta a fração que sai do documento;
- clamp_to_edge: redireciona a fração fora do canvas para o pixel de borda.

**Medição executada:** foi usado o campo top_edge de 84 px com deslocamento global dx = -100,25 px e dy = 0,375 px, suficiente para cruzar a borda esquerda. Com clip_outside_canvas, a massa caiu 2,618889%, o pico remanescente foi 0,690688 e o gradiente RMS foi 0,013039. Com clamp_to_edge, a massa integral foi preservada (delta abaixo da precisão exibida), mas o pico chegou a 22,619850 e o gradiente RMS a 0,047772. O clamp concentra contribuições deslocadas no pixel de borda e cria um pico artificial; preservar o integral, por si só, não torna essa política válida para altura. O clipping descarta explicitamente o material que sai do documento, portanto sua adequação depende de a borda representar uma fronteira aberta ou uma superfície física fechada. Nenhuma política foi aprovada para produção: este harness ainda é advecção global simplificada, não smudge localizado.

O splatting aqui é uma sondagem de advecção global simplificada, não uma implementação do smudge real do Aladyn. Ainda faltam campo de velocidade localizado, pickup no ponto de contato, mistura com o material de destino e restrição à região afetada pelo gesto.

### 5.2 Difusão (blur de superfície)

A carga de borda superior foi usada para comparar um kernel separável 1D [0,25; 0,50; 0,25] aplicado em x e y, com extensão zero ou fronteira refletiva/no-flux.

| Fronteira | Passes | Variação do integral | Pico | RMS do gradiente |
|---|---:|---:|---:|---:|
| Zero extension | 1 | -0,434289% | 0,670259 | 0,010803 |
| Zero extension | 5 | -1,450267% | 0,614146 | 0,006750 |
| Zero extension | 20 | -3,597800% | 0,596260 | 0,006626 |
| Reflect / no-flux | 1 | 0,000000% | 0,670259 | 0,010839 |
| Reflect / no-flux | 5 | 0,000000% | 0,614146 | 0,005833 |
| Reflect / no-flux | 20 | 0,000000% | 0,596260 | 0,005052 |

A difusão reduz picos e gradientes. A extensão zero perde volume quando há relevo junto à fronteira. A fronteira no-flux preservou o integral nas iterações testadas.

Isso é evidência para tratar blur de altura como redistribuição conservativa quando a intenção do material é suavizar sem remover tinta. A máscara da seleção e a fronteira efetiva da área de operação ainda precisam fazer parte do contrato.

### 5.3 Borracha

Uma faixa vertical de 41 pixels removeu 4,642336% do integral da superfície da carga de borda, como esperado de uma operação subtrativa. A altura de pico remanescente não mudou porque a faixa não continha o máximo global.

Isso sugere separar semanticamente erase (redução deliberada de volume) de smudge e blur (redistribuição), mesmo que os três modifiquem o campo de altura.

## 6. Evidências e limites

### Evidências suportadas

1. max é adequado como controle de sobreposição durante a sessão, mas não acumula aplicações independentes do mesmo stroke.
2. Soma ilimitada conserva crescimento do integral, porém exige unidades/escala de espessura para não tornar o campo arbitrariamente grande.
3. Soma limitada satura rapidamente e perde informação de relevo.
4. União probabilística é comutativa, associativa, monotônica e limitada; contudo, satura em repetição prolongada.
5. Profundidade óptica corretamente convertida é matematicamente equivalente à união probabilística, com custo adicional de conversão neste protótipo.
6. Difusão com fronteira no-flux reduz picos e gradientes preservando o integral.
7. Borracha é uma operação subtrativa, não uma operação de redistribuição.
8. No splatting global testado, clip_outside_canvas perde 2,618889% da massa; clamp_to_edge preserva o integral, mas gera um pico artificial de 22,619850. Portanto, clamp não é uma política aceitável de redistribuição de altura sem um tratamento físico específico da fronteira.

### O que continua sem decisão

- unidade física ou escala de espessura;
- se a altura armazena espessura real, ocupação de superfície, densidade óptica ou um parâmetro de renderização;
- regra de saturação e comportamento em áreas muito pintadas;
- como materiais de densidade diferente depositam ou removem volume;
- smudge localizado com pickup e transporte, e não apenas translação global;
- blur condicionado à seleção, máscara e limites da camada;
- operações de altura em merge, flatten, clipping, opacity e grupos;
- persistência, undo/redo, save/reopen e migração.

## 7. Próxima prova arquitetural

Não integrar nenhum operador ainda.

A próxima etapa deve estabelecer uma representação dimensional para espessura e uma regra de transferência por material. Depois, construir um SurfaceStore descartável com campos separados de cor e altura e contratos explícitos para:

- deposit(delta_volume, material_parameters);
- fuse(surface_a, surface_b);
- redistribute(source, velocity_or_kernel, boundary_policy);
- remove(mask, amount).

A validação deve cobrir strokes sobrepostos, cruzamentos, camadas diferentes, histórico, undo/redo, seleção, fronteiras de tile e canvas, além de relighting por direção de luz. A escolha entre f16 e f32 deve ser revisitada com os valores e gradientes desse modelo físico, e não somente com a cobertura normalizada atual.

**Nenhuma regra foi escolhida para produção nesta etapa.**

## 8. Validação da execução

- cargo fmt --manifest-path crates/aladyn-engine/Cargo.toml -- --check: passou na etapa de implementação; o documento atualizado não altera código Rust.
- cargo check --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_persistent_operator_study: passou.
- Em 2026-12-01, o executável release foi iniciado diretamente e terminou com exit code 0 em 5,59 s. As dez cargas reais, a matriz de deposição, a fusão, a redistribuição, a difusão e a borracha completaram.
- As verificações de comutatividade e associatividade passaram para as formulações válidas. A equivalência entre profundidade óptica e união probabilística teve delta máximo de 0,000000119 em f32.
- O splatting com dx = -100,25 px e dy = 0,375 px cruzou efetivamente a borda: clip_outside_canvas perdeu 2,618889% da massa; clamp_to_edge preservou a massa, mas alcançou pico 22,619850. O resultado agora está medido, substituindo a pendência da execução anterior.
- A difusão no-flux preservou o integral nas 1, 5 e 20 iterações; a borracha removeu 4,642336% da massa na faixa de 41 px.
- Na primeira tentativa, o Controle de Aplicativo do Windows havia bloqueado o binário (eventos Code Integrity 3077/3033, OS error 4551). Após a alteração de configuração feita pelo usuário, a mesma versão do executável rodou sem bloqueio. Nenhuma política foi contornada por automação.
- Nenhuma dependência foi adicionada e nenhum caminho de produção foi alterado.
