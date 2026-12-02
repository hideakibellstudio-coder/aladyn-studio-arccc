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
- transferência de volume material explícito através de um perfil espacial normalizado;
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

O método soma uma quantidade explícita de espessura ao pixel. Rejeita valores negativos, não finitos, posições fora do documento, overflow de f32 e depósitos que arredondariam para o mesmo valor já armazenado. Zero não cria tile; incrementos abaixo da resolução f32 não são silenciosamente descartados.

Ainda não define como um dab, pressão, tamanho, viscosidade ou carga do reservatório são convertidos em µm. O chamador precisa fornecer uma transferência já calibrada.

### 3.2 Transferência de volume por perfil

`deposit_profile_volume(profile, volume_um3)`

O contrato recebe um volume total de material em µm³ e um perfil espacial com pesos adimensionais por pixel. O perfil é normalizado pela área física das células:

`weighted_area_um2 = Σ(weight_i × cell_area_um2)`

`delta_thickness_i = volume_um3 × weight_i / weighted_area_um2`

Assim, a soma dos volumes das células corresponde ao volume fornecido. O mesmo montante pode ser distribuído por grades de diferentes DPI sem que o volume transferido dependa do número de pixels amostrados. Coordenadas duplicadas, pesos inválidos, perfis sem suporte, overflow e incrementos abaixo da resolução f32 do destino são rejeitados antes da mutação.

Este contrato separa duas responsabilidades: o material determina quanto volume foi retirado do reservatório; o perfil do pincel determina onde esse volume será distribuído. O protótipo ainda usa um perfil radial sintético, não um perfil calibrado de OilSweptStrokeRenderer.

### 3.3 Fusão de superfícies coincidentes

`fuse_coincident_surface(other)`

A operação soma as espessuras de duas superfícies com dimensões e DPI idênticos. A origem é validada antes da escrita para evitar mutação parcial por incompatibilidade, overflow ou incrementos abaixo da resolução f32 local.

Esta operação só representa dois depósitos ocupando o mesmo plano/substrato. Não é uma política geral de merge de camadas, não aplica alpha, blend modes, opacidade, grupos, clipping ou pass-through.

### 3.4 Redistribuição refletiva

`redistribute_bilinear_reflect(dx_px, dy_px)`

O protótipo aplica uma translação global e distribui cada célula entre até quatro destinos por pesos bilineares. Coordenadas fora do domínio são refletidas para dentro do canvas. A soma dos pesos de cada célula de origem é 1.

A reflexão evita o comportamento de clamp que concentrava massa em um pixel de borda no estudo anterior. Como a área das células é uniforme, a soma das espessuras e o volume total permanecem constantes, salvo arredondamentos f32 ao reconstruir as tiles.

**Limite semântico:** isto ainda não é smudge. Não há vetor de velocidade local, pickup, patch carregado pela ponta, mistura com material do destino, viscosidade dinâmica nem restrição à região do gesto. É uma prova de transporte global com fronteira refletiva.

A reflexão é uma hipótese para uma superfície física fechada. A borda do documento pode representar uma borda aberta (material que sai é descartado) ou uma barreira física. A política final precisa ser selecionada pelo contexto e não globalmente presumida.

### 3.5 Remoção

`remove_with_mask(mask, removal_um)`

A quantidade removida é a espessura solicitada multiplicada pela máscara [0,1], limitada à espessura existente. O método valida máscara e parâmetros antes da mutação e retorna o volume removido em µm³. Se qualquer célula não puder representar a remoção sem arredondar para o mesmo valor, a operação inteira é rejeitada antes da mutação. Valores negativos não são produzidos.

O harness usa uma máscara densa para facilitar a comparação; a integração real deverá usar o contrato de seleção/máscara do motor sem exigir um buffer denso por operação.

### 3.6 Normais físicas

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

### 4.2 Transferência de volume invariável à DPI

Foi gerado um perfil radial sintético com 3 mm de diâmetro (raio de 1,5 mm), no centro de um canvas físico de 50 × 50 mm. O volume fornecido foi mantido em 2.500.000.000 µm³ nos cinco documentos.

| DPI | Canvas em pixels | Células no perfil | Tiles | Pico de espessura | Erro no volume |
|---:|---:|---:|---:|---:|---:|
| 72 | 142 × 142 | 54 | 1 | 1.028,752 µm | -0,000000055% |
| 150 | 296 × 296 | 243 | 1 | 1.059,934 µm | +0,000000357% |
| 300 | 591 × 591 | 981 | 1 | 1.060,350 µm | -0,000000005% |
| 600 | 1.182 × 1.182 | 3.951 | 1 | 1.061,025 µm | -0,000000019% |
| 1200 | 2.363 × 2.363 | 15.780 | 4 | 1.060,899 µm | +0,000000003% |

O maior erro relativo foi 0,000000357%. A quantidade física fornecida foi preservada apesar de o perfil passar de 54 para 15.780 células. A espessura de pico também permaneceu próxima entre resoluções; a pequena diferença vem da amostragem discreta do perfil.

Isso demonstra a propriedade mais importante do novo contrato: a quantidade de material é independente da densidade de pixels quando o perfil é construído em coordenadas físicas e a transferência é normalizada pela área das células. O valor de 2,5 × 10⁹ µm³ e o perfil radial são parâmetros de teste, não calibração final de um pincel real.

### 4.3 Fusão coincidente

| Campo | Volume |
|---|---:|
| Superfície base | 1.703.758.962,622 µm³ |
| Superfície recebida | 65.806.319,945 µm³ |
| Resultado fundido | 1.769.565.282,308 µm³ |

Erro relativo medido: aproximadamente -0,000000015%, devido à representação f32 por pixel. O método rejeita uma fonte com DPI ou dimensões diferentes.

### 4.4 COW

Quatro tiles foram compartilhadas entre o estado vivo e o snapshot. Uma escrita em uma célula separou somente o backing daquela tile:

- backings compartilhados antes da escrita: 4;
- backings ainda compartilhados depois: 3;
- valor do estado vivo no centro: 697 µm;
- valor preservado no snapshot: 660 µm.

A cópia não contaminou o snapshot. Isso prova o isolamento básico do backing no protótipo; ainda não mede o custo de 50 snapshots ou integração com HistoryEngine.

### 4.5 Redistribuição

Deslocamento: dx = -100,25 px; dy = 0,375 px. O deslocamento atravessa a borda esquerda para parte do filme e a operação usa reflexão.

| Medida | Resultado |
|---|---:|
| Volume antes | 1.769.830.514,752 µm³ |
| Volume depois | 1.769.830.514,480 µm³ |
| Delta relativo | -0,000000015% |
| Pico antes | 697,000 µm |
| Pico depois | 665,331 µm |
| Tiles ativas depois | 2 |

O deslocamento foi executado em duas rodadas de aquecimento e sete amostras medidas. Na execução final, a mediana foi **6,459 ms** no canvas 1024 × 1024. O maior delta absoluto de massa nas amostras foi 0,000000015%.

Esse número mede somente o protótipo na máquina de desenvolvimento. A implementação cria um buffer denso temporário para transporte e recompõe tiles esparsas; não é uma previsão de latência de um futuro kernel tiled/GPU.

### 4.6 Remoção

A operação removeu 111.895.255,831 µm³. A diferença entre o volume antes e depois coincidiu com o volume removido dentro da precisão reportada. A superfície permaneceu não negativa.

### 4.7 Normais e DPI

Foi construída a mesma rampa física com gradiente 0,25 em documentos de 72, 150, 300, 600 e 1200 DPI.

A normal esperada foi aproximadamente:

`(-0,2425356, 0, 0,9701425)`

O erro vetorial ficou entre 0,000000289 e 0,000000452 nas cinco resoluções. Isso demonstra que o cálculo normalizado pelo pixel pitch pode produzir a mesma orientação física apesar de diferentes números de pixels por polegada.

### 4.8 Leitura de tiles

20.000 leituras pseudoaleatórias de pixels na grade esparsa foram medidas após duas rodadas de aquecimento. Na execução final, a mediana de sete amostras foi **0,307 ms**. Esse microbenchmark é apenas uma sondagem local de leitura e não representa uma comparação completa contra o sistema de tiles de produção.

## 5. Testes automatizados

O harness contém dez testes:
1. geometria DPI e validação de dimensões;
2. transferência de volume material invariável à DPI para o mesmo perfil físico;
3. rejeição de perfis inválidos, incrementos abaixo da resolução f32 e operações inválidas sem mutação parcial;
4. deposição esparsa, rejeição de valores inválidos e travessia de tile;
5. fusão coincidente e conservação do volume;
6. transporte refletido, conservação e ausência de concentração tipo clamp;
7. remoção mascarada e transação inválida sem mutação parcial;
8. isolamento de snapshot com COW;
9. normais invariantes à DPI para o mesmo plano físico;
10. tiles parciais sem contabilizar padding fora do documento.

Resultado: **10/10 aprovados**.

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
3. A transferência por perfil normalizado distribui um volume de material explícito em µm³ sem depender da DPI, dentro do erro f32 observado.
4. Fusão coincidente, transporte bilinear refletido e remoção mascarada podem ser descritos com balanço explícito de volume.
5. Gradientes físicos precisam considerar DPI; o teste reproduziu a mesma normal em cinco resoluções.
6. O estado de altura deve continuar independente de cor RGBA e do StrokeInkLedger temporário.

### O que esta prova não demonstra

- que o perfil radial sintético corresponde à pegada real de OilSweptStrokeRenderer;
- uma calibração artística/física do volume fornecido por impasto_depth, pressão, tamanho, viscosidade, paint_load e reservatório;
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

O contrato `deposit_profile_volume` agora recebe o volume e o perfil espacial separadamente. A próxima prova deve calibrar o volume realmente fornecido pelo reservatório a partir dos parâmetros do material e extrair o perfil espacial real do OilSweptStrokeRenderer. A calibração deve produzir um mapa explícito de `material_parameters -> delta_volume_um3`, distribuir esse volume pela pegada real do pincel e medir a espessura resultante no SurfaceStore.

Só depois de demonstrar depósitos plausíveis, acúmulo em strokes sobrepostos e replay determinístico será correto especificar a integração com layer, histórico e persistência.

## 8. Referências técnicas de contexto

1. Baxter, W. V.; Wendt, J.; Lin, M. C. (2004). **IMPaSTo: A Realistic, Interactive Model for Paint.** NPAR 2004. https://gamma-web.iacs.umd.edu/IMPASTO/
2. Stuyck, T.; Da, F.; Hadap, S.; Dutré, P. (2016). **Real-Time Oil Painting on Mobile Hardware.** Computer Graphics Forum. https://graphics.cs.kuleuven.be/publications/SD2016RTOPOMH/SD2016RTOPOMH_paper.pdf
3. Pozo-Antonio, J. S.; Cardell, C.; Sánchez, S.; Montes Rueda, J. (2022). **Reflectance of Oil Paintings: Influence of Paint Layer Thickness and Binder Amount.** Coatings 12, 601. https://doi.org/10.3390/coatings12050601
4. Łukomski, M.; Bridarolli, A.; Fujisawa, N. (2022). **Nanoindentation of Historic and Artists’ Paints.** Applied Sciences 12(3), 1018. https://doi.org/10.3390/app12031018
