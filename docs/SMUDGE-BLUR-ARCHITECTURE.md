# Smudge e Blur — benchmark, arquitetura e validação

## Escopo

Esta nota registra a comparação de código-fonte entre a implementação de referência e o Aladyn, as decisões adotadas no motor Rust e os critérios que ainda precisam de medição visual/performance. A referência foi consultada somente por arquivos de implementação e testes executáveis; documentação, README, roadmap e comentários de projeto não foram usados como evidência.

## Evidência observada na referência

### Smudge

Arquivos de implementação examinados:

- `engine/core/engines/SmudgeEngine.hpp`
- `engine/core/engines/SmudgeEngine.cpp`
- `engine/core/engines/SmearPatch.hpp`

Testes-fonte examinados:

- `tests/test_smudge_smear.py`
- `tests/test_smudge_source_snapshot.py`
- `tests/native/smudge_source_snapshot.cpp`

O estado carregado pelo Smudge é um patch espacial RGBA, não uma cor média única. Cada célula conserva uma posição relativa ao centro do pincel; a representação usa RGB pré-multiplicado por alpha. O patch acompanha o movimento, cresce preservando a área sobreposta e é mantido durante o stroke. A deposição é normalizada pela distância percorrida, usando espaçamento de referência proporcional ao diâmetro. A reposição do patch em direção aos pixels sob o pincel controla a retenção/captura de pigmento.

Os testes executáveis da referência cobrem, entre outros comportamentos, primeiro contato sem alteração, tap sem movimento, transporte de linha fina, região de cor uniforme como ponto fixo, variação de espaçamento, Alpha Lock, seleção e cancelamento/undo. O harness de snapshot compara cenas transladadas entre tiles e os dois sentidos do traço para detectar dependência de ordem.

### Blur

Arquivos de implementação examinados:

- `engine/core/engines/BlurEngine.hpp`
- `engine/core/engines/BlurEngine.cpp`
- `engine/core/engines/BlurScratch.hpp`
- `engine/core/engines/BlurredRegion.hpp`

A implementação usa convolução Gaussiana separável em duas passagens, horizontal e vertical. Cada dab captura uma região-fonte antes de escrever, com margem suficiente para o kernel. A região borrada lê esse snapshot imutável, evitando dependência da ordem em que os pixels de saída são visitados. Os buffers temporários são mantidos na instância do material e reutilizados nos dabs seguintes. A mistura usa o movimento relativo ao espaçamento de referência; Alpha Lock e seleção limitam a escrita.

## Problemas identificados no Aladyn antes desta alteração

1. `BrushEngine::rasterize_dab_at_stroke_distance` criava um `MaterialFactory::create(...)` a cada dab. Assim, Smudge perdia seu reservatório/memória de movimento entre carimbos, e os buffers de Blur eram descartados a cada chamada.
2. O Smudge anterior mantinha um reservatório 64×64 e capturava apenas o primeiro contato. Como o motor recriava o material a cada dab, essa captura era imediatamente perdida.
3. O Blur anterior reduzia a resolução por média de área e fazia upscale bilinear; não era uma convolução Gaussiana.
4. O Blur anterior podia ler `ctx.base_grid`, que representa a camada anterior ao stroke inteiro. Isso congelava a origem para os dabs seguintes, em vez de capturar o estado atualizado a cada dab.

## Arquitetura adotada no Aladyn

### Ciclo de vida

- `ActiveStrokeSession` possui uma `BrushMaterialSession` por trilha de simetria.
- A sessão cria uma instância do motor material apenas quando a trilha recebe o primeiro dab válido.
- O ciclo é `on_begin_stroke` → vários `render_dab` → `on_end_stroke`.
- `end_stroke` fecha as sessões antes do commit; `cancel_stroke` fecha e descarta as sessões antes de restaurar o snapshot COW.
- Óleo contínuo mantém seu renderer especializado por trilha; os demais materiais usam a nova sessão persistente.

### Smudge

- Patch espacial dinâmico, indexado pelo deslocamento inteiro de cada pixel em relação ao centro do dab.
- RGB pré-multiplicado por alpha; células ainda não capturadas usam estado sentinela.
- O primeiro contato constrói o patch sem inventar pigmento.
- Dabs seguintes depositam o conteúdo transportado e repõem o patch em direção ao pixel atual.
- Deposição normalizada pela distância, com referência de 0,08 diâmetro e limite por amostra.
- Alpha Lock preserva alpha e não pinta pixels transparentes; seleção limita captura e escrita.
- A sessão persiste separadamente por trilha de simetria, evitando que as cópias do pincel compartilhem o mesmo patch.

### Blur

- Kernel Gaussiano 1D aplicado separadamente nas direções horizontal e vertical.
- Cada dab copia do grid corrente a região de origem expandida pelo suporte do kernel antes de qualquer escrita.
- A passagem horizontal alimenta a passagem vertical; a saída é armazenada em scratch e só então misturada na região de cobertura.
- RGB é filtrado em espaço pré-multiplicado; alpha é calculado separadamente para evitar halos em bordas transparentes.
- O movimento normaliza a mistura acumulada entre dabs; `blurStrength` controla a intensidade da mistura.
- Os buffers são reutilizados pela sessão e liberados ao final se ultrapassarem o limite de retenção.
- O controle da interface foi renomeado para **Escala do Kernel (×)**: o intervalo 1–5 é um multiplicador relativo ao raio da ponta, não uma medida absoluta em pixels. O raio efetivo do kernel é limitado pelo motor.

## Validação automatizada atual

Engine Rust:

- Sessão persistente de material pelo caminho `BrushEngine`.
- Smudge: primeiro contato sem alteração, transporte de marca fina e região plana como ponto fixo.
- Integração do facade: uma sessão Smudge permanece ativa entre amostras de ponteiro e o pigmento transportado é commitado na camada.
- Blur: simetria do kernel Gaussiano, propagação de borda maior com escala maior, força zero sem alteração, Alpha Lock e snapshot atualizado por dab.

Última execução completa do crate:

- 45 testes unitários do crate.
- 32 testes de fundação.
- 3 testes de caminho/depleção do stroke.
- 80 aprovados, nenhum falhou.

## Próxima matriz de benchmark visual

A validação automatizada confirma propriedades locais do algoritmo; ela não substitui a comparação visual no executável Release. A próxima sessão deve usar documento descartável e cenas determinísticas, sem pintar sobre o documento de demonstração.

| Cena | Smudge | Blur |
|---|---|---|
| Linha fina escura sobre fundo claro | Transporte, espessura e continuidade | Transição simétrica sem viés |
| Duas cores em fronteira vertical | Mistura e captura entre cores | Perfil de difusão e largura da transição |
| Região plana de cor única | Invariância, sem deriva | Invariância de regiões constantes |
| Pixels sem alpha nas bordas | Não criar pigmento/color bleed indevido | Alpha e RGB sem halo |
| Seleção e Alpha Lock | Não sair da seleção, conservar alpha | Não escrever fora da seleção, conservar alpha |
| Espaçamento 0,04 / 0,08 / 0,20 do diâmetro | Comparar comprimento/volume de transporte | Comparar acumulação por distância |
| Tamanho pequeno / médio / grande | Estabilidade do patch e memória | Perfil do kernel, tempo por dab e scratch |
| Stroke cancelado / undo | Reverter pixels e descartar patch | Reverter pixels e descartar buffers |

Registrar por caso: preset completo, tamanho, pressão, spacing, velocidade, número de dabs, hash/buffer RGBA, área danificada, tempo acumulado e captura visual. Alterar uma variável por execução.

## Limites ainda abertos

- Ainda é necessária inspeção manual do resultado no Release com documento de teste descartável.
- Os coeficientes de retenção/captura do Smudge e a resposta do kernel precisam de ajuste por benchmark visual, não por preferência subjetiva.
- O custo do Blur deve ser medido em tamanhos de ponta representativos; a convolução separável reduz o custo relativo ao kernel 2D, mas continua proporcional à área da região e ao diâmetro do kernel.
- Não houve validação de pressão física/tilt de caneta nesta etapa.

## Harness rasterizado determinístico — execução v1.0.0 (2026-11-30)

### Execução reproduzível

O runner está em crates/aladyn-engine/examples/smudge_blur_benchmark.rs. Executar da raiz do workspace:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling --example smudge_blur_benchmark -- artifacts/smudge-blur-benchmark

O runner utiliza a cadeia de produção BrushEngine::build_dabs_for_sample + BrushEngine::rasterize_dab_with_material_session_at_stroke_distance e uma BrushMaterialSession persistente durante cada trajetória. O cenário-base é semeado antes da medição e clonado com COW para cada repetição. Geração de dabs, rasterização e finalização da sessão são cronometradas separadamente. Cada caso executa uma repetição de aquecimento e cinco repetições medidas.

### Matriz

- Canvas de 256 × 192 pixels.
- Cinco cenas: linha fina, fronteira de duas cores no sentido esquerda→direita, a mesma fronteira no sentido inverso, campo de cor uniforme e borda entre pigmento opaco e transparência.
- Nove variantes Smudge: baseline; mistura baixa/alta; captura baixa/alta; alongamento baixo/alto; spacing denso/esparso.
- Nove variantes Blur: baseline; escala de kernel mínima/máxima; intensidade baixa/máxima; spacing denso/esparso; ponta pequena/grande.
- Cada variante altera somente um parâmetro em relação ao baseline do material.

Total: 5 cenas × 9 variantes × 2 materiais = 90 combinações. As execuções repetidas precisam gerar buffers RGBA byte a byte idênticos; hash sozinho não é usado como substituto da comparação do buffer.

### Artefatos

artifacts/smudge-blur-benchmark/ recebe:
- smudge-blur-report.json: metadados, parâmetros, métricas de cena, amostras de tempo e hashes.
- smudge-blur-results.csv: uma linha por combinação.
- source__*.rgba e source__*.bmp: fixtures de entrada.
- smudge__*__*.rgba / blur__*__*.rgba: buffers RGBA de saída sem perda.
- smudge__*__matrix.bmp / blur__*__matrix.bmp: montagens comparativas; quatro prévias PNG foram exportadas nesta execução para inspeção auxiliar.

### Métricas e invariantes

O runner registra geração da trajetória, número de dabs, mediana de rasterização, mediana por dab, finalização da sessão, hash FNV-1a64 do RGBA de origem/saída, pixels alterados, retângulo e área de dano, pixels que ganharam/perderam alpha, pixels transparentes com RGB residual, invariância do campo uniforme, largura da transição 10–90% e massa de escurecimento da linha fina.

Resultado final desta execução Release:
- 90/90 combinações determinísticas; nenhuma divergência entre buffers repetidos.
- Campo uniforme: zero pixels alterados em todas as variantes.
- Transparência: zero pixels de saída com alpha zero e RGB não nulo em todas as variantes.
- A primeira execução detectou RGB residual quando o alpha em ponto flutuante era positivo, mas arredondava para u8 zero. O problema ocorria no SmudgeMaterial::to_straight e em BlurMaterial::mix_pixel. Ambos agora zeram RGB quando o alpha final quantizado é zero.
- Regressões adicionadas: quantized_zero_alpha_clears_unpremultiplied_rgb e quantized_zero_alpha_clears_rgb_after_blur_mix.

### Resultados de tempo — referência local, Release, sem UI/IPC

Medianas sobre as 45 combinações de cada ferramenta:
- Smudge: 6,0292 ms por trajetória, 63,658 µs por dab.
- Blur: 20,9754 ms por trajetória, 436,987 µs por dab.

No baseline de fronteira de duas cores, Smudge levou 6,1732 ms (95 dabs) e Blur 20,9997 ms (48 dabs). O Blur não é diretamente comparável ao Smudge apenas pelo tempo total: cada material gera quantidade de dabs e área de processamento diferentes.

Sensibilidade observada no Blur (mediana sobre as cinco cenas):
- Kernel mínimo: 14,397 ms; kernel máximo: 53,366 ms.
- Ponta de 12 px: 3,719 ms; ponta de 72 px: 44,746 ms.
- Spacing denso: 41,507 ms; spacing esparso: 8,815 ms.
- Intensidade baixa/máxima: 20,898 / 21,105 ms; o custo de convolução permanece quase igual porque a intensidade altera a mistura final, não elimina as duas passagens.

Sensibilidade observada no Smudge (mediana sobre as cinco cenas):
- Baseline: 6,014 ms.
- Spacing denso/esparso: 8,814 / 1,924 ms.
- Na fronteira L→R, mistura baixa/máxima resultou em transição 10–90% de 79,470 / 12,072 px, contra 15,858 px no baseline. A resposta é mensurável e coerente com a extensão da mistura; ainda não é uma decisão de calibração.
- Fronteira percorrida nos sentidos opostos: largura 15,8579 / 15,8726 px (diferença relativa de 0,092%). Blur: 20,7152 px em ambos os sentidos.

Os tempos são da CPU local e incluem apenas rasterização dos dabs e end_stroke; excluem semeadura da cena, construção da trajetória, readback RGBA, hashing, escrita de arquivos, UI, IPC e apresentação. São uma linha de base desta máquina, não uma garantia de FPS ou latência de caneta. Memória interna dos buffers de scratch ainda não é medida separadamente.

### Decisão após a primeira evidência

Não alterar os coeficientes de retenção/captura do Smudge nem a função Gaussiana do Blur apenas por preferência visual. O baseline já demonstra resposta direcional estável e os controles alteram a saída. O custo do Blur cresce de forma relevante com kernel, diâmetro e quantidade de dabs; a próxima otimização deve ser direcionada por perfil de CPU e medida separadamente, mantendo os mesmos fixtures, hashes e invariantes. A avaliação visual de acabamento no Release e a validação com caneta física continuam pendentes.
## Profiling interno e redução do plano horizontal — execução v1.1.0 (2026-11-30)

### Instrumentação opt-in

O profiling por estágio é compilado somente com a feature material-profiling. Sem ela, os campos de perfil, as chamadas a Instant e o snapshot de profiling não entram no material normal. O target do exemplo declara essa feature como requisito explícito.

Comando:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling --example smudge_blur_benchmark -- artifacts/smudge-blur-profile

O relatório JSON contém blur_profile em cada combinação de Blur e null nas combinações Smudge. blur-stage-profile.csv mantém uma linha por caso Blur, com mediana de preparação/pesos, snapshot, convolução horizontal, convolução vertical, mistura/escrita, diferença não atribuída, crescimento de capacidade, pico e memória retida após end_stroke.

A instrumentação foi testada em duas configurações:
- Build padrão, sem a feature: 47 testes unitários + 32 fundação + 3 trajetória = 82/82.
- Build com material-profiling: 48 unitários + 32 fundação + 3 trajetória = 83/83.
- cargo check --lib padrão passou. A feature não é requisito para compilar o motor normal.

### Evidência que motivou a mudança

No perfil instrumentado anterior à otimização, para o baseline Blur (48 dabs), a mediana da trajetória foi 21,225 ms:
- Preparação e pesos: 0,079 ms.
- Snapshot da região-fonte: 3,858 ms.
- Convolução horizontal: 7,181 ms.
- Convolução vertical: 4,185 ms.
- Mistura/escrita/dano: 5,995 ms.
- Diferença não atribuída: aproximadamente 0,016 ms.

No kernel máximo, a horizontal chegava a 29,633 ms de uma trajetória de 51,803 ms. A convolução horizontal era, portanto, o maior alvo comprovado; o custo da preparação de pesos era pequeno.

### Alteração arquitetural

O snapshot permanece expandido em X e Y pelo suporte Gaussiano. Isso é necessário porque:
- A passagem horizontal precisa ler os pixels vizinhos à esquerda e à direita.
- A passagem vertical precisa receber resultados horizontais de todas as linhas dentro do suporte Y.

O cálculo horizontal, porém, só produz valores nas colunas que a passagem vertical realmente consome: as colunas de output_bounds. Antes, o código calculava e armazenava horizontalmente também as colunas do halo X, embora nenhuma delas fosse lida pela passagem vertical.

A mudança:
- source continua armazenando a região-fonte expandida completa.
- horizontal passa a ter output_width × source_height amostras, em vez de source_width × source_height.
- A convolução horizontal lê a vizinhança completa no snapshot, mas escreve somente nas colunas de saída.
- A convolução vertical lê o buffer horizontal compactado usando output_width como stride.
- A região de snapshot, kernel, pesos, mistura e escrita final não foram alterados.

Isso remove trabalho horizontal que não produzia pixels observáveis e também reduz o plano scratch persistente.

### Comparação Release antes/depois

A comparação usa a mesma matriz, os mesmos dabs e a mesma instrumentação, com um output directory separado para cada versão.

| Variante | Render antes | Render depois | Redução |
|---|---:|---:|---:|
| Baseline | 21,225 ms | 19,015 ms | 10,4% |
| Kernel mínimo | 14,277 ms | 13,908 ms | 2,6% |
| Kernel máximo | 51,803 ms | 38,224 ms | 26,2% |
| Spacing denso | 41,484 ms | 37,536 ms | 9,5% |
| Ponta grande | 45,484 ms | 40,260 ms | 11,5% |

Convolução horizontal:
- Baseline: 7,181 → 5,326 ms (-25,8%).
- Kernel máximo: 29,633 → 16,077 ms (-45,7%).
- Spacing denso: 14,125 → 10,506 ms (-25,6%).
- Ponta grande: 18,925 → 13,842 ms (-26,9%).

Scratch:
- Baseline: 208,3 → 185,4 KiB (-11,0%).
- Kernel máximo: 339,0 → 271,0 KiB (-20,1%).
- Ponta grande: 973,7 → 879,0 KiB (-9,7%).

A capacidade retida após end_stroke permaneceu igual ao pico para os casos medidos, confirmando que os buffers ordinários continuam reutilizáveis. O número mediano de crescimentos de capacidade permaneceu igual entre as versões (4 para baseline/kernel máximo e 7 para ponta grande). O crescimento extra da ponta grande ocorre quando a trajetória sai da borda, onde a ROI inicialmente truncada é menor, e alcança uma região com área completa.

Para o baseline, o tamanho pedido ao plano horizontal passou de 4.225 para 3.055 amostras. No kernel máximo, de 7.569 para 4.089. O source snapshot permaneceu integral.

### Equivalência visual / raster

A matriz otimizada foi comparada:
1. Com a execução instrumentada anterior à mudança.
2. Com a primeira execução não instrumentada, que estabeleceu o baseline RGBA.

Resultados:
- 90/90 hashes RGBA idênticos em relação ao relatório instrumentado anterior.
- 90/90 arquivos RGBA idênticos byte a byte.
- 90/90 hashes também idênticos ao primeiro benchmark não instrumentado.
- Zero falhas de determinismo.
- Campo uniforme continua com zero pixels alterados.
- Zero pixels transparentes com RGB residual.

A mudança é, portanto, uma redução do trabalho intermediário sem alteração observável do buffer rasterizado nos cenários testados.

### Estado e próximo alvo

O perfil pós-otimização ainda mostra snapshot, convolução vertical e mistura/escrita como custos relevantes. Não foram alterados pesos, sigma, kernel, força, espaçamento nem coeficientes de mistura. A próxima investigação deve concentrar-se na leitura do snapshot (SparseTileGrid::read_pixel) e no ciclo de mistura/escrita, preservando a mesma matriz e os mesmos hashes. Qualquer otimização posterior deve manter a comparação byte a byte e a medição opt-in.
## Snapshot por tiles, baseline final e experimentos descartados (2026-11-30)

### Segunda otimização aprovada: snapshot por tiles

O perfil anterior mostrou que snapshot_source ainda chamava SparseTileGrid::read_pixel por pixel. A versão aprovada percorre a região expandida em blocos de TILE_SIZE: resolve cada tile uma vez, lê sua view e copia trechos contíguos de linha para o buffer source. Tiles não alocados preenchem o trecho com BlurSample::default().

O snapshot continua expandido em X e Y pelo suporte Gaussiano. O algoritmo de convolução e a origem de cada dab permanecem inalterados. A passagem horizontal ainda usa o halo X completo; a passagem vertical continua lendo o suporte Y completo. Isso é independente da compactação do buffer horizontal já descrita na seção anterior.

Teste de equivalência: tilewise_snapshot_matches_pixel_reads_across_allocated_and_missing_tiles, que compara a amostra pré-multiplicada de cada posição com SparseTileGrid::read_pixel, em uma grade de 256 × 256 com tiles alocados e ausentes.

### Resultado Release final da implementação aprovada

Comando de reprodução:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling --example smudge_blur_benchmark -- artifacts/smudge-blur-profile-final

A execução final mantém a versão 1.1.0 do runner, com uma repetição de aquecimento e cinco medições por combinação. O relatório está em artifacts/smudge-blur-profile-final/.

Baseline Blur (48 dabs), medianas dos cinco cenários:
- Primeira versão perfilada: 21,225 ms por trajetória.
- Após compactar o plano horizontal: 19,015 ms.
- Após snapshot por tiles: 15,232 ms na primeira execução aprovada.
- Reexecução final da mesma implementação: 15,475 ms.

A reexecução final é a referência registrada para a implementação entregue. A diferença de 1,6% em relação à execução aprovada anterior representa variação entre execuções da mesma versão; os buffers foram idênticos.

Estágios do baseline final:
- Preparação e pesos: 0,065 ms.
- Snapshot da região-fonte: 0,429 ms.
- Convolução horizontal: 5,120 ms.
- Convolução vertical: 3,985 ms.
- Mistura/escrita/dano: 5,922 ms.
- Tempo externo de rasterização: 15,475 ms; as medianas de cada estágio são calculadas separadamente e, por isso, sua soma pode diferir ligeiramente da mediana externa.

Comparado ao primeiro perfil, o snapshot caiu de 3,858 ms para 0,429 ms (-88,9%). A convolução horizontal passou de 7,181 ms para 5,120 ms (-28,7%). O tempo total caiu de 21,225 ms para 15,475 ms (-27,1%).

Scratch do baseline: pico e retenção após end_stroke em 185,4 KiB, contra 208,3 KiB no primeiro perfil (-11,0%). O kernel máximo retém 271 KiB e a ponta de 72 px retém 879 KiB; esses buffers permanecem reutilizáveis na sessão e são liberados quando excedem o limite de retenção.

### Equivalência da implementação final

A execução final foi comparada com a execução aprovada do snapshot por tiles e com o primeiro benchmark não instrumentado:
- 90/90 hashes iguais em relação à versão aprovada.
- 90/90 buffers RGBA completos iguais byte a byte em relação à versão aprovada.
- 90/90 hashes iguais ao benchmark original não instrumentado.
- Zero falhas de determinismo.
- Zero falhas de invariância do campo uniforme.
- Zero RGB residual em pixels com alpha zero.

A versão final é a composição de duas otimizações aprovadas: buffer horizontal restrito às colunas de saída e snapshot por tiles. Não contém a experiência de gravação em lote descrita abaixo.

### Experimentos de otimização descartados

Cache completo de RGBA original: foi testado um segundo plano com os bytes RGBA sem transformação, para reutilizar o pixel original durante a mistura e evitar outra leitura da grade. A pequena redução na etapa de mistura não compensou o custo do segundo plano e da cópia durante o snapshot; o tempo total piorou. O vetor adicional foi removido. A implementação aprovada mantém somente o scratch pré-multiplicado original.

Gravação de pixels agrupada por tile/linha: foi testado um buffer temporário de pixels alterados, com uma consulta mutável ao tile por segmento horizontal. A matriz manteve 90/90 buffers idênticos, mas a mediana do tempo total piorou entre 0,3% e 4,1% conforme a variante; a etapa de mistura/escrita também não apresentou ganho consistente. O custo de preparar e percorrer o lote anulou a economia de consultas. O buffer temporário, os contadores e o caminho agrupado foram removidos. A gravação por pixel da implementação aprovada foi restaurada.

Os relatórios das experiências foram preservados para auditoria em:
- artifacts/smudge-blur-profile-source-cache/
- artifacts/smudge-blur-profile-tile-batched/

Eles são evidência de hipóteses testadas e rejeitadas, não benchmarks da implementação entregue.

### Validação final do crate

- Build com material-profiling: 49 testes unitários + 32 de fundação + 3 de trajetória = 84/84.
- Build padrão, sem material-profiling: 48 testes unitários + 32 de fundação + 3 de trajetória = 83/83.
- cargo check --lib padrão: aprovado.
- cargo check --example smudge_blur_benchmark --features material-profiling: aprovado.
- rustfmt nos arquivos alterados: aprovado.
- git diff --check: aprovado; apenas avisos já existentes de normalização LF/CRLF.

O profiling segue opt-in. A compilação normal do motor não inclui os cronômetros. A inspeção visual no executável Release e a validação com caneta física permanecem pendentes.

## Revalidação após recuperação da implementação (2026-11-30)

### Correção estrutural

A inspeção posterior aos experimentos encontrou duas implementações de `IBrushMaterialEngine` para `BlurMaterial` no mesmo arquivo. A primeira continha o caminho aprovado (snapshot por tiles, plano horizontal compacto, etapas de profiling e mistura por pixel); a segunda era um bloco legado duplicado, com a assinatura antiga da convolução horizontal. Foi removido somente o segundo bloco, preservando o módulo de testes. A contagem final é uma implementação do trait.

Não foram encontrados resíduos dos experimentos descartados (`PendingPixel`, `pending_writes`, `source_rgba`, `to_straight_pixel` ou `blur_tile_write`).

### Gates após a recuperação

- `cargo test --features material-profiling`: 84/84 (49 unitários + 32 fundação + 3 trajetória).
- `cargo test` padrão: 83/83 (48 unitários + 32 fundação + 3 trajetória).
- `cargo check --lib`: aprovado.
- `cargo check --example smudge_blur_benchmark --features material-profiling`: aprovado.
- `rustfmt --check --edition 2021 crates/aladyn-engine/src/brush/materials/blur.rs`: aprovado.
- `git diff --check`: aprovado, com avisos de normalização LF/CRLF do worktree.

**Nota de escopo da formatação:** `cargo fmt --check` no crate inteiro apontou diferenças de formatação em vários outros arquivos Rust já modificados no worktree. Nenhuma formatação em lote foi aplicada. O arquivo Blur foi formatado e verificado isoladamente. Esta checagem substitui a afirmação anterior de que todos os arquivos Rust alterados passaram por uma única checagem global de formatação.

### Rebenchmark Release e equivalência

Comando:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling --example smudge_blur_benchmark -- artifacts/smudge-blur-profile-recovered

Relatório: `artifacts/smudge-blur-profile-recovered/`.

- 90/90 buffers de saída RGBA (45 Smudge + 45 Blur) idênticos por SHA-256 à execução final anterior.
- 5/5 imagens RGBA de entrada das cenas também idênticas.
- Zero diferenças de conteúdo nos buffers.
- Invariante de campo uniforme: PASS.
- Integridade RGB em pixels transparentes: PASS.

A mediana entre os cinco cenários de baseline Blur nesta reexecução foi 15,6797 ms, contra 15,4751 ms na execução final anterior (+1,32%). Medianas de estágio: snapshot 0,4616 ms (+7,70%); horizontal 5,2113 ms (+1,79%); vertical 4,0204 ms (+0,89%); mistura/escrita 5,9407 ms (+0,32%). O scratch de baseline permaneceu em 189.856 bytes, tanto no pico quanto após `end_stroke`. A variação total de 1,32% está dentro da oscilação entre execuções já observada na mesma implementação; não altera a equivalência raster nem constitui evidência de ganho adicional.

### Estado de entrega

A implementação recuperada passou pelos testes, checks de compilação e equivalência de 90 buffers. As duas otimizações aprovadas permanecem: plano horizontal compacto e snapshot por tiles. Experimentos de cache RGBA e escrita agrupada continuam rejeitados. Ainda faltam inspeção visual no executável Release e validação com caneta física; benchmarks nativos não substituem essas verificações.


## Smudge: comparação de arquitetura e transporte subpixel (2026-11-30)

### Referência consultada e decisões de arquitetura

A inspeção foi restrita aos arquivos-fonte das implementações Rust e TypeScript de Smudge e Blur do projeto de referência. A implementação de Smudge da referência usa um reservatório RGBA fixo de 64 × 64 em coordenadas normalizadas do pincel, com leitura e deposição bilineares. O fluxo tem duas passagens: deposita o reservatório no canvas e, em seguida, absorve tinta do canvas de volta ao reservatório. As versões Rust e TypeScript não são idênticas: por exemplo, a passagem de deposição Rust não inclui `dab.opacity` na ponderação, enquanto a versão TypeScript inclui. Essa divergência é um motivo adicional para não transplantar o algoritmo sem uma especificação de comportamento própria.

O Blur da referência usa uma pirâmide de redução por filtro de área e ampliação bilinear. O motor atual mantém a convolução Gaussiana separável, com snapshot do estado vivo do canvas a cada dab. Não foi feita substituição do Blur pela pirâmide: são operadores diferentes e a equivalência visual e temporal não foi demonstrada para essa troca.

A decisão para Smudge foi preservar o patch dinâmico em resolução de pixel do motor atual, em vez de reduzir o reservatório a 64 × 64. O patch dinâmico preserva detalhes espaciais finos; a interpolação bilinear foi aplicada à leitura do patch, não à redução de sua resolução. A matemática permanece em RGBA pré-multiplicado para evitar halos nas bordas transparentes.

### Evidência do problema de transporte inteiro

Antes da mudança, cada dab arredondava seu centro e endereçava o patch por `px - round(dab.x)` e `py - round(dab.y)`. Duas posições do pincel separadas por apenas 0,02 px, mas em lados opostos do limite de arredondamento, podiam deslocar o patch em um pixel inteiro.

A caracterização foi feita no raster nativo: uma linha escura fina era carregada no primeiro contato, removida do canvas e depositada por um segundo dab. O centro de massa da tinta transportada era medido em duas execuções, com o segundo dab em x = 80,49 e x = 80,51. O teste `fractional_dab_motion_translates_carried_patch_without_integer_step` agora exige que a diferença do centro de massa seja positiva e inferior a 0,1 px para esse deslocamento de 0,02 px. Isso verifica o resultado rasterizado, não apenas a interpolação isolada.

### Implementação aprovada

- `PatchBilinearTransform` calcula uma vez por dab a fase fracionária, os deslocamentos de célula, os quatro pesos e sua soma.
- `SmearPatch::sample_bilinear` usa um caminho rápido de quatro leituras diretas quando as amostras estão dentro do patch e inicializadas. Nas bordas ou em células não inicializadas, usa o fallback que descarta amostras inválidas e renormaliza os pesos restantes.
- A leitura do patch permanece imutável durante a passagem de rasterização. As atualizações de refill são armazenadas em um vetor reutilizável e aplicadas somente depois que todos os pixels do dab foram rasterizados. Isso evita que um pixel já atualizado influencie a amostragem de seu vizinho no mesmo dab.
- A reserva do vetor de atualizações acompanha a capacidade do patch; o vetor é limpo no início do dab e no reset do ciclo de vida.
- O primeiro contato continua sem depositar tinta. A sessão persistente e seu ciclo `begin → render → end` não foram substituídos.

O teste `bilinear_patch_sampling_preserves_color_across_transparent_alpha` interpola uma amostra vermelha opaca com uma amostra transparente e confirma que a cor resultante continua vermelha, com alpha 128, sem produzir uma franja escura. Também permanecem os testes de transporte de linha fina, campo uniforme, primeiro contato e canonicalização de RGB com alpha quantizado a zero.

### Benchmark Release e equivalência

Execução final:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --features material-profiling --example smudge_blur_benchmark -- artifacts/smudge-blur-profile-subpixel-candidate

O relatório e os buffers estão em `artifacts/smudge-blur-profile-subpixel-candidate/`. A matriz contém 90 combinações (45 Smudge e 45 Blur), com uma execução de aquecimento e cinco medições por combinação.

Comparação com a implementação anterior registrada em `artifacts/smudge-blur-profile-recovered/`:

- As cinco imagens-fonte de entrada são idênticas.
- Smudge: 36/45 buffers de saída mudaram e 9/45 permaneceram idênticos. As diferenças são a alteração raster esperada do transporte subpixel.
- Blur: 45/45 buffers RGBA completos permanecem idênticos byte a byte.
- Falhas de determinismo: zero.
- Falhas da invariância do campo uniforme: zero.
- Pixels transparentes com RGB residual: zero.

Medianas do baseline calculadas sobre os cinco cenários:

| Material | Implementação anterior | Candidato | Variação |
|---|---:|---:|---:|
| Smudge | 6,0454 ms | 6,4881 ms | +7,32% |
| Blur | 15,6797 ms | 15,4489 ms | -1,47% |

A variação negativa do Blur é apenas temporal: seus 45 buffers são idênticos. Nas outras oito variantes de Smudge, a variação medida ficou entre +4,95% e +8,04%; no espaçamento denso, +5,57%. O custo adicional é, portanto, consistente com o trabalho da interpolação e da atualização diferida, e não um ganho de desempenho. O resultado foi aceito pela continuidade subpixel obtida, com esse custo explicitamente registrado.

Indicadores visuais quantitativos do Smudge baseline:

- Massa de escuridão da linha fina: 214.426,55 → 214.452,56 (+0,012%), mantendo praticamente a mesma quantidade de pigmento escuro.
- Largura de transição 10–90% na borda de duas cores: 15,86 → 17,27 px no sentido LTR (+1,41 px); 15,87 → 17,55 px no sentido RTL (+1,67 px). A interpolação suaviza discretamente a borda.
- Campo uniforme: zero pixels alterados nas duas versões.
- Cena de borda transparente: pixels com alpha adicionado 2.798 → 2.797; nenhum pixel teve alpha removido e não houve vazamento de RGB em pixels transparentes.

### Decisão e limites da validação

Fica aprovada a combinação: patch dinâmico de resolução de pixel + leitura bilinear subpixel + refill diferido + RGBA pré-multiplicado. Não foi adotado o reservatório fixo 64 × 64 da referência, pois a arquitetura atual preserva maior detalhe espacial; a referência serviu como evidência para a interpolação, não como código a copiar. O Blur Gaussiano separável e o snapshot por tiles permanecem como estavam.

A bateria final após essas alterações passou com 51 testes unitários + 32 de fundação + 3 de trajetória (86/86) com profiling, e 50 + 32 + 3 (85/85) sem profiling. `cargo check --lib`, o check do exemplo com profiling, `rustfmt --check` isolado de `smudge.rs` e `blur.rs`, e `git diff --check` também passaram. O crate inteiro ainda apresenta diferenças de formatação em outros arquivos modificados do worktree; nenhuma formatação global foi aplicada. Permanecem avisos do Git sobre normalização LF/CRLF e um aviso do Cargo sobre a dependência não utilizada `serde-wasm-bindgen` no manifesto; não foram alterados nesta etapa.

A inspeção visual no executável Release e a validação com caneta física continuam pendentes. O benchmark nativo demonstra continuidade e equivalência nos cenários instrumentados, mas não substitui essas verificações de uso real.


**Contrapartida de memória do refill diferido:** o vetor de atualizações reserva capacidade de pelo menos uma entrada por célula do patch. Cada entrada contém um `usize` e um `PremultipliedColor` de quatro `f32` (payload nominal de 24 bytes por entrada neste alvo de 64 bits), além dos 16 bytes por célula do patch principal. Essa reserva reduz realocações durante o stroke, mas aumenta a memória retida da sessão. O benchmark atual não mede o high-water de memória do Smudge; essa métrica deve ser instrumentada antes de validar pincéis de diâmetro muito grande.
