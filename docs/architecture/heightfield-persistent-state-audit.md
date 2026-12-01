# Auditoria arquitetural â€” estado persistente de altura (Heightfield)

**Data:** 2026-12-01
**Baseline inspecionada:** \`cedba26\` â€” \`style(engine): apply Rust formatting\`
**Branch:** \`feature/tauri-only-runtime\`
**Escopo:** inspeÃ§Ã£o do motor Rust/SSOT, bridge, modelo de camadas, COW, histÃ³rico, composiÃ§Ã£o, serializaÃ§Ã£o e memÃ³ria.
**Natureza desta etapa:** auditoria e mediÃ§Ã£o; nenhuma alteraÃ§Ã£o foi feita no caminho de pintura de produÃ§Ã£o.

## 1. ConclusÃ£o executiva

O motor atual **nÃ£o mantÃ©m um Heightfield persistente por camada**.

O Ã³leo possui uma aproximaÃ§Ã£o de relevo durante a pincelada. O renderer calcula altura e inclinaÃ§Ã£o, usa esses valores para sombrear a cor e guarda cobertura/sombra em um ledger temporÃ¡rio. Ao terminar a pincelada, a imagem RGBA Ã© incorporada Ã  camada e o ledger Ã© descartado.

Assim, o documento conserva o resultado jÃ¡ iluminado, nÃ£o a geometria da superfÃ­cie que o produziu. O relevo nÃ£o sobrevive como estado independente, nÃ£o participa do histÃ³rico, nÃ£o Ã© serializado e nÃ£o pode ser relido sob outra iluminaÃ§Ã£o sem reconstruÃ§Ã£o.

**NÃ£o hÃ¡ evidÃªncia suficiente para escolher ainda a representaÃ§Ã£o ou o algoritmo de um Heightfield.** A decisÃ£o deve vir depois de caracterizaÃ§Ã£o fÃ­sica, benchmark de memÃ³ria/CPU, prova de COW/histÃ³rico e definiÃ§Ã£o das semÃ¢nticas de composiÃ§Ã£o e ediÃ§Ã£o.

## 2. Estado atual: onde a altura existe

### 2.1 ParÃ¢metro do preset nÃ£o Ã© estado de superfÃ­cie

\`OilImpastoParams\` expÃµe \`impastoDepth\`, \`bristleGrooves\`, \`specularBrilliance\`, \`viscosity\` e \`paintDepletion\`. Esses campos sÃ£o parÃ¢metros de comportamento do pincel, nÃ£o amostras espaciais persistidas no documento.

O \`impastoDepth\` escala a altura calculada para cada dab/segmento. NÃ£o representa a altura acumulada em cada pixel apÃ³s a pincelada.

### 2.2 OilImpastoMaterial e OilSweptStrokeRenderer

HÃ¡ dois caminhos de renderizaÃ§Ã£o:

- \`OilImpastoMaterial\` calcula um domo local, relevo de cerdas e inclinaÃ§Ãµes. Consulta \`StrokeInkLedger.coverage\`, combina alturas sobrepostas com \`max(previous, dab)\` e grava a altura resultante no ledger. A iluminaÃ§Ã£o difusa/especular Ã© aplicada imediatamente Ã  cor RGBA.
- \`OilSweptStrokeRenderer\` Ã© o caminho contÃ­nuo usado pelo facade para \`OilImpasto\`. Varre uma seÃ§Ã£o entre poses estabilizadas, consulta o mesmo ledger e mantÃ©m adicionalmente planos de opacidade por tile. A altura fundida continua sendo gravada em \`ledger_plane.coverage\`, nÃ£o em uma estrutura do documento.

O valor \`shade\` tambÃ©m Ã© temporÃ¡rio e representa o fator de iluminaÃ§Ã£o escolhido para aquela superfÃ­cie durante a pincelada. NÃ£o deve ser confundido com altura geomÃ©trica: sombra Ã© dependente da luz; altura Ã© o estado que permitiria recalcular a sombra.

### 2.3 Ciclo de vida confirmado no facade

Em \`begin_stroke\`:

1. O motor captura \`pre_stroke_snapshot\` via COW.
2. Cria \`base_layer_grid\` como clone COW da camada.
3. Para Ã³leo, cria \`scratch_grid\` como clone COW da camada.
4. Cria um \`StrokeInkLedger\` novo e os renderers de cada lane de simetria sÃ£o criados sob demanda.

Durante o movimento:

1. O renderer atualiza a altura/cobertura no ledger por tile.
2. O RGBA jÃ¡ sombreado Ã© escrito na scratch grid.
3. A superfÃ­cie ainda nÃ£o Ã© armazenada separadamente.

Em \`end_stroke\`:

1. O renderer contÃ­nuo finaliza a tampa terminal e limpa seus planos temporÃ¡rios.
2. O histÃ³rico recebe o snapshot anterior Ã  pincelada.
3. O ledger Ã© limpo.
4. A scratch grid Ã© transferida para a layer grid.
5. O estado local da sessÃ£o Ã© descartado.

Em \`cancel_stroke\`, o snapshot COW anterior Ã© restaurado. O scratch/ledger da sessÃ£o Ã© descartado. Portanto, o relevo calculado durante a operaÃ§Ã£o nÃ£o tem uma representaÃ§Ã£o durÃ¡vel independente do RGBA.

## 3. Tiles, COW e histÃ³rico

### 3.1 Armazenamento atual

O caminho Rust usa tiles de **128 Ã— 128 pixels**. A alocaÃ§Ã£o Ã© fixa em quatro bytes por pixel:

- RGBA8 por tile: **65.536 bytes (64 KiB)**.
- \`SparseTileGrid\` mantÃ©m um \`HashMap\` de tiles esparsos.
- \`clone_cow\` cria um novo mapa e compartilha os buffers por \`Arc\`.
- A primeira escrita em um buffer compartilhado provoca detach e copia o tile inteiro.

A enumeraÃ§Ã£o \`PixelFormat\` inclui \`RGBA16\`, mas a alocaÃ§Ã£o/offset do \`SparseTileGrid\` continua fixada em quatro bytes por pixel. O ensaio mediu 65.536 bytes tambÃ©m ao criar uma grid com esse formato. Portanto, esse rÃ³tulo nÃ£o comprova um caminho operacional de 16 bits por canal.

### 3.2 HistÃ³rico

O \`HistoryEngine\` guarda snapshots COW de \`LayerStackSnapshot\`, com limite padrÃ£o de 50 entradas. O snapshot contÃ©m as layers e suas grids; nÃ£o contÃ©m ledger nem plano de altura persistente.

O COW economiza memÃ³ria enquanto os tiles sÃ£o compartilhados. Quando uma pincelada altera um tile, o histÃ³rico precisa reter a versÃ£o anterior e o documento passa a usar um novo backing. O custo real passa a depender de quantos tiles sÃ£o alterados em cada versÃ£o retida.

### 3.3 MemÃ³ria solicitada â€” mediÃ§Ã£o local

Foi criado um harness reproduzÃ­vel em:

\`crates/aladyn-engine/examples/heightfield_memory_audit.rs\`

A mediÃ§Ã£o usa um \`GlobalAlloc\` que contabiliza bytes solicitados ao allocator do processo. Foi executada em build \`--release\`. A tabela registra bytes alocados/retidos pelo ensaio, nÃ£o o RSS do aplicativo inteiro.

| Estrutura/ensaio | Resultado observado |
|---|---:|
| \`SparseTile\` (tamanho do struct) | 16 bytes |
| \`CowBuffer\` (tamanho do struct) | 8 bytes |
| Payload de um tile RGBA8 | 65.536 bytes / 64 KiB |
| Um tile RGBA8 com metadados do allocator | 65.692 bytes / 64,15 KiB |
| TrÃªs clones de mapas COW com um tile compartilhado | +348 bytes / 0,34 KiB |
| Primeiro write/detach de um tile compartilhado | +65.576 bytes / 64,04 KiB |
| \`LedgerTilePlane\` (\`size_of\`) | 196.616 bytes / 192,01 KiB |
| Um plano do ledger, incluindo bucket inicial do HashMap | +786.500 bytes / 768,07 KiB |
| Um plano temporÃ¡rio de opacidade swept-oil, incluindo bucket | +16.468 bytes / 16,08 KiB |
| Um canal de altura f32 por tile | 65.536 bytes / 64 KiB |
| Um canal de altura f16 por tile | 32.768 bytes / 32 KiB |

O \`LedgerTilePlane\` contÃ©m quatro canais RGBA base (64 KiB), \`coverage\` f32 (64 KiB), \`shade\` f32 (64 KiB) e coordenadas. O valor de 768 KiB para o primeiro plano nÃ£o Ã© o payload matemÃ¡tico de um plano: reflete o HashMap atual armazenando o valor grande inline e reservando capacidade para vÃ¡rios buckets.

Foi comparada, apenas em memÃ³ria e sem medir tempo de execuÃ§Ã£o, a alternativa de armazenar \`Box<LedgerTilePlane>\` no HashMap:

| Planos | HashMap com valor inline | HashMap com \`Box\` |
|---:|---:|---:|
| 1 | 768,13 KiB | 192,15 KiB |
| 4 | 1.536,18 KiB | 768,24 KiB |
| 8 | 3.072,28 KiB | 1.536,40 KiB |
| 16 | 6.144,48 KiB | 3.072,73 KiB |

Isso evidencia um custo de layout/capacidade no ledger atual. **NÃ£o Ã© recomendaÃ§Ã£o para adotar Box**: o ensaio nÃ£o mediu throughput, cache locality, custo de construÃ§Ã£o, stack, fragmentaÃ§Ã£o ou concorrÃªncia; ainda exige benchmark antes de qualquer escolha.

### 3.4 RetenÃ§Ã£o de 50 snapshots

O ensaio manteve 50 snapshots e a versÃ£o atual de uma grid com um tile, modificando o mesmo tile a cada transiÃ§Ã£o. Foram medidos **3.289.400 bytes (3.212,30 KiB) adicionais**, excluindo o backing inicial jÃ¡ alocado antes do inÃ­cio da mediÃ§Ã£o. O limite teÃ³rico de 51 payloads RGBA8 Ã© **3.342.336 bytes (3,19 MiB)**, antes de metadados.

A leitura prÃ¡tica Ã© que um tile alterado em cada versÃ£o consome aproximadamente um novo backing por transiÃ§Ã£o. Um Heightfield integrado ao histÃ³rico terÃ¡ de obedecer Ã  mesma regra de COW ou provar outra polÃ­tica de retenÃ§Ã£o.

### 3.5 Stack e limites do ensaio

Na primeira execuÃ§Ã£o de desenvolvimento, a construÃ§Ã£o de um plano inline de 192 KiB no processo de mediÃ§Ã£o excedeu a stack padrÃ£o daquele processo. O ensaio foi repetido numa thread dedicada com stack de 16 MiB e executado em release.

Isso Ã© um **sinal de risco a investigar**, nÃ£o prova isolada de falha no thread principal do Tauri. O caminho de construÃ§Ã£o de buffers grandes deve ser medido em condiÃ§Ãµes de stack representativas do runtime.

O allocator contabiliza solicitaÃ§Ãµes de heap do processo. NÃ£o mede RSS, fragmentaÃ§Ã£o interna/externa, pÃ¡ginas residentes, memÃ³ria GPU, buffers pertencentes a outros processos ou todos os temporÃ¡rios de stack. Os valores f16/f32 sÃ£o tamanhos teÃ³ricos de payload por canal, nÃ£o mediÃ§Ãµes de um armazenamento implementado.

## 4. HistÃ³rico, serializaÃ§Ã£o e composiÃ§Ã£o: lacunas estruturais

### 4.1 HistÃ³rico/COW

- \`RasterLayerNode\` contÃ©m uma Ãºnica \`SparseTileGrid\` RGBA.
- \`LayerStackSnapshot\` copia metadados de layer e grids COW.
- O ledger Ã© criado por pincelada, nÃ£o Ã© parte da layer nem do snapshot.
- \`HistoryEngine\` limita a contagem de entradas, nÃ£o o orÃ§amento de bytes retidos.
- A telemetria de COW conta detachments, mas nÃ£o os bytes destacados por canal nem o nÃºmero de backings retidos no histÃ³rico.

Adicionar um canal de altura apenas ao renderer, sem integrÃ¡-lo Ã  layer e ao snapshot, repetiria o ciclo de vida transitÃ³rio atual.

### 4.2 SerializaÃ§Ã£o .lumen

O formato declara \`LUMEN_FORMAT_VERSION = 1.1.0\`. O payload por tile contÃ©m \`tx\`, \`ty\` e \`base64Rgba\`. NÃ£o hÃ¡ payload de altura.

O campo \`version\` Ã© lido no pacote, mas o caminho atual de \`deserialize_document\` nÃ£o seleciona lÃ³gica de migraÃ§Ã£o com base nele. O loop de tiles aceita apenas buffers de tamanho RGBA8 e ignora tiles cujo tamanho nÃ£o corresponda ao esperado.

Para persistir Heightfield serÃ¡ necessÃ¡rio definir:
- uma versÃ£o nova e migraÃ§Ã£o explÃ­cita de documentos legados (altura inicializada como zero);
- validaÃ§Ã£o estrita de dimensÃµes, formato, quantizaÃ§Ã£o, comprimento e coordenadas;
- serializaÃ§Ã£o de tiles de cor e altura com polÃ­tica de sparsity coerente;
- comportamento de salvamento/reabertura e falha de payload incompleto.

### 4.3 ComposiÃ§Ã£o, merge e flatten

\`composite_layers_to_buffer\` recebe layers RGBA, scratch RGBA e produz um buffer RGBA. NÃ£o recebe altura, nÃ£o calcula superfÃ­cie composta e nÃ£o tem estÃ¡gio de iluminaÃ§Ã£o derivado de um Heightfield.

As operaÃ§Ãµes \`duplicate_layer\`, \`merge_layer_down\` e \`flatten_group\` operam sobre os dados atuais das grids de cor. Uma futura camada de altura exige semÃ¢ntica explÃ­cita para:
- blend mode versus combinaÃ§Ã£o de altura;
- opacidade da layer, clipping, seleÃ§Ã£o e alpha lock;
- grupos isolados/pass-through;
- merge/flatten e duplicaÃ§Ã£o;
- camadas sem relevo e documentos importados;
- exportaÃ§Ã£o de imagem plana, preservando o Heightfield no documento editÃ¡vel.

NÃ£o se deve presumir que o blend mode RGBA possa ser reaproveitado como regra fÃ­sica de volume.

## 5. Telemetria: o nÃºmero atual de memÃ³ria nÃ£o Ã© memÃ³ria fÃ­sica total

A mÃ©trica atual soma \`active_tile_count()\` e \`allocated_bytes()\` das grids das layers e reporta o total apÃ³s recomposiÃ§Ã£o.

Ela nÃ£o contabiliza:
- snapshots antigos ainda retidos por undo/redo;
- backings RGBA duplicados por COW;
- scratch grid, base snapshot e estruturas da pincelada ativa;
- \`StrokeInkLedger\` e os planos \`opacity_planes\`;
- grupos isolados, buffers de composiÃ§Ã£o e demais temporÃ¡rios;
- overhead de mapas, Arc/Vec e capacidade retida.

Por outro lado, somar bytes lÃ³gicos de grids nÃ£o equivale a contar buffers fÃ­sicos Ãºnicos quando hÃ¡ COW compartilhado. Um Heightfield exige contabilidade por backing real, nÃ£o apenas \`tile_count Ã— bytes_por_tile\`.

A telemetria atual, portanto, nÃ£o pode ser usada sozinha para aprovar um orÃ§amento de memÃ³ria para Heightfield.

## 6. DecisÃµes que ainda nÃ£o devem ser tomadas

Esta auditoria **nÃ£o escolhe** f16, f32, um plano sidecar, SoA/AoS, alocaÃ§Ã£o inline/boxed, nem um algoritmo de combinaÃ§Ã£o do relevo.

As seguintes propriedades precisam ser especificadas e testadas primeiro:

1. **Unidade e significado fÃ­sico:** o valor Ã© altura absoluta, espessura relativa, depÃ³sito normalizado ou outro estado? Qual faixa, unidade e precisÃ£o sÃ£o necessÃ¡rias?
2. **AcumulaÃ§Ã£o:** sobreposiÃ§Ã£o na mesma pincelada, pinceladas sucessivas, secagem, viscosidade e esgotamento de tinta devem produzir que resultado?
3. **Material:** Ã³leo pode acumular relevo; o que fazem lÃ¡pis, nanquim, aquarela, smudge, blur e borracha com uma superfÃ­cie existente?
4. **RepresentaÃ§Ã£o:** precisÃ£o f16/f32, sparsity, tiles vazios, canais auxiliares, copy-on-write e alocaÃ§Ã£o precisam ser comparados sob a mesma carga.
5. **ComposiÃ§Ã£o:** como superfÃ­cie, cor, cobertura e iluminaÃ§Ã£o se relacionam em layers, grupos, mÃ¡scaras, clipping, opacity e flatten?
6. **PersistÃªncia:** qual Ã© o contrato de migraÃ§Ã£o, integridade, salvamento atÃ´mico e recuperaÃ§Ã£o de documentos antigos?
7. **HistÃ³rico:** como snapshot/undo/redo compartilha altura, como limita memÃ³ria e quando libera backings?

## 7. PrÃ³xima bateria de evidÃªncias

Antes da arquitetura final, o benchmark deve comparar candidatos equivalentes, mantendo as mesmas cenas e resultados visuais:

- f16 versus f32 para erro de quantizaÃ§Ã£o, estabilidade de acumulaÃ§Ã£o e custo de render;
- plano de altura separado versus canais acoplados ao tile de cor;
- armazenamento inline versus boxed/indireto e polÃ­tica COW;
- 1, 4, 16, 64 e 256 tiles ativos, com stroke e histÃ³rico de atÃ© 50 entradas;
- custo de cÃ³pia, detach, leitura, escrita, dirty-region, recomposiÃ§Ã£o e memÃ³ria mÃ¡xima;
- serializaÃ§Ã£o, tamanho do arquivo, tempo e pico de memÃ³ria em documentos com diferentes densidades de pintura;
- equivalÃªncia visual e determinismo com strokes de mesma trajetÃ³ria, diferentes taxas de eventos, simetria, pressÃ£o e sobreposiÃ§Ã£o;
- undo/redo, cancelamento, close/reopen, merge/flatten, crash/recovery e documentos legados.

Os resultados devem incluir mediana e dispersÃ£o, memÃ³ria total e por backing, hashes/diffs de imagem e de altura, nÃºmero de tiles tocados, bytes copiados, detachments COW e custos de serializaÃ§Ã£o.

## 8. Resultado desta etapa

A evidÃªncia atual confirma que o Aladyn tem **relevo Ã³ptico transitÃ³rio**, nÃ£o um volume de tinta persistente.

A infraestrutura de sparse tiles e COW oferece uma fundaÃ§Ã£o reaproveitÃ¡vel, mas o estado de altura ainda nÃ£o atravessa o ciclo completo de layer â†’ history â†’ serialization â†’ composition. O ledger atual tambÃ©m tem um custo de memÃ³ria elevado por armazenar planos grandes inline num HashMap.

A prÃ³xima etapa correta Ã© benchmarkar alternativas de representaÃ§Ã£o e ciclo de vida com cenÃ¡rios de pintura e histÃ³rico, sem alterar ainda o caminho de produÃ§Ã£o. A arquitetura serÃ¡ escolhida somente depois que precisÃ£o, memÃ³ria, CPU, composiÃ§Ã£o e persistÃªncia forem medidos em conjunto.
