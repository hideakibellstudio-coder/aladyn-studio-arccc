# Protótipo de SurfaceStore para Heightfield persistente

**Data:** 2026-12-01
**Branch:** feature/tauri-only-runtime
**Baseline:** 5f4e684 — escala dimensional, DPI e precisão f32 avaliados
**Harness:** crates/aladyn-engine/examples/heightfield_surface_store_prototype.rs
**Escopo:** protótipo descartável de armazenamento esparso, operações de superfície e COW. Nenhuma integração em produção, layer, histórico, compositor ou .lumen.

## 1. Objetivo

A etapa anterior recomendou representar o relevo persistente como espessura do filme de tinta em micrômetros, armazenada em f32. Esta etapa verifica se uma estrutura tiled independente do RGBA consegue executar as operações fundamentais sem perder volume ou quebrar snapshots.

A prova precisa cobrir:
- tiles esparsas e fronteiras de tile;
- deposição dimensional explícita;
- fusão de dois filmes sobre o mesmo plano;
- redistribuição com fronteira refletiva;
- remoção subtrativa por máscara;
- COW entre superfície viva e snapshot;
- normais calculadas com a escala física derivada do DPI.

Os perfis de espessura desta etapa são sintéticos e analíticos. Ainda não existe conversão calibrada do output normalizado de OilSweptStrokeRenderer para micrômetros.

## 2. Estrutura prototipada

### 2.1 SurfaceStore

O protótipo contém:
- largura e altura do documento;
- DPI do documento;
- tiles de 128 × 128 pixels;
- canal f32 por pixel, em micrômetros;
- mapa esparso de coordenadas de tile para backings Arc<Vec<f32>>;
- clone superficial dos backings e separação por Arc::make_mut na primeira escrita.

O payload de cada tile é 64 KiB (16.384 × 4 bytes). Um tile não é alocada até receber espessura positiva. Tiles que ficam inteiramente zeradas podem ser removidas após a operação subtrativa.

O protótipo não inclui overhead do HashMap, Arc, allocator, alinhamento ou metadados ao reportar bytes de payload. A comparação com a matriz densa é somente do armazenamento dos valores f32.

### 2.2 Grandeza e unidade

A espessura armazenada é:

`thickness_um(x, y)`

A distância física por pixel é:

`pixel_pitch_um = 25.400 / dpi`

Para DPI uniforme e pixels quadrados, a área física de uma célula é:

`cell_area_um2 = pixel_pitch_um²`

O volume total estimado da superfície é:

`volume_um3 = Σ thickness_um(x, y) × cell_area_um2`

Em DPI constante, conservar a soma das espessuras conserva o volume. Para reamostragem, rotação, mudança de DPI ou grade não uniforme, a área física por célula deve fazer parte explícita da transferência.

## 3. Contratos testados

### 3.1 Deposição

`deposit_thickness(x, y, delta_um)`

O método soma uma quantidade explícita de espessura ao pixel. Rejeita valores negativos, não finitos, posições fora do documento e overflow de f32. Zero não cria tile.

Ainda não define como um dab, pressão, tamanho, viscosidade ou carga do reservatório são convertidos em µm. O chamador precisa fornecer uma transferência já calibrada.

### 3.2 Fusão de superfícies coincidentes

`fuse_coincident_surface(other)`

A operação soma as espessuras de duas superfícies com dimensões e DPI idênticos. A origem é validada antes da escrita para evitar mutação parcial por incompatibilidade ou overflow.

Esta operação só representa dois depósitos ocupando o mesmo plano/substrato. Não é uma política geral de merge de camadas, não aplica alpha, blend modes, opacidade, grupos, clipping ou pass-through.

### 3.3 Redistribuição refletiva

`redistribute_bilinear_reflect(dx_px, dy_px)`

O protótipo aplica uma translação global e distribui cada célula entre até quatro destinos por pesos bilineares. Coordenadas fora do domínio são refletidas para dentro do canvas. A soma dos pesos de cada célula de origem é 1.

A reflexão evita o comportamento de clamp que concentrava massa em um pixel de borda no estudo anterior. Como a área das células é uniforme, a soma das espessuras e o volume total permanecem constantes, salvo arredondamentos f32 ao reconstruir as tiles.

**Limite semântico:** isto ainda não é smudge. Não há vetor de velocidade local, pickup, patch carregado pela ponta, mistura com material do destino, viscosidade dinâmica nem restrição à região do gesto. É uma prova de transporte global com fronteira refletiva.

A reflexão é uma hipótese para uma superfície física fechada. A borda do documento pode representar uma borda aberta (material que sai é descartado) ou uma barreira física. A política final precisa ser selecionada pelo contexto e não globalmente presumida.

### 3.4 Remoção

`remove_with_mask(mask, removal_um)`

A quantidade removida é a espessura solicitada multiplicada pela máscara [0,1], limitada à espessura existente. O método valida máscara e parâmetros antes da mutação e retorna o volume removido em µm³. Valores negativos não são produzidos.

O harness usa uma máscara densa para facilitar a comparação; a integração real deverá usar o contrato de seleção/máscara do motor sem exigir um buffer denso por operação.

### 3.5 Normais físicas

`normal_at(x, y)`

As diferenças de altura são convertidas de micrômetros por pixel para gradientes físicos dividindo pela distância física por pixel. A normal é construída a partir dos dois gradientes e do eixo z.

O cálculo usa diferenças centrais no interior e unilaterais nas bordas. A convenção de sinal do eixo y, filtros de suavização, derivadas em fronteiras de tile, anisotropia e reconstrução em GPU ainda exigem validação visual e arquitetural.

## 4. Resultados da execução release

Carga sintética: documento 1024 × 1024, DPI 300, tiles de 128 × 128.

### 4.1 Esparsidade e fronteiras de tile

Uma crista analítica foi distribuída através das fronteiras x=128 e y=128. A leitura dos quatro quadrantes retornou valores coerentes, sem descontinuidade de indexação.

| Medida | Resultado |
|---|---:|
| Tiles ativas antes da redistribuição | 4 |
| Payload f32 | 256 KiB |
| Campo denso de referência | 4.096 KiB |
| Payload relativo à grade densa | 6,25% |
| Pico de espessura | 520 µm |

Após redistribuição, duas tiles ficaram ativas, correspondendo a 128 KiB de payload.

### 4.2 Fusão coincidente

| Campo | Volume |
|---|---:|
| Superfície base | 1.703.758.962,622 µm³ |
| Superfície recebida | 65.806.319,945 µm³ |
| Resultado fundido | 1.769.565.282,308 µm³ |

Erro relativo medido: aproximadamente -0,000000015%, devido à representação f32 por pixel. O método rejeita uma fonte com DPI ou dimensões diferentes.

### 4.3 COW

Quatro tiles foram compartilhadas entre o estado vivo e o snapshot. Uma escrita em uma célula separou somente o backing daquela tile:

- backings compartilhados antes da escrita: 4;
- backings ainda compartilhados depois: 3;
- valor do estado vivo no centro: 697 µm;
- valor preservado no snapshot: 660 µm.

A cópia não contaminou o snapshot. Isso prova o isolamento básico do backing no protótipo; ainda não mede o custo de 50 snapshots ou integração com HistoryEngine.

### 4.4 Redistribuição

Deslocamento: dx = -100,25 px; dy = 0,375 px. O deslocamento atravessa a borda esquerda para parte do filme e a operação usa reflexão.

| Medida | Resultado |
|---|---:|
| Volume antes | 1.769.830.514,752 µm³ |
| Volume depois | 1.769.830.514,480 µm³ |
| Delta relativo | -0,000000015% |
| Pico antes | 697,000 µm |
| Pico depois | 665,331 µm |
| Tiles ativas depois | 2 |

O deslocamento foi executado em duas rodadas de aquecimento e sete amostras medidas. A mediana foi **6,609 ms** no canvas 1024 × 1024. O maior delta absoluto de massa nas amostras foi 0,000000015%.

Esse número mede somente o protótipo na máquina de desenvolvimento. A implementação cria um buffer denso temporário para transporte e recompõe tiles esparsas; não é uma previsão de latência de um futuro kernel tiled/GPU.

### 4.5 Remoção

A operação removeu 111.895.255,831 µm³. A diferença entre o volume antes e depois coincidiu com o volume removido dentro da precisão reportada. A superfície permaneceu não negativa.

### 4.6 Normais e DPI

Foi construída a mesma rampa física com gradiente 0,25 em documentos de 72, 150, 300, 600 e 1200 DPI.

A normal esperada foi aproximadamente:

`(-0,2425356, 0, 0,9701425)`

O erro vetorial ficou entre 0,000000289 e 0,000000452 nas cinco resoluções. Isso demonstra que o cálculo normalizado pelo pixel pitch pode produzir a mesma orientação física apesar de diferentes números de pixels por polegada.

### 4.7 Leitura de tiles

20.000 leituras pseudoaleatórias de pixels na grade esparsa foram medidas após duas rodadas de aquecimento. A mediana de sete amostras foi **0,195 ms**. Esse microbenchmark é apenas uma sondagem local de leitura e não representa uma comparação completa contra o sistema de tiles de produção.

## 5. Testes automatizados

O harness contém oito testes:
1. geometria DPI e validação de dimensões;
2. deposição esparsa, rejeição de valores inválidos e travessia de tile;
3. fusão coincidente e conservação do volume;
4. transporte refletido, conservação e ausência de concentração tipo clamp;
5. remoção mascarada e transação inválida sem mutação parcial;
6. isolamento de snapshot com COW;
7. normais invariantes à DPI para o mesmo plano físico;
8. tiles parciais sem contabilizar padding fora do documento.

Resultado: **8/8 aprovados**.

Validação adicional do crate:
- testes padrão: 99 + 32 + 3 = **134 aprovados**;
- material-profiling: 100 + 32 + 3 = **135 aprovados**;
- cargo fmt --check: aprovado;
- git diff --check: aprovado;
- build e execução release do protótipo: exit code 0.

O Cargo emitiu o aviso já existente sobre a dependência serde-wasm-bindgen não usada. Nenhuma dependência foi adicionada ou removida nesta etapa.

## 6. Conclusões arquiteturais

### Evidências suportadas

1. Um sidecar tiled de espessura f32 em µm pode ser esparso, respeitar limites e manter tiles parcialmente alocadas.
2. Arc + Arc::make_mut fornece isolamento de snapshot com cópia somente na tile modificada.
3. Deposição, fusão coincidente e remoção podem ser descritas em grandezas dimensionais com balanço explícito de volume.
4. Transporte bilinear com reflexão de coordenadas conserva o volume em uma grade uniforme, dentro do erro f32 observado.
5. Gradientes físicos precisam considerar DPI; o teste reproduziu a mesma normal em cinco resoluções.
6. O estado de altura deve continuar independente de cor RGBA e do StrokeInkLedger temporário.

### O que esta prova não demonstra

- que o perfil sintético corresponde à transferência real de tinta do pincel;
- uma calibração artística/física entre impasto_depth, pressão, tamanho, viscosidade, paint_load e µm depositados;
- smudge real com pickup, velocidade local e transporte de pigmento;
- comportamento de tinta úmida/secagem, densidade e concentração de pigmentos;
- regras de merge entre camadas, grupos, clipping, opacity e alpha-lock;
- integração com SelectionMask, HistoryEngine, undo/redo, compositor e arquivo .lumen;
- throughput de GPU, latência de pincel em tempo real ou custo de memória de históricos longos.

**Nenhuma alteração de produção foi aprovada.** O protótipo não foi integrado em RasterLayerNode, LayerStackSnapshot, compositor, OilSweptStrokeRenderer ou IoEngine.

## 7. Próxima prova: calibrar a transferência de material

A próxima etapa deve conectar o perfil real produzido pelo OilSweptStrokeRenderer a uma quantidade física de material. Deve-se variar:
- diâmetro e área efetiva do pincel;
- impasto_depth;
- pressure e tilt;
- paint_load/depletion;
- velocidade e espaçamento das poses;
- grooves e tip shape;
- passes independentes e cruzamentos.

A variável independente precisa ser volume de tinta fornecido pelo material, não uma cópia direta do valor normalizado atual. A calibração deve produzir um mapa explícito de `material_parameters -> delta_volume_um3`, distribuir esse volume pela pegada do pincel e medir a espessura resultante no SurfaceStore.

Só depois de demonstrar depósitos plausíveis, acúmulo em strokes sobrepostos e replay determinístico será correto especificar a integração com layer, histórico e persistência.

## 8. Referências técnicas de contexto

1. Baxter, W. V.; Wendt, J.; Lin, M. C. (2004). **IMPaSTo: A Realistic, Interactive Model for Paint.** NPAR 2004. https://gamma-web.iacs.umd.edu/IMPASTO/
2. Stuyck, T.; Da, F.; Hadap, S.; Dutré, P. (2016). **Real-Time Oil Painting on Mobile Hardware.** Computer Graphics Forum. https://graphics.cs.kuleuven.be/publications/SD2016RTOPOMH/SD2016RTOPOMH_paper.pdf
3. Pozo-Antonio, J. S.; Cardell, C.; Sánchez, S.; Montes Rueda, J. (2022). **Reflectance of Oil Paintings: Influence of Paint Layer Thickness and Binder Amount.** Coatings 12, 601. https://doi.org/10.3390/coatings12050601
4. Łukomski, M.; Bridarolli, A.; Fujisawa, N. (2022). **Nanoindentation of Historic and Artists’ Paints.** Applied Sciences 12(3), 1018. https://doi.org/10.3390/app12031018
