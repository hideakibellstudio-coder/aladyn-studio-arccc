# Estudo dimensional do Heightfield persistente

**Data:** 2026-12-01
**Branch:** feature/tauri-only-runtime
**Baseline:** 32ac423 — operadores persistentes e políticas de fronteira validados
**Harness:** crates/aladyn-engine/examples/heightfield_dimensional_precision_study.rs
**Escopo:** estudo de unidade, escala de documento e precisão numérica; nenhuma alteração no renderer, layers, histórico, compositor ou formato .lumen.

## 1. Pergunta desta etapa

O Heightfield atual do óleo é um sinal normalizado de relevo, não uma espessura. Antes de persistir o campo, precisamos responder:

1. qual grandeza o campo representa;
2. como converter pixels do documento para coordenadas físicas;
3. qual precisão mantém depósitos pequenos após várias camadas;
4. onde esse estado pertence na arquitetura existente.

A hipótese avaliada é representar a espessura local do filme de tinta em micrômetros (µm), independente de cor, opacidade, cobertura óptica e iluminação.

## 2. Referências técnicas

### 2.1 Modelos digitais de tinta

**IMPaSTo (Baxter, Wendt e Lin, 2004)** separa simulação física e aparência óptica. O modelo trabalha com uma camada úmida ativa e camadas secas persistentes, representadas por Heightfields. A advecção é conservativa e os pigmentos são representados separadamente da cor RGB final. Isso é evidência de que volume/altura e pigmento não devem ser reduzidos a um único canal de cor ou opacidade.

**Real-Time Oil Painting on Mobile Hardware (Stuyck et al., 2016)** usa uma representação 2.5D. Cada célula mantém volume de fluido e camadas de pigmento; a altura do fluido e a altura acumulada do papel/tinta seca são grandezas distintas. Os autores abrem mão de overhangs e dobras 3D para preservar resolução lateral e execução em tempo real. A escolha reforça o uso de um campo de espessura, mas não autoriza chamar coverage normalizada de volume físico.

### 2.2 Escalas observadas em tinta a óleo

O estudo de Pozo-Antonio et al. (2022) mediu amostras de pintura a óleo com espessuras totais entre 59 e 504 µm para as combinações de pigmento e número de camadas examinadas. Outro estudo de tintas históricas reporta camadas pictóricas antigas tão finas quanto 5–50 µm e impastos modernos com espessuras de alguns milímetros.

Esses dados não definem uma espessura universal. Composição, pigmento, aglutinante, técnica e período alteram bastante a faixa. Eles servem para construir um envelope de teste, não para fixar quanto um pincel digital deve depositar.

## 3. Evidência já presente no Aladyn

### 3.1 Escala física do documento

O motor já recebe DPI em CreateDocumentSpec. EngineDocumentContext usa 300 DPI como padrão e limita a faixa a 72–1200 DPI. O valor é serializado no pacote .lumen e restaurado ao abrir o documento.

Assumindo pixels quadrados, a distância física por pixel é:

`pixel_pitch_um = 25.400 / dpi`

O DPI, portanto, já fornece uma conversão física determinística. O que ainda não existe é a passagem dessa escala para os materiais e para a construção de normais.

### 3.2 O relevo atual não é dimensional

- oil.rs gera `dab_height` a partir de uma cúpula normalizada, grooves, impasto_depth, falloff e paint_load.
- swept_oil.rs usa uma forma equivalente para gerar height e calcula slopes analíticos no espaço de pixels.
- A altura da sessão combina por máximo; isso é um controle de sobreposição de dabs, não conservação de volume entre strokes independentes.
- MaterialRenderContext não recebe DPI.
- StrokeInkLedger é temporário por stroke, inclui base RGBA, coverage e shade, e também é usado por materiais como Marker, Pencil e Watercolor. Não é um armazenamento de superfície persistente específico de óleo.
- RasterLayerNode mantém uma SparseTileGrid de cor. O pacote .lumen 1.1.0 serializa os tiles como base64 RGBA; não há payload de altura.

Conclusão local: a variável chamada height/coverage no renderer atual não pode ser reinterpretada diretamente como micrômetros. Falta uma calibração entre a forma visual atual e uma quantidade de material transferida.

## 4. Grandeza proposta para o contrato

### 4.1 Definição

A hipótese arquitetural recomendada para o próximo protótipo é:

`paint_thickness_um(x, y)`

Representa a espessura geométrica local do filme de tinta associado a uma superfície/camada raster, medida em micrômetros. O zero significa ausência de filme; valores positivos representam material acima do substrato.

O campo não representa:
- alpha ou opacidade do pixel;
- pigment concentration;
- cor ou reflectância;
- intensidade especular;
- o parâmetro artístico impasto_depth;
- o volume total por si só.

A altura local é espessura. O volume associado a uma célula é derivado dela:

`cell_volume_um3 = thickness_um * pixel_pitch_um * pixel_pitch_um`

Em uma grade uniforme e DPI constante, conservar a soma das espessuras equivale a conservar volume. Ao reamostrar ou alterar a resolução física, a área da célula precisa participar da conversão.

### 4.2 Separação de estados

O campo de espessura deve ser independente do RGBA. A cor visível continua no grid existente; a espessura descreve a geometria do material. Pigmento, concentração, wetness e mobilidade são estados distintos caso o modelo futuro precise deles.

A superfície base do papel também não deve ser confundida com tinta depositada. Uma representação futura poderá compor relevo do substrato e espessuras de camadas, mas a semântica de grupos, clipping, opacity, alpha-lock e merge precisa ser definida antes de compor esses campos.

### 4.3 Local de armazenamento candidato

A direção é um sidecar de superfície ligado à camada raster, com backing independente e COW próprio. Isso preserva a relação de identidade e ordenação com a camada sem acoplar altura ao payload RGBA.

Não reutilizar StrokeInkLedger: ele é por stroke e compartilhado entre materiais com semânticas diferentes. O ledger pode continuar a resolver sobreposição temporária durante uma sessão; ao confirmar a pincelada, um contrato separado transfere material para o estado persistente.

## 5. Precisão numérica: binary16 contra f32

O harness converteu f32 para IEEE-754 binary16 com round-to-nearest, ties-to-even e executou atualizações sucessivas no valor quantizado. Não foi adicionada dependência. Os testes cobrem valores conhecidos, arredondamento de empate e a faixa de espessuras avaliada.

### 5.1 Passo representável

| Espessura base | Passo ULP f16 | Passo ULP f32 | Incremento de 1 µm sobrevive em f16? |
|---:|---:|---:|---|
| 50 µm | 0,03125 µm | 0,000003815 µm | Sim |
| 59 µm | 0,03125 µm | 0,000003815 µm | Sim |
| 100 µm | 0,0625 µm | 0,000007629 µm | Sim |
| 250 µm | 0,125 µm | 0,000015259 µm | Sim |
| 500 µm | 0,25 µm | 0,000030518 µm | Sim |
| 1.000 µm | 0,5 µm | 0,000061035 µm | Sim |
| 3.000 µm | 2 µm | 0,000244141 µm | Não |
| 5.000 µm | 4 µm | 0,000488281 µm | Não |

### 5.2 Depósitos repetidos

Cem atualizações independentes foram aplicadas sobre uma espessura já existente:

| Base | Depósito por atualização | Referência f32 após 100 | Resultado f16 | Atualizações perdidas |
|---:|---:|---:|---:|---:|
| 500 µm | 0,5 µm | 550 µm | 550 µm | 0 |
| 1.000 µm | 0,5 µm | 1.050 µm | 1.024 µm | 52 |
| 3.000 µm | 0,5 µm | 3.050 µm | 3.000 µm | 100 |
| 3.000 µm | 1 µm | 3.100 µm | 3.000 µm | 100 |
| 3.000 µm | 5 µm | 3.500 µm | 3.400 µm | 0 |
| 5.000 µm | 1 µm | 5.100 µm | 5.000 µm | 100 |
| 5.000 µm | 2 µm | 5.200 µm | 5.000 µm | 100 |
| 5.000 µm | 5 µm | 5.500 µm | 5.400 µm | 0 |
| 5.000 µm | 10 µm | 6.000 µm | 5.800 µm | 0 |

Não basta observar que f16 representa uma camada isolada de 500 µm com boa resolução. A perda acontece durante atualizações sucessivas: depósitos abaixo do passo local podem desaparecer, e arredondamentos repetidos também acumulam erro mesmo quando cada atualização altera o valor armazenado.

### 5.3 Memória e decisão

Para uma tile de 128 × 128 pixels:
- f16: 32 KiB;
- f32: 64 KiB;
- economia de f16: 50%.

O harness também mediu tempo de emulação de conversão binary16 em CPU. Esse número não representa throughput de half nativo em GPU e não deve decidir a arquitetura.

**Decisão provisória:** f32 é a representação canônica recomendada. O erro de f16 em depósitos de 1–2 µm sobre espessuras de 3–5 mm viola a resolução incremental que o modelo precisa preservar. f16 pode ser reavaliado como cache de GPU ou cópia derivada, desde que a versão f32 continue como fonte de verdade e sejam aprovados limites explícitos de erro.

## 6. DPI e normais físicos

Para uma rampa de 500 µm atravessando 40 pixels, os resultados são:

| DPI | µm por pixel | Largura física de 40 px | Inclinação | Ângulo |
|---:|---:|---:|---:|---:|
| 72 | 352,78 | 14,111 mm | 0,0354 | 2,03° |
| 150 | 169,33 | 6,773 mm | 0,0738 | 4,22° |
| 300 | 84,67 | 3,387 mm | 0,1476 | 8,40° |
| 600 | 42,33 | 1,693 mm | 0,2953 | 16,45° |
| 1200 | 21,17 | 0,847 mm | 0,5906 | 30,56° |

O mesmo perfil em pixels não é a mesma geometria física em documentos com DPI diferentes. Isso é esperado: 40 pixels ocupam larguras físicas diferentes.

Como verificação inversa, para manter uma largura física de 3,3867 mm, são necessários 9,6, 20, 40, 80 e 160 pixels a 72, 150, 300, 600 e 1200 DPI, respectivamente. A inclinação física então permanece constante.

Para obter normais coerentes com uma espessura em micrômetros:

`dh_dx_physical = dh_dx_pixels / pixel_pitch_um`

`dh_dy_physical = dh_dy_pixels / pixel_pitch_um`

`normal = normalize(-dh_dx_physical, -dh_dy_physical, 1)`

A fórmula é a conversão geométrica necessária; o renderer ainda precisará definir filtros, vizinhança de amostragem e tratamento de fronteiras. O material atual calcula inclinações no espaço de pixels sem receber DPI, portanto não pode ser simplesmente reaproveitado como normal física.

## 7. Decisões suportadas e limites

### Decisões suportadas pelo estudo

1. A grandeza canônica deve ser espessura local do filme, não coverage normalizada ou opacidade.
2. Micrômetros são uma unidade explícita e compatível com as ordens de grandeza das referências examinadas.
3. f32 é a escolha conservadora para o estado persistente de referência.
4. DPI precisa participar da conversão de gradientes para coordenadas físicas.
5. O estado persistente deve ter armazenamento próprio, separado do ledger transitório e do RGBA.

### Ainda não decidido

- limite máximo suportado e política de overflow;
- depósito em µm por material, tamanho, pressão, inclinação e carga do reservatório;
- relação entre impasto_depth (slider artístico) e espessura depositada;
- espessura versus densidade/concentração de pigmento;
- wet layer, dry layers e mobilidade de material;
- como opacidade, clipping, alpha-lock, seleção, grupos, flatten e merge afetam a geometria;
- como papel e textura do substrato participam do relevo;
- COW, histórico, undo/redo, serialização e migração versionada.

O envelope de 50 µm a 5.000 µm usado no benchmark é uma faixa experimental que cobre camadas pictóricas finas, acúmulos de várias camadas e um caso de impasto de poucos milímetros. Não é um limite universal nem um clamp aprovado para o produto.

## 8. Próxima prova arquitetural

Antes de alterar RasterLayerNode ou .lumen, construir um protótipo descartável de superfície com:
- grade esparsa tiled de espessura f32 em µm;
- unidade e DPI explícitos;
- deposição por volume de célula, sem presumir que cada dab é um depósito independente;
- fusão entre strokes preservando o material realmente transferido;
- redistribuição conservativa em fronteira fechada;
- remoção subtrativa sem valores negativos;
- gradientes físicos convertidos pelo pixel pitch.

O protótipo deve demonstrar conservação de volume, estabilidade numérica, cruzamento de tiles, variação de DPI e relighting sob várias direções de luz. Depois disso será possível especificar como o sidecar entra em layer snapshots, histórico, compositor e no próximo formato .lumen.

**Nenhuma alteração de produção foi feita nesta etapa.**


## 9. Referências

1. Baxter, W. V.; Wendt, J.; Lin, M. C. (2004). **IMPaSTo: A Realistic, Interactive Model for Paint.** NPAR 2004. https://gamma-web.iacs.umd.edu/IMPASTO/
2. Stuyck, T.; Da, F.; Hadap, S.; Dutré, P. (2016). **Real-Time Oil Painting on Mobile Hardware.** Computer Graphics Forum. https://graphics.cs.kuleuven.be/publications/SD2016RTOPOMH/SD2016RTOPOMH_paper.pdf
3. Pozo-Antonio, J. S.; Cardell, C.; Sánchez, S.; Montes Rueda, J. (2022). **Reflectance of Oil Paintings: Influence of Paint Layer Thickness and Binder Amount.** Coatings 12, 601. https://doi.org/10.3390/coatings12050601
4. Łukomski, M.; Bridarolli, A.; Fujisawa, N. (2022). **Nanoindentation of Historic and Artists’ Paints.** Applied Sciences 12(3), 1018. https://doi.org/10.3390/app12031018
