# Protocolo de demonstracao metrologica para Heightfield em tinta a oleo

- **Data:** 2026-12-02
- **Status:** protocolo de ensaio proposto; ainda nao executado
- **Decisao permitida:** solicitar demonstracao/emprestimo e avaliar dados
- **Decisao proibida nesta etapa:** compra, selecao definitiva ou integracao de producao

## 1. Objetivo e limites

Este protocolo transforma a comparacao metrologica em uma demonstracao reproduzivel com amostras reais de tinta a oleo, referencias rastreaveis e dados nativos preservados. A primeira demonstracao solicitada sera de um sensor confocal cromatico de linha, tomando o Micro-Epsilon CLI8500-7 como referencia comercial concreta. A tecnologia, e nao apenas esse modelo, continua em avaliacao. CSI/interferometria pode atuar como metodo independente de comparacao em regioes pequenas.

A pergunta central e: o instrumento mede a superficie livre real da tinta umida, com coordenadas XY e altura Z rastreaveis, nas combinacoes de pigmento, brilho, inclinacao, espessura e idade de filme que o Aladyn precisa representar?

Este documento e um plano, nao um relatorio de resultados. Nenhuma amostra real foi medida por um profilometro nesta etapa. Os valores de estudos anteriores, fixtures X3P e grids sinteticos nao sao resultados fisicos de tinta.

O protocolo complementa, mas nao substitui, **heightfield-oil-physical-calibration-protocol.md**. Aquele documento trata da transferencia de material, massa, volume, densidade, evaporacao e evolucao do filme. Este documento qualifica o sistema de medicao de topografia. Os dois conjuntos de evidencias devem permanecer separados e depois ser correlacionados.

## 2. Mensurando e definicoes que nao podem ser confundidas

O mensurando principal e o campo de altura da superficie livre:

**Z(x, y, t)**

- **x** e **y** pertencem a um referencial fisico fixo ao suporte.
- **Z** e a coordenada vertical da interface superior da tinta, relativa a um plano de referencia medido e identificado.
- **t** e o instante real de aquisicao. Em um sensor de linha, cada perfil possui seu proprio instante; um mapa sequencial nao e automaticamente uma fotografia instantanea.
- Pontos ausentes, saturados, ambiguos ou com multiplos retornos permanecem identificados como tais.

Separar explicitamente:
1. **Topografia da superficie livre:** geometria Z(x,y); mensurando primario do Heightfield.
2. **Espessura do filme:** distancia entre superficie superior e interface tinta/substrato; exige identificacao das duas interfaces ou outro metodo.
3. **Textura:** variacao em uma banda espacial definida; nao substitui altura assinada nem volume.
4. **Massa transferida:** grandeza gravimetrica independente; nao pode ser inferida apenas de uma imagem ou de um mapa sem densidade e controles.

O zero de altura nao sera presumido como a superficie do substrato. O plano de referencia deve ter identidade, medicao, incerteza e relacao geometrica documentadas.

## 3. Requisitos a congelar antes de comparar fornecedores

A demonstracao deve comecar com uma folha de requisitos assinada. Nao permitir que o fornecedor escolha limites depois de ver os resultados.

### 3.1 Resolucao lateral derivada da escala do Aladyn

O motor aceita documentos de 72 a 1200 DPI. O pitch fisico de um pixel e:

**pixel_pitch_um = 25400 / DPI**

No limite de 1200 DPI:

**pixel_pitch_um = 25400 / 1200 = 21.1667 um**

Como gate conservador de aquisicao, exigir pelo menos duas amostras ao longo de uma feicao com largura de um pixel fisico. Isso produz o limite provisorio:

- **sample_pitch_x_um <= 10.5833 um**
- **sample_pitch_y_um <= 10.5833 um**

Este limite e derivado do suporte de 1200 DPI e da decisao conservadora de distinguir feicoes com largura de um pixel usando pelo menos duas amostras. E mais exigente do que registrar um ponto por pixel. Trata-se de um requisito de triagem do projeto, nao de uma declaracao de conformidade ISO nem prova de que toda a geometria subpixel esteja resolvida; deve ser ratificado pelo responsavel do Heightfield antes da demonstracao. Se o instrumento nao cumprir, a demonstracao pode continuar em um envelope de menor resolucao, mas nao pode fundamentar uma alegacao de compatibilidade metrologica com o documento maximo de 1200 DPI.

Distinguir tres valores: pitch de amostragem, resolucao lateral efetiva/funcao de transferencia espacial e incerteza da escala XY. O valor nominal de 2.7 um citado para o CLI8500-7 nao substitui a medicao com padrao lateral certificado. O eixo Y depende do movimento, encoder e frequencia real de perfil.

Para um sensor de linha, **pitch_y = velocidade_y / frequencia_de_perfil**. A 10 kHz, um pitch de 10.5833 um corresponde matematicamente a 105.833 mm/s. Isso e apenas um limite cinematico calculado; nao garante que a frequencia maxima seja alcancada com a faixa Z, exposicao e material reais.

### 3.2 Requisito vertical que ainda precisa de decisao do produto

O menor incremento fisico de altura que o Aladyn precisa distinguir (**delta_z_min_um**) ainda nao foi validado por uma medida real de tinta. O estudo numerico de precisao usou incrementos de 1 um como caso de sensibilidade de armazenamento; isso nao transforma 1 um em requisito fisico de produto.

Antes da demonstracao, o responsavel pelo Heightfield deve declarar:
- menor variacao vertical que precisa ser preservada;
- maior altura/espessura de operacao que deve caber em uma captura;
- incerteza expandida maxima admissivel para essa variacao;
- faixa de inclinacao e geometria que deve permanecer mensuravel.

Como criterio provisorio de decisao, propor **U95 <= delta_z_min_um / 4**. E uma margem de engenharia do projeto para separar o menor sinal da incerteza, nao um limite imposto pela ISO. Deve ser ratificada ou substituida antes da coleta. Sem delta_z_min_um aprovado, o fornecedor pode demonstrar desempenho, mas a equipe nao pode declarar aprovada a adequacao vertical para producao.

A faixa numerica de 50 a 5000 um usada em estudos de representacao e teste e apenas um envelope experimental. Nao e um limite de produto nem evidencia de que um sensor com faixa Z de 2.1 mm cubra todos os impastos desejados. Se a maior altura exigida exceder a faixa calibrada de um modelo, esse modelo fica limitado a um sub-envelope; nao se deve mascarar isso com multiplas capturas nao registradas.

### 3.3 Campo de visao, tempo e movimento

Congelar antes do teste:
- largura e comprimento minimos da regiao de interesse;
- comprimento maximo de pincelada a ser capturado;
- tempo maximo entre pen-up e primeira linha util;
- duracao maxima admissivel para completar o mapa;
- velocidade e direcao do movimento Y;
- se a aplicacao exige mapa temporal completo ou somente perfis locais em tempos definidos.

Registrar tempo de cada linha, contador do encoder e posicao Y. Se o mapa for sequencial, nao atribuir um unico t a todas as linhas sem demonstrar que a variacao durante a varredura e desprezivel frente a incerteza e ao sinal de interesse.

### 3.4 Auditoria da escala espacial produzida pelo renderer de oleo

Foi criado e executado o estudo analitico **heightfield_oil_spatial_scale_study.rs**, usando **BrushPresetEngine**, **BrushEngine::calculate_size_factor** e as mesmas relacoes geometricas documentadas em **swept_oil.rs**. O harness e reproduzivel por:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_spatial_scale_study

O estudo nao altera producao, nao executa uma medicao optica e nao representa uma amostra de tinta fisica. Ele deriva a escala da geometria que o renderer atual tenta produzir.

O documento aceita DPI entre 72 e 1200, com clamp em **boundary/mod.rs**. Para preservar a grade documental com margem de aquisicao de duas amostras por pixel, o limite provisorio de pitch do sensor e metade do pitch do documento:

| DPI | Pitch do pixel | Pitch maximo de amostragem do sensor |
|---:|---:|---:|
| 72 | 352.7778 um | 176.3889 um |
| 150 | 169.3333 um | 84.6667 um |
| 300 | 84.6667 um | 42.3333 um |
| 600 | 42.3333 um | 21.1667 um |
| 1200 | 21.1667 um | 10.5833 um |

O valor de 10.5833 um e, portanto, o gate de amostragem para cobrir todo o intervalo documental ate 1200 DPI. Nao e a resolucao lateral efetiva do sensor, nao e a incerteza XY e nao e uma exigencia da ISO. A resolucao efetiva deve ser qualificada separadamente com padroes laterais/line-pair e transferencia espacial. O oversampling de 2x cria margem para filtragem antialias e reamostragem para a grade de um valor por pixel; o filtro e o metodo de reamostragem futuros terao de ser explicitados, nunca aplicados silenciosamente.

### 3.5 Escala analitica das ranhuras do preset de oleo

O preset integrado **flat-oil-impasto** tem tamanho nominal 36 px, **min_size_ratio=0.30**, **roundness=0.45**, angulo de ponta 45 graus e controle de tamanho por pressao. O benchmark de renderer existente avaliou tamanhos 12, 36 e 72 px e pressao entre 0.30 e 0.95. O estudo adicional calculou o periodo fundamental da fase de cerdas para esses tamanhos, usando uma trajetoria reta e a orientacao de ponta do preset.

A funcao de pressao fornece **size_factor = 0.30 + 0.70 * pressure**; o raio e metade do tamanho efetivo. O renderer usa **bundle_count = clamp(round(radius / 3), 3, 14)** e uma fase transversal com **bundle_count** ciclos ao longo da secao. Para a geometria reta e o angulo de 45 graus, o estudo deriva:

| Pincel | Pressao | Raio | Feixes | Periodo de ranhura |
|---:|---:|---:|---:|---:|
| 12 px | 0.30 | 3.06 px | 3 | 1.582 px |
| 12 px | 0.95 | 5.79 px | 3 | 2.993 px |
| 36 px | 0.30 | 9.18 px | 3 | 4.745 px |
| 36 px | 0.95 | 17.37 px | 6 | 4.490 px |
| 72 px | 0.30 | 18.36 px | 6 | 4.745 px |
| 72 px | 0.95 | 34.74 px | 12 | 4.490 px |

A 1200 DPI, os periodos calculados correspondem a aproximadamente 33.48 a 100.45 um. O limite de amostragem de 10.5833 um representa 3.16 a 9.49 amostras por periodo. A rasterizacao documental de um valor por pixel representa somente 1.58 amostras por periodo no caso de 12 px / pressao 0.30; esse caso fica abaixo do criterio de Nyquist de duas amostras por ciclo. Isso e um risco potencial de subamostragem do proprio perfil digital, nao uma falha do sensor. Se esse canto do envelope tiver de ser suportado, o renderer devera ser auditado para antialias/filtragem ou para limites de tamanho/pressao antes de atribuir essa geometria ao Heightfield persistente.

Os numeros sao periodos fundamentais do termo sinusoidal analitico. Nao incluem a modulacao longitudinal das cerdas, a textura canvas-weave, a resposta da ponta, o comportamento de tinta fisica nem uma FFT do mapa rasterizado. Nao sao uma medida de cerdas reais ou uma especificacao universal para todos os tamanhos editaveis. Servem para provar que a escala da geometria e dependente de tamanho/pressao e que nao se deve inferir uma unica feicao lateral a partir do nome do preset.

### 3.6 Confirmacao no perfil realmente rasterizado

Foi criado e executado **heightfield_oil_raster_profile_study.rs**, usando o OilSweptStrokeRenderer real, o StrokeInkLedger real, o preset integrado e a funcao real de dimensionamento por pressao:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_raster_profile_study

O ensaio percorre uma linha reta, mede o perfil transversal de coverage no centro do percurso e repete a rasterizacao em oito posicoes de fase subpixel (passos de 0.125 px). A tabela distingue:
- native_rows: pixels de altura ativa no perfil de uma unica rasterizacao, dentro da janela central de +/- 0.78 do raio transversal;
- native_samples_per_cycle: linhas ativas divididas pelo numero de ciclos teoricos dentro dessa janela;
- pooled_samples: pontos provenientes das oito rasterizacoes deslocadas, combinados para ajustar a componente fundamental;
- fit_R2: qualidade do ajuste seno/cosseno fundamental mais tendencia quadratica;
- fit_amplitude: amplitude do termo fundamental no sinal normalizado do renderer.

| Pincel | Pressao | Periodo | Linhas nativas | Amostras/ciclo nativas | R2 do perfil agrupado |
|---:|---:|---:|---:|---:|---:|
| 12 px | 0.30 | 1.582 px | 4 | 1.709 | 0.997473 |
| 12 px | 0.95 | 2.993 px | 8 | 3.419 | 0.997705 |
| 36 px | 0.30 | 4.745 px | 12 | 5.128 | 0.997628 |
| 36 px | 0.95 | 4.490 px | 22 | 4.701 | 0.997187 |
| 72 px | 0.30 | 4.745 px | 22 | 4.701 | 0.997226 |
| 72 px | 0.95 | 4.490 px | 42 | 4.487 | 0.996239 |

O perfil efetivamente rasterizado confirmou a componente de ranhura (R2 entre 0.9962 e 0.9977 no ajuste agrupado). Na grade nativa de um pixel, o cenario de 12 px/pressao 0.30 fica abaixo de duas amostras por ciclo dentro da janela de analise; os outros cinco casos ficam acima. Isso confirma o risco de subamostragem no menor caso, mas nao demonstra por si so aliasing perceptualmente visivel em toda a pincelada.

O agrupamento de oito fases subpixel e um instrumento de diagnostico do campo amostrado pelo renderer. Nao e uma captura de uma unica rasterizacao, nao e um Heightfield de producao, nao mede tinta real e nao deve ser interpretado como se o documento atual retivesse os 1/8 px. Textura e wet pickup foram desligados para isolar a geometria das cerdas; o preset e a geometria do swept renderer continuam sendo os do engine.

**Consequencia para a arquitetura:** a grade de altura pode precisar de resolucao propria, independente da grade RGBA. Em 1200 DPI, duas amostras por pixel equivalem a pitch de 10.5833 um, que fornece cerca de 3.16 amostras por periodo no caso critico de 1.582 px. Um Heightfield 2x por eixo teria quatro amostras por pixel de cor; em payload bruto isso representa 8 bytes/pixel de cor em f16 ou 16 bytes/pixel em f32, antes de mapas, alinhamento, tiles e snapshots. Isso compara com 4 bytes/pixel para f32 1x. O alinhamento entre pitch do sensor e 2x e uma hipotese a testar, nao uma escolha de armazenamento aprovada.

A primeira rodada do benchmark comparativo de resolucao foi executada e esta registrada na Secao 3.8. O resultado favorece investigar 2x f16 e uma promocao seletiva por tile, mas nao aprova formato nem politica: faltam convergencia da referencia, mais familias de pinceladas, textura/wet pickup, compositor, serializacao e escalabilidade para documentos completos.
### 3.7 Limites verticais, temporais e de campo de visao que permanecem abertos

A auditoria confirmou que **impasto_depth** e um controle adimensional em [0,1]. O renderer gera **height** normalizado, e o ledger armazena **coverage** como **f32** durante a sessao do stroke; esse valor e transitorio, nao uma espessura fisica. **MaterialRenderContext** nao recebe DPI, e o armazenamento persistente do documento ainda nao possui Heightfield fisico. O estudo numerico que testou incrementos de 1 um foi um teste de precisao de representacao, nao uma calibracao de tinta nem um requisito vertical.

Consequentemente, o codigo atual nao permite derivar:
- menor incremento vertical fisico **delta_z_min_um**;
- maior altura/espessura fisica que o produto precisa medir;
- incerteza expandida vertical admissivel;
- menor feicao lateral fisica da tinta abaixo da grade documental;
- tempo maximo de mapa apos pen-up;
- campo de visao universal, pois tamanho de pincel, DPI, orientacao e comprimento do stroke variam;
- inclinacao maxima e limite aceitavel de lacunas em cristas/vales.

Para um sensor de linha a 10 kHz e pitch Y maximo de 10.5833 um, a velocidade teorica correspondente e 105.833 mm/s; percorrer 7 mm nessa velocidade levaria 66.142 ms. Esse calculo pressupoe 10 kHz sustentados durante a faixa Z, exposicao e retorno usados. Nao e uma medicao do CLI8500-7 em tinta nem uma promessa de tempo de mapa. A taxa real, o sincronismo e a cobertura devem ser medidos no equipamento.
### 3.8 Benchmark comparativo de resolucao, erro e COW

Foi criado e executado **heightfield_oil_multires_resolution_benchmark.rs** em Release. O harness usa o **OilSweptStrokeRenderer** e o **StrokeInkLedger** reais. A saida observada e coverage normalizado do ledger; ela funciona como sinal espacial para comparar amostragem, mas nao e altura Z, volume fisico ou micrometros de tinta.

Comando reproduzivel:

    cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark

#### Metodo e limites do ensaio

- Cada resolucao e rasterizada diretamente pelo engine: 1x usa uma fase; 2x usa 2x2 fases; 4x usa 4x4 fases. Cada fase desloca a pincelada para que os centros das amostras caiam nas subcelulas da grade. Nenhuma grade e criada ampliando ou interpolando uma grade menor.
- A referencia 4x e um conjunto de 16 fases independentes do mesmo renderer, nao uma verdade continua nem uma referencia fisica. Serve para comparar as tres discretizacoes digitais sob a mesma geometria de pincel.
- A ROI mede 448x128 pixels documentais e ocupa oito tiles logicos de 128x128. Os oito tiles completos sao alocados nos candidatos, inclusive as partes fora da ROI; isso permite comparar o custo de payload e o detach de um tile de documento.
- Foram avaliados seis cenarios: 12, 36 e 72 px, cada um com pressao constante 0.30 e 0.95. Textura e wet pickup foram desligados; tilt e variacao longitudinal de pressao tambem nao fazem parte deste ensaio. O objetivo e isolar a geometria swept e o sinal de coverage.
- As grades 1x e 2x sao reconstruidas por interpolacao bilinear nos centros da grade 4x. RMSE, MAE e MAX sao erros de coverage adimensional. GRAD_RMSE e GRAD_MAX comparam o vetor de gradiente central em unidades de coverage por pixel documental. A mascara inclui pontos em que a referencia ou a reconstrucao excede 0.002.
- O codec f16 passou round-trip exaustivo em todos os valores binary16 finitos. Isso verifica o codec usado pelo benchmark, nao resolve a adequacao fisica de f16.

#### Erro observado por resolucao

| Pincel / pressao | 1x f32 RMSE | 2x f16 RMSE | 2x f32 RMSE | 4x f16 RMSE | 1x f32 GRAD RMSE | 2x f16 GRAD RMSE | 4x f16 GRAD RMSE |
|---|---:|---:|---:|---:|---:|---:|---:|
| 12 px / 0.30 | 0.0581437 | 0.0243527 | 0.0243532 | 0.0000768 | 0.1696635 | 0.0807475 | 0.0002894 |
| 12 px / 0.95 | 0.0250804 | 0.0086842 | 0.0086845 | 0.0000764 | 0.0670780 | 0.0228313 | 0.0002980 |
| 36 px / 0.30 | 0.0199438 | 0.0056630 | 0.0056623 | 0.0000985 | 0.0500255 | 0.0135861 | 0.0003862 |
| 36 px / 0.95 | 0.0157013 | 0.0043810 | 0.0043811 | 0.0000975 | 0.0353563 | 0.0084751 | 0.0003854 |
| 72 px / 0.30 | 0.0137698 | 0.0040885 | 0.0040887 | 0.0001007 | 0.0298237 | 0.0076861 | 0.0003971 |
| 72 px / 0.95 | 0.0138094 | 0.0038546 | 0.0038540 | 0.0000991 | 0.0292070 | 0.0066144 | 0.0003924 |

A grade 2x f16 reduziu o erro RMSE de coverage em todos os seis cenarios, aproximadamente 58% a 72% frente a 1x f32. O erro de gradiente tambem caiu em todos os cenarios. O resultado mais importante para formato numerico e que 2x f16 e 2x f32 ficaram praticamente empatados: a diferenca de RMSE foi menor que 0.000001 em todos os seis casos. Neste sinal, a limitacao dominante e a densidade espacial, nao a precisao adicional de f32 na grade 2x.

A grade 4x f16 ficou muito proxima da referencia 4x f32: RMSE de coverage entre 0.0000764 e 0.0001007, erro maximo de valor de 0.0002441, e GRAD_RMSE entre 0.0002894 e 0.0003971. O erro zero de 4x f32 e esperado porque ela propria define a referencia; nao e uma aprovacao independente de qualidade de 4x.

#### Verificacao de convergencia da referencia

A referencia 4x foi confrontada com 8x em tres cenarios, com 64 fases independentes em 8x. O RMSE abaixo e calculado na mesma ROI de oito tiles:

| Candidato comparado | Pincel / pressao | 4x f32 vs 8x f32 | Gradiente RMSE |
|---|---|---:|---:|
| 4x f32 | 12 px / 0.30 | 0.0106415 | 0.0617659 |
| 4x f16 | 12 px / 0.30 | 0.0106413 | 0.0617658 |
| 4x f32 | 12 px / 0.95 | 0.0029892 | 0.0133409 |
| 4x f16 | 12 px / 0.95 | 0.0029899 | 0.0133448 |
| 4x f32 | 36 px / 0.30 | 0.0017104 | 0.0064286 |
| 4x f16 | 36 px / 0.30 | 0.0017117 | 0.0064408 |

A diferenca entre 4x e 8x e relevante no menor pincel e baixa pressao. Assim, o erro muito baixo de 4x f16 contra 4x f32 na tabela anterior nao deve ser interpretado como convergencia da discretizacao; ele mede sobretudo o codec numerico quando ambas usam as mesmas amostras. Mais uma vez, f16 e f32 permanecem praticamente empatados quando a grade espacial e a mesma.

Foi feita uma verificacao adicional no tile (2,2) do cenario critico de 12 px/0.30, comparando 8x com 16x (256 fases). O resultado local foi:

| Candidato | Referencia | Coverage RMSE | Coverage MAE | Coverage MAX | Gradiente RMSE | Gradiente MAX |
|---|---|---:|---:|---:|---:|---:|
| 8x f32 | 16x f32 | 0.0026792 | 0.0018029 | 0.0100485 | 0.0241235 | 0.0904625 |
| 8x f16 | 16x f32 | 0.0026794 | 0.0018032 | 0.0101577 | 0.0241257 | 0.0921019 |

O desvio 8x-versus-16x foi menor que 4x-versus-8x no caso critico, mas ainda nao e zero nem desprezivel para gradientes. O teste 16x foi restrito a um tile e nao foi confrontado com 32x; portanto, isto e evidencia de reducao progressiva do erro, nao prova de convergencia continua. A grade 16x tambem nao e uma verdade fisica.

#### Payload por oito tiles e custo de detach

| Candidato | Amostras por pixel de cor | Bytes por pixel de cor | Payload em 8 tiles |
|---|---:|---:|---:|
| 1x f32 | 1 | 4 | 512 KiB |
| 2x f16 | 4 | 8 | 1024 KiB |
| 2x f32 | 4 | 16 | 2048 KiB |
| 4x f16 | 16 | 32 | 4096 KiB |
| 4x f32 | 16 | 64 | 8192 KiB |

O payload acima conta apenas os vetores de amostras dos oito tiles completos. Nao inclui HashMap, Arc, metadados, alinhamento, serializacao, allocator overhead nem estruturas de historico. Portanto, e uma comparacao de payload, nao uma estimativa completa de RAM por documento.

O ensaio COW cria 50 snapshots e modifica um unico tile por versao, forçando detach desse tile. As alocacoes medidas foram 3218.4 KiB em 1x f32, 6418.4 KiB em 2x f16, 12818.4 KiB em 2x f32 e 25618.4 KiB em 4x f16. O valor inclui clones dos mapas de snapshot e os tiles destacados. A amostra usa sempre o maior tile do candidato; nao representa uma distribuicao real de edicoes, nem o historico persistente de producao.

#### Exploracao de 4x seletivo por tile

Foi testada uma politica de pesquisa: iniciar em 2x f16 e promover um tile inteiro para 4x f16 quando o RMSE local de coverage, comparado com a referencia 4x, excede um limiar. Os limiares abaixo sao somente uma varredura de sensibilidade; nenhum foi aprovado como limite visual ou fisico.

| Pincel / pressao | Limiar 0.005 | Limiar 0.010 | Limiar 0.020 |
|---|---|---|---|
| 12 px / 0.30 | 8/8; RMSE 0.0000768; grad 0.0002894 | 8/8; RMSE 0.0000768; grad 0.0002894 | 5/8; RMSE 0.0095116; grad 0.0308513 |
| 12 px / 0.95 | 7/8; RMSE 0.0013130; grad 0.0030528 | 3/8; RMSE 0.0058895; grad 0.0146727 | 0/8; RMSE 0.0086842; grad 0.0228313 |
| 36 px / 0.30 | 5/8; RMSE 0.0028494; grad 0.0056124 | 0/8; RMSE 0.0056630; grad 0.0135861 | 0/8; RMSE 0.0056630; grad 0.0135861 |
| 36 px / 0.95 | 0/8; RMSE 0.0043810; grad 0.0084751 | 0/8; RMSE 0.0043810; grad 0.0084751 | 0/8; RMSE 0.0043810; grad 0.0084751 |
| 72 px / 0.30 | 0/8; RMSE 0.0040885; grad 0.0076861 | 0/8; RMSE 0.0040885; grad 0.0076861 | 0/8; RMSE 0.0040885; grad 0.0076861 |
| 72 px / 0.95 | 0/8; RMSE 0.0038546; grad 0.0066144 | 0/8; RMSE 0.0038546; grad 0.0066144 | 0/8; RMSE 0.0038546; grad 0.0066144 |

A promocao foi sensivel ao tamanho/pressao e ao limiar. No menor pincel, thresholds conservadores promoveram quase todos os tiles, reduzindo a vantagem de memoria; para cenarios maiores, a regra nao promoveu nenhum tile. Isso indica que a selecao precisa de um criterio de erro que represente a qualidade visual/funcional desejada, possivelmente considerando gradiente e frequencia local. Nao se deve converter esses limiares de coverage em politica de producao por intuicao.

#### Consequencia e proxima prova

A evidencia atual favorece manter **2x f16 como candidato de custo/qualidade** para a proxima rodada, nao como decisao arquitetural. 2x f32 nao mostrou ganho material neste sinal, enquanto 4x f16 reduz mais o erro, com oito vezes o payload de 1x f32. Uma estrategia seletiva pode ser interessante, mas a regra de promocao ainda nao esta definida.

A matriz de pincelada curva e pressao variavel, com canvas-weave, wet pickup e deplecao isolados, esta registrada na Secao 3.9. As evidencias indicam que 2x f16 continua competitivo frente a 2x f32 nestas condicoes. Antes de qualquer promocao, ainda faltam curvas mais apertadas e inversoes de curvatura, pressao nao monotona, diferentes cadencias de eventos, convergencia global 16x/32x, compositor, leitura de gradiente, snapshots/restauracao, serializacao, documentos esparsos em escala e comparacao com amostragem real de um instrumento. O tilt nao alterou a geometria do preset flat-oil-impasto; trata-se de uma lacuna explicita, nao de uma capacidade demonstrada. Nenhum resultado representa tinta fisica, calibracao ou decisao de compra.

### 3.9 Matriz de pincelada curva, pressao variavel e efeitos do oleo

A segunda rodada do mesmo harness acrescentou uma familia de entrada mais proxima de uma pincelada: trajetoria curva, pressao variando ao longo do arco, orientacao acompanhando a tangente, textura, wet pickup e deplecao. O caminho continua usando **OilSweptStrokeRenderer**, **BrushEngine::build_dabs_for_sample** e **StrokeInkLedger** reais. Nenhuma formula de Heightfield de producao foi introduzida.

#### Definicao da entrada

- Trajetoria parametrica de X=64 a X=448 px, com duas componentes senoidais em Y; comprimento de arco medido pela tabela com 8192 intervalos: **401.49 px**.
- As poses sao reamostradas por distancia de arco, com cadencia derivada do menor diametro efetivo no envelope de pressao. O ensaio produziu **103 poses**.
- Pressao varia linearmente de **0.28 a 0.95**. O preset flat-oil-impasto mantem pressure_size=true; os raios observados variaram de **8.928 a 17.370 px**.
- O preset segue a trajetoria (follow_trajectory=true), portanto a orientacao da ponta acompanha a tangente da curva.
- O teste envia tilt X/Y variavel junto com cada pose. A auditoria pareada tambem comparou uma amostra com tilt (0,0) contra (48,-35): **pencil_params_present=false** e diferenca da geometria do dab igual a zero. O preset oficial de oleo nao mapeia tilt para raio, roundness ou angulo, porque nao possui PencilParams com tilt_shading_enabled. A trajetoria curva muda a orientacao; isso nao deve ser confundido com resposta ao tilt da caneta.
- A camada base imutavel e um campo RGBA opaco com quatro faixas de cores. Assim, o wet pickup tem pigmento pre-existente para amostrar; o benchmark nao depende de pixels previamente depositados pela propria pincelada.

#### Matriz de parametros

| Cena | Texture ID / strength | Wet mix | Paint depletion |
|---|---|---:|---:|
| Curva + pressao (controle) | none / 0.00 | 0.00 | 0.00 |
| Canvas weave | canvas-weave / 0.65 | 0.00 | 0.00 |
| Wet pickup | none / 0.00 | 0.80 | 0.00 |
| Deplecao total | none / 0.00 | 0.00 | 1.00 |
| Combinacao do preset | canvas-weave / 0.65 | 0.35 | 0.15 |

Cada cena foi renderizada diretamente em 1x, 2x e 4x por fases subpixel, com 1, 4 e 16 fases, respectivamente. A referencia de erro continua sendo a amostragem 4x do mesmo renderer; ela nao e verdade continua, nao esta provada como convergida e nao e medicao fisica. A camada-base de cor e fixa entre cenas. O wet pickup altera a cor, nao o campo coverage, portanto seu RMSE de altura deve permanecer igual ao controle.

#### Erro por resolucao na trajetoria curva e pressao variavel

| Cena | 1x f32 RMSE | 2x f16 RMSE | 2x f32 RMSE | 4x f16 RMSE | 1x f32 grad RMSE | 2x f16 grad RMSE | 4x f16 grad RMSE |
|---|---:|---:|---:|---:|---:|---:|---:|
| Controle | 0.0149527 | 0.0049227 | 0.0049217 | 0.0001017 | 0.0342412 | 0.0132172 | 0.0004074 |
| Canvas weave | 0.0145669 | 0.0048697 | 0.0048695 | 0.0000975 | 0.0335908 | 0.0131550 | 0.0003897 |
| Wet pickup | 0.0149527 | 0.0049227 | 0.0049217 | 0.0001017 | 0.0342412 | 0.0132172 | 0.0004074 |
| Deplecao total | 0.0094349 | 0.0031189 | 0.0031184 | 0.0000589 | 0.0226741 | 0.0086714 | 0.0002352 |
| Combinacao do preset | 0.0139409 | 0.0046588 | 0.0046577 | 0.0000930 | 0.0322100 | 0.0125904 | 0.0003720 |

Em todas as cenas, 2x f16 e 2x f32 permaneceram praticamente empatados, enquanto 2x f16 reduziu o erro contra 1x f32. A cena de wet pickup confirma que a altura nao muda quando apenas a mistura de cor muda. A deplecao reduz a regiao com deposito ativo; por isso seu RMSE contra a referencia tambem muda, e nao deve ser comparada isoladamente como se fosse um ganho de resolucao. Os erros MAX de gradiente podem ser dominados por pontos esparsos de transicao; manter RMSE, MAX e a mascara de amostras no relatorio.

O payload bruto por oito tiles permaneceu o mesmo da rodada anterior: 512 KiB em 1x f32, 1024 KiB em 2x f16, 2048 KiB em 2x f32 e 4096 KiB em 4x f16. O custo de render observado para o controle foi 4.58 ms (1 fase), 17.17 ms (4 fases) e 69.10 ms (16 fases). Esses tempos sao do harness de pesquisa, incluem geracao de todas as fases e nao representam custo de uma futura implementacao 2x persistente em tempo real.

#### Provas de que os efeitos realmente atuam

Os efeitos foram comparados um por vez contra a mesma curva, pressao, geometria e camada-base, em rasterizacao 1x:

| Efeito | Pixels com coverage alterado | Coverage MAE | Coverage MAX | Pixels RGB alterados | RGB MAE |
|---|---:|---:|---:|---:|---:|
| Canvas weave | 8092 | 0.0018970 | 0.0426503 | 8043 | 1.2287 |
| Wet pickup | 0 | 0.0000000 | 0.0000000 | 8080 | 1.0213 |
| Paint depletion | 8020 | 0.0425735 | 0.7256059 | 7652 | 8.2329 |

Pixels com coverage alterado contam diferencas absolutas maiores que 1e-6. Pixels RGB alterados contam qualquer diferenca em R, G ou B. RGB MAE e a media absoluta por canal na ROI completa, expressa em unidades inteiras de 8 bits (0-255), incluindo pixels sem alteracao.

Isto confirma tres comportamentos diferentes no renderer atual:
- **Canvas weave** modula o relevo e a cor depositada; por isso altera coverage e RGB.
- **Wet pickup** mistura cor com a camada pre-stroke; altera RGB mas preserva coverage, conforme esperado.
- **Paint depletion** reduz o filme visivel e o relevo durante a progressao da pincelada.

A verificacao por faixa X, mantendo a mesma pressao variavel e geometria, mostrou a progressao da deplecao total:

| Faixa X | Sem deplecao | Deplecao 1.00 |
|---|---:|---:|
| 64-160 | 0.053403 | 0.047374 |
| 160-256 | 0.061518 | 0.027342 |
| 256-352 | 0.072190 | 0.004403 |
| 352-448 | 0.083702 | 0.000000 |

A pressao cresce ao longo da trajetoria e tambem altera o raio; por isso os valores absolutos entre faixas nao descrevem apenas deplecao. A leitura correta e a comparacao pareada entre as duas colunas em cada faixa: com geometria e pressao iguais, o efeito de depletion reduz progressivamente o deposito ate zero no ultimo trecho.

#### Limites e consequencias para arquitetura

- A matriz comprova que as entradas variaveis, textura, wet pickup e deplecao exercitam caminhos reais do renderer. Ainda assim, o sinal medido e StrokeInkLedger.coverage, uma grandeza normalizada e transitoria, nao altura fisica em um Heightfield persistente.
- O wet pickup depende de uma camada-base imutavel e so afeta cor neste renderer. Um futuro Heightfield persistente precisara definir explicitamente se e como a mistura de pigmento e a redistribuicao de volume se relacionam; o benchmark nao deve inventar essa relacao.
- **Tilt e uma lacuna observada:** o preset flat-oil-impasto envia a informacao de tilt ate BrushEngine::build_dabs_for_sample, mas nao a converte em geometria porque pencil_params esta ausente. Nao ativar PencilParams artificialmente para fazer o teste passar; isso seria uma nova definicao de produto e exigiria benchmark separado.
- A Secao 3.10 acrescenta uma curva composta de maior curvatura, pressao nao monotona e tres cadencias de eventos. Permanecem pendentes uma serie de refinamento de cadencia mais densa (0.5x/0.25x/0.125x), mais familias de geometria e tamanhos, referencia 8x/16x/32x na propria curva de estresse, variacao de tilt como requisito de produto, compositor, gradientes, serializacao, snapshots/restore e documentos esparsos em escala.

**Conclusao provisoria:** a evidencia reforca 2x f16 como candidato de pesquisa para curvas e pressao variavel; nao aprova uma grade de producao. A referencia 4x permanece uma comparacao digital, a altura ainda nao tem unidades fisicas e o comportamento de tilt do preset precisa de uma decisao explicita antes de ser considerado funcional.

### 3.10 Curvatura composta, pressao nao monotona e sensibilidade a cadencia

A terceira rodada estressa a geometria e a sequencia de eventos sem alterar o renderer. O mesmo **OilSweptStrokeRenderer**, **BrushEngine::build_dabs_for_sample** e **StrokeInkLedger** permanecem no caminho. A matriz separa dois fenomenos: sensibilidade da pincelada ao espacamento dos eventos de entrada e erro espacial de 1x/2x frente a referencia direta 4x.

#### Geometria e funcao de pressao

- Trajetoria parametrica de t=0..1:
  - X = 64 + 384t + 12 sin(4 pi t)
  - Y = 256 + 54 sin(2.5 pi t) + 18 sin(6 pi t)
- A componente X permanece crescente; a trajetoria alterna inflexoes e curvas de raio curto sem inverter o sentido global de avancar no documento.
- Tabela de arco com 16384 intervalos: comprimento medido **515.91 px**. Curvatura maxima aproximada **0.04997 px^-1**, calculada pela variacao da tangente por distancia na tabela discretizada; nao e uma medicao fisica.
- Pressao nao monotona: P(t) = 0.28 + 0.67 sin^2(2 pi t), com dois picos e dois vales ao longo do percurso. Envelope teorico 0.28..0.95.
- A ponta acompanha a tangente da trajetoria. O tamanho do dab continua dependente da pressao no preset flat-oil-impasto. Tilt e enviado nos eventos, mas segue sem mapeamento geometrico no preset.

#### Matriz de cadencia

A distancia nominal entre eventos e derivada de OilSweptStrokeRenderer::recommended_pose_spacing_px usando o menor tamanho efetivo do envelope de pressao. Cada variante multiplica esse espacamento: **0.5x** significa metade da distancia e aproximadamente o dobro de eventos; **2.0x** significa o dobro da distancia e aproximadamente metade dos eventos. O caminho parametrico e a funcao de pressao permanecem os mesmos; somente os pontos amostrados mudam.

| Cadencia | Poses | Pressao minima amostrada | Pressao maxima amostrada | Perda do pico teorico |
|---|---:|---:|---:|---:|
| 0.5x (densa) | 262 | 0.2800 | 0.9500 | 0.00000 |
| 1.0x (nominal) | 132 | 0.2800 | 0.9500 | 0.00000 |
| 2.0x (esparsa) | 67 | 0.2800 | 0.9491 | 0.00087 |

O pico teorico de 0.95 nao precisa coincidir com um evento discreto. A perda de 0.00087 na cadencia esparsa e observacao real da amostragem; nao deve ser removida com uma assercao que exija capturar o maximo analitico. Os raios observados foram 8.928..17.370 px nas cadencias densa e nominal e 8.928..17.359 px na esparsa.

#### Diferenca de resultado entre cadencias

As comparacoes abaixo usam a renderizacao nativa 1x, mesma curva e mesma funcao de pressao. A referencia e a cadencia nominal 1.0x, nao uma verdade continua.

| Variante vs 1.0x | Pixels coverage alterados | Coverage MAE | Coverage MAX | Pixels RGB alterados | RGB MAE | Soma RGB absoluta |
|---|---:|---:|---:|---:|---:|---:|
| 0.5x (densa) | 4637 | 0.0000737 | 0.1636711 | 640 | 0.0128 | 2196 |
| 2.0x (esparsa) | 6435 | 0.0002666 | 0.1792191 | 1680 | 0.0608 | 10453 |

A cadencia esparsa desviou mais da nominal em coverage e cor. A cadencia densa tambem nao e identica: 4637 pixels mudaram, embora o MAE agregado tenha sido menor. O MAX local continua alto em ambas, indicando que uma media global baixa nao elimina diferencas pontuais. RGB MAE e a media absoluta por canal na ROI completa, em unidades inteiras de 8 bits, incluindo pixels sem alteracao.

Esta matriz prova dependencia observavel do resultado em relacao a cadencia de eventos para esta combinacao de curva, pressao, preset e tamanho. Nao prova invariancia temporal nem estabelece qual espacamento e correto. Para isso ainda sera necessaria uma sequencia de refinamento de cadencia (por exemplo 0.5x, 0.25x e 0.125x), com comparacao de mudanca entre refinamentos e controle do tempo/velocidade.

#### Erro espacial em alta curvatura

Cada resolucao foi gerada de fases subpixel diretas do renderer, mantendo a cadencia nominal. A referencia e 4x f32, com 16 fases; nao e uma superficie analitica nem uma amostra fisica.

| Candidato | Value RMSE | Value MAE | Value MAX | Gradient RMSE | Gradient MAX |
|---|---:|---:|---:|---:|---:|
| 1x f32 | 0.0190386 | 0.0125898 | 0.2847511 | 0.0521342 | 0.7426941 |
| 2x f16 | 0.0094379 | 0.0041729 | 0.1842256 | 0.0263748 | 0.3751493 |
| 2x f32 | 0.0094377 | 0.0041723 | 0.1841423 | 0.0263751 | 0.3750274 |
| 4x f16 | 0.0001029 | 0.0000795 | 0.0002441 | 0.0004119 | 0.0013183 |

Neste caso de maior curvatura, **2x f16 reduziu o value RMSE em 50.43% frente a 1x f32**. A diferenca absoluta de RMSE entre 2x f16 e 2x f32 foi 0.000000180. O gradient RMSE de 2x f16 ficou 0.0000003 acima de 2x f32; portanto, a proximidade de precisao nao deve ser descrita como superioridade universal do f16. A referencia 4x continuou muito mais proxima dela propria, por construcao.

O payload bruto por oito tiles permanece: 1x f32 = 512 KiB; 2x f16 = 1024 KiB; 2x f32 = 2048 KiB; 4x f16 = 4096 KiB. O tempo observado para gerar as fases deste cenario foi 8.11 ms em 1x, 31.25 ms em 2x e 111.84 ms em 4x. Sao tempos do harness neste computador, nao uma previsao de desempenho de uma futura grade persistente em producao.

#### Limites, leitura e proxima prova

- O estresse de curvatura e uma unica geometria composta, com um preset e um tamanho de pincel. Nao cobre todas as curvas, reversoes de movimento, velocidades, tamanhos ou materiais.
- A diferenca entre cadencias usa 1x e a cadencia nominal como comparacao. Falta a serie de refinamento mais denso para verificar tendencia de convergencia da sequencia de eventos.
- A matriz de resolucao usa 4x como referencia direta, mas nao verifica 8x/16x/32x nesta trajetoria. A comparacao anterior 8x vs 16x pertence a uma linha reta e nao pode ser transferida automaticamente para a curva de maior curvatura.
- Todos os erros sao calculados sobre StrokeInkLedger.coverage normalizado. Nao sao alturas, volumes fisicos, micrometros ou calibracao de tinta real.
- O preset flat-oil-impasto ainda nao mapeia tilt. Nenhum comportamento de tilt foi aprovado nesta rodada.

**Conclusao provisoria:** a resolucao 2x reduz o erro frente a 1x nesta curva composta, e f16 continua numericamente proximo de f32 no erro de valor. A cadencia dos eventos tambem afeta coverage e cor, portanto nao pode ser tratada como detalhe indiferente do dispositivo de entrada. Nenhuma resolucao, precisao ou cadencia foi aprovada para a arquitetura de producao. A Secao 3.11 acrescenta refinamento ate 0.125x e uma comparacao espacial direta 8x/16x/32x em uma tile da propria curva. Ainda faltam avaliar outliers de gradiente, testar outra tile/familia de geometria e determinar se um nivel 64x e justificavel pelo comportamento observado.

### 3.11 Refinamento da cadencia e referencia espacial direta 8x/16x/32x

A quarta rodada continua no renderer real e responde as duas perguntas pendentes da Secao 3.10. A parte de cadencia mantem a mesma curva composta, a mesma pressao parametrica e o mesmo preset; apenas refina a distancia entre eventos. A parte espacial gera cada fase diretamente em escalas 8x, 16x e 32x, sem reconstruir uma escala a partir da anterior.

#### Cadencia de entrada: refinamento sucessivo

A sequencia de espacamentos e 1.0x nominal, 0.5x, 0.25x e 0.125x. O fator multiplica a distancia nominal entre eventos. Valores menores aumentam a densidade. As 0.25x e 0.125x foram cronometradas individualmente; os tempos sao observacoes deste harness, nao metas de produto.

| Cadencia | Poses | Pressao minima | Pressao maxima | Tempo de render |
|---|---:|---:|---:|---:|
| 1.0x nominal | 132 | 0.2800 | 0.9500 | nao cronometrado isoladamente |
| 0.5x | 262 | 0.2800 | 0.9500 | nao cronometrado isoladamente |
| 0.25x | 522 | 0.2800 | 0.9500 | 9.89 ms |
| 0.125x | 1042 | 0.2800 | 0.9500 | 15.17 ms |

Para cadencias sucessivamente mais densas, a comparacao e feita entre duas renderizacoes adjacentes:

| Refinamento | Pixels coverage alterados | Coverage MAE | Coverage MAX | Pixels RGB alterados | RGB MAE | Soma RGB absoluta |
|---|---:|---:|---:|---:|---:|---:|
| 1.0x vs 0.5x | 4637 | 0.0000737 | 0.1636711 | 640 | 0.0128 | 2196 |
| 0.5x vs 0.25x | 2350 | 0.0000179 | 0.0717116 | 227 | 0.0105 | 1814 |
| 0.25x vs 0.125x | 738 | 0.0000065 | 0.0848707 | 74 | 0.0088 | 1512 |

O coverage MAE caiu cerca de 75.7% no primeiro refinamento e 63.7% no segundo. O numero de pixels alterados tambem caiu de 4637 para 2350 e depois 738. O RGB MAE e a quantidade de pixels RGB alterados seguiram a mesma tendencia decrescente.

**O erro maximo nao caiu monotonicamente:** foi 0.0717116 no passo 0.5x->0.25x e subiu para 0.0848707 no passo 0.25x->0.125x. Portanto, o MAE agregado sugere estabilizacao progressiva, mas ainda ha mudancas localizadas relevantes. Nao declarar convergencia da cadencia somente com base na media. O proximo passo deve localizar esses pontos e verificar se sao cristas, bordas, transicoes de pressao ou artefatos do renderer.

A pressao maxima amostrada foi 0.95 em todas as cinco cadencias desta rodada (2.0x a 0.125x). Isso apenas informa que os eventos discretos capturaram o pico desta funcao parametrica; nao demonstra fidelidade geral a entradas reais de uma caneta.

#### Referencia espacial: tile critica escolhida por cobertura

A geometria de estresse foi renderizada em 1x na cadencia nominal. Entre as tiles com deposito, foi selecionada automaticamente aquela com maior soma de coverage para concentrar o custo do estudo de referencia. O criterio escolhe uma regiao representativa da pincelada, mas nao garante ser o pior caso para gradientes.

- Tile selecionada: **(2,1)**.
- Soma de coverage no controle 1x: **1244.979**.
- Pixels com coverage acima de 0.002: **2916**.
- Cada escala foi renderizada diretamente em todas as fases: 8x = 64, 16x = 256, 32x = 1024.
- Payload da tile: 8x = 4 MiB; 16x = 16 MiB; 32x = 64 MiB.
- Tempos medidos na execucao repetida: 8x = 400.59 ms; 16x = 1499.31 ms; 32x = 5811.18 ms.

A comparacao de valor ignora pontos em que referencia e previsao ficam ambas abaixo de 0.002. A comparacao de gradiente aplica mascara equivalente no ponto central antes da diferenca central. Para comparar a aproximacao de 8x e 16x sob o mesmo conjunto de referencia, ambos tambem foram comparados diretamente a 32x.

| Comparacao contra referencia direta | Value RMSE | Value MAE | Value MAX | Gradient RMSE | Gradient MAX |
|---|---:|---:|---:|---:|---:|
| 8x f32 vs 16x f32 | 0.0018413 | 0.0003153 | 0.1457773 | 0.0303401 | 1.6109148 |
| 16x f32 vs 32x f32 | 0.0012905 | 0.0001488 | 0.1476286 | 0.0430706 | 3.2349131 |
| 8x f32 vs 32x f32 | 0.0018957 | 0.0003014 | 0.1698159 | 0.0543830 | 3.6988666 |

A mascara por uniao acima inclui pontos quando a referencia ou a previsao ultrapassa 0.002; por isso os numeros de amostras podem variar entre candidatos. Para uma comparacao estritamente comum, foi calculada tambem uma mascara fixa usando somente os pontos com coverage > 0.002 na referencia 32x. Essa mascara possui 2,992,147 amostras de valor e 2,990,479 amostras de gradiente para todos os candidatos:

| Candidato vs mesma referencia 32x, mascara fixa | Value RMSE | Value MAE | Value MAX | Gradient RMSE | Gradient MAX |
|---|---:|---:|---:|---:|---:|
| 8x f32 | 0.0018880 | 0.0002991 | 0.1698159 | 0.0541230 | 3.6988666 |
| 16x f32 | 0.0012824 | 0.0001481 | 0.1476286 | 0.0428501 | 3.2349131 |

Com essa mascara comum, 16x reduz o Value RMSE em aproximadamente 32.1% e o Gradient RMSE em aproximadamente 20.8% frente a 8x. Os erros maximos tambem caem, mas continuam significativos. A mascara fixa nao conta previsoes positivas em regioes em que a propria referencia 32x fica abaixo de 0.002; esses possiveis excessos continuam representados pela comparacao por uniao acima. Portanto, as duas leituras sao complementares e nao devem ser confundidas. A diferenca localizada ainda exige inspecao antes de qualquer promocao.

O armazenamento f16 permaneceu proximo de f32, mas nao idêntico:

| Candidato f16 vs referencia f32 | Value RMSE | Gradient RMSE |
|---|---:|---:|
| 8x f16 vs 16x f32 | 0.0018424 | 0.0303512 |
| 8x f16 vs 32x f32 | 0.0018969 | 0.0543941 |
| 16x f16 vs 32x f32 | 0.0012921 | 0.0431067 |

A mudanca de resolucao de 8x para 16x melhora o erro agregado quando o alvo comum e 32x. Entretanto, a discrepancia maxima e muito maior que o RMSE, especialmente no gradiente, sinalizando uma cauda local que nao pode ser resumida pela media. Uma referencia de 32x em uma unica tile nao prova convergencia global do canvas, nem estabelece que 32x seja uma verdade continua. A geometria ainda precisa de outra tile/curva para evitar generalizar uma regiao escolhida por deposito total.

#### Leitura e decisao atual

- A cadencia apresenta reducao progressiva de MAE e de pixels alterados ate 0.125x, mas o MAX sobe no ultimo refinamento. A estabilizacao local nao foi demonstrada.
- A referencia espacial de 32x aproxima melhor 16x do que 8x na mascara comum de 32x, mas os erros maximos, sobretudo de gradiente, continuam altos.
- A referencia 32x custou 5.81 s e 64 MiB por tile nesta execucao. A Secao 3.12 acrescenta uma segunda tile selecionada por gradiente e um recorte local ate 128x; nem a selecao por coverage nem a selecao por gradiente substituem uma varredura exaustiva do documento.
- Os resultados continuam sendo do campo transitorio e normalizado **StrokeInkLedger.coverage**. Nao sao altura fisica, volume de tinta, micrometros ou calibracao experimental.
- 2x f16, 8x, 16x e 32x permanecem somente comparadores de pesquisa. Nenhuma escala, precisao ou cadencia foi aprovada como contrato de documento.

**Conclusao provisoria:** existe uma tendencia favoravel de refinamento de cadencia no erro medio e uma aproximacao melhor de 16x em relacao a 8x quando ambos sao comparados a 32x. A Secao 3.12 mostra que essa tendencia se repete em uma segunda tile escolhida por gradiente e que o refinamento local ate 128x ainda reduz o erro medio, mas nao elimina os picos. Portanto, a convergencia espacial e temporal continua nao demonstrada; o proximo passo deve caracterizar a forma e a causa dos residuos locais antes de aumentar novamente a escala de referencia.

### 3.12 Segunda tile por gradiente e refinamento local ate 128x

A quinta rodada procura evitar uma conclusao baseada apenas na tile de maior massa de coverage e investiga o pico local de erro de gradiente. O renderer, a curva composta, a pressao nao monotona e a cadencia nominal permanecem identicos. Todas as fases 8x/16x/32x/64x/128x sao renderizadas diretamente; nenhuma referencia e criada por ampliacao de uma escala anterior.

#### Segunda tile selecionada por gradiente nativo

A primeira tile, (2,1), foi selecionada pela maior soma de coverage. Para diversificar o criterio, a segunda tile foi escolhida entre as restantes pela maior soma da magnitude do gradiente central em pixels nativos com coverage > 0.002.

- Tile por gradiente: **(1,2)**.
- Soma das magnitudes de gradiente: **211.621673**.
- Maior gradiente nativo: **0.237817**.
- Pixels ativos usados na pontuacao: **2419**.
- A tile e diferente de (2,1); portanto, os dois recortes nao representam a mesma area.

A comparacao usa uma mascara fixa formada somente pelos pontos em que a referencia 32x tem coverage > 0.002. Isso fornece a mesma contagem de amostras entre 8x e 16x dentro de cada tile. A mascara nao inclui previsoes positivas fora do suporte da referencia; a mascara por uniao da Secao 3.11 e mantida como controle complementar.

| Tile | Amostras de valor | 8x Value RMSE | 16x Value RMSE | 8x Value MAX | 16x Value MAX | Amostras de gradiente | 8x Gradient RMSE | 16x Gradient RMSE |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| (2,1), maior coverage | 2,992,147 | 0.0018880 | 0.0012824 | 0.1698159 | 0.1476286 | 2,990,479 | 0.0541230 | 0.0428501 |
| (1,2), maior gradiente fora da primeira | 2,522,777 | 0.0023800 | 0.0016870 | 0.1632124 | 0.1558359 | 2,521,436 | 0.0663360 | 0.0526450 |

Na tile (1,2), 16x reduz o Value RMSE em aproximadamente **29.1%** e o Gradient RMSE em **20.6%** frente a 8x, ambos contra a mesma referencia 32x. O resultado e coerente com a tile (2,1), onde as reducoes foram 32.1% e 20.8%. Isso reduz a chance de a tendencia ser um caso exclusivo da area com maior soma de coverage, mas duas tiles nao constituem uma varredura exaustiva do documento.

Os erros maximos permanecem relevantes. Na tile (2,1), o pico de gradiente foi 3.6988666 em 8x e 3.2349131 em 16x, junto a aproximadamente (290.156,179.375) e (290.125,179.281) px. Na tile (1,2), os picos foram 3.7006404 e 3.4133089, ambos em torno de (171.750,274.188) px. Os maximos estao localizados perto do traco da pincelada, mas a coordenada sozinha nao identifica a causa.

Tempos diretos por tile nesta execucao:

| Tile | 8x: 64 fases / 4 MiB | 16x: 256 fases / 16 MiB | 32x: 1024 fases / 64 MiB |
|---|---:|---:|---:|
| (2,1) | 400.59 ms | 1499.31 ms | 5811.18 ms |
| (1,2) | 358.50 ms | 1439.54 ms | 5833.93 ms |

O tempo inclui a renderizacao do caminho real por fase; apenas o payload de coverage da tile selecionada e retido para comparacao. Nao se deve extrapolar esses tempos diretamente para a implementacao persistente ou para um documento completo.

#### Referencia local 16x/32x/64x/128x no maior outlier

O ponto central da janela foi o maior erro de gradiente de 16x contra 32x na tile (1,2), em **(171.750,274.188) px**. Foi extraida uma ROI de **16x16 px**, com origem documental **(163,266)**. A area permanece dentro da mesma tile logica. Para medir se 64x se aproxima de uma escala maior, foram produzidas referencias locais diretas 16x, 32x, 64x e 128x sobre a mesma ROI, mesma curva e mesma cadencia.

| Escala | Fases diretas | Payload de coverage da ROI | Tempo medido |
|---|---:|---:|---:|
| 16x | 256 | 0.25 MiB | 1458.15 ms |
| 32x | 1024 | 1.00 MiB | 5727.32 ms |
| 64x | 4096 | 4.00 MiB | 22727.03 ms |
| 128x | 16384 | 16.00 MiB | 90905.36 ms |

Os tempos sao da execucao completa de cada escala dentro da janela local. Cada fase ainda percorre o renderer de pincelada; o armazenamento de saida e limitado aos 16x16 px selecionados. O payload nao representa memoria transitoria total do renderer.

A comparacao abaixo usa uma mascara fixa formada somente por pontos em que a referencia 128x tem coverage > 0.002. Os denominadores permanecem iguais entre 16x, 32x e 64x.

- Amostras de valor: **2,685,235**.
- Amostras de gradiente: **2,680,680**.

| Candidato contra referencia direta 128x | Value RMSE | Value MAE | Value MAX | Gradient RMSE | Gradient MAX |
|---|---:|---:|---:|---:|---:|
| 16x f32 | 0.00263139 | 0.00024207 | 0.19391795 | 0.19686773 | 17.06205559 |
| 32x f32 | 0.00188853 | 0.00016679 | 0.18171418 | 0.17646160 | 15.67066574 |
| 64x f32 | 0.00139180 | 0.00013847 | 0.15584680 | 0.14753587 | 13.69564629 |

Na mascara comum 128x, 64x reduz o Value RMSE em aproximadamente **26.3%** e o Gradient RMSE em **16.4%** frente a 32x. Tambem reduz os erros maximos. Mesmo assim, o residuo de gradiente de 64x contra 128x permanece alto: RMSE **0.14753587** e MAX **13.69564629**. Portanto, 64x ainda nao pode ser tratado como referencia estabilizada nesta regiao.

As posicoes dos maiores erros de gradiente contra 128x foram:
- 16x: **17.06205559** em (171.7734,274.3203) px.
- 32x: **15.67066574** em (171.7656,274.2422) px.
- 64x: **13.69564629** em (171.7656,274.2422) px.

A concentracao dos maximos em praticamente a mesma coordenada nas escalas 32x e 64x sugere uma feicao local persistente na vizinhanca; nao demonstra, por si so, se o fenomeno e uma crista fisica, uma transicao discreta do rasterizador, uma limitacao da formula de cobertura ou uma caracteristica da amostragem. A identificacao exige inspecionar perfis locais, a mascara e a resposta do renderer nos mesmos pontos.

#### Leitura e decisao

- O ganho de 16x sobre 8x aparece em duas tiles escolhidas por criterios distintos: massa de coverage e massa de gradiente.
- O refinamento local 32x -> 64x -> 128x continua reduzindo os erros medios e maximos, mas 64x ainda diverge materialmente de 128x no gradiente.
- Uma referencia 128x custa **90.91 s e 16 MiB de payload** para uma unica ROI de 16x16 px. Esse custo nao justifica elevar todo o documento a 128x sem evidencia de que a informacao adicional seja necessaria ao produto.
- Os maximos de gradiente sao medidas do gradiente de coverage normalizado por pixel documental. Nao sao inclinacao, altura, micrometros ou volume de tinta.
- Uma ROI, mesmo escolhida por um outlier observado, nao prova convergencia global nem valida um nivel espacial para o documento inteiro.

**Conclusao provisoria:** as escalas maiores aproximam melhor o sinal de referencia nesta curva e nestas regioes, mas a sequencia continua sem demonstrar convergencia. A Secao 3.13 identificou uma descontinuidade estrutural no perfil de cerdas causada pela quantizacao da contagem de feixes. A Secao 3.14 comparou as alternativas em 30 strokes completos; a Secao 3.15 levou os candidatos ate a normal do campo final max-unido e a imagem RGB. O crossfade melhora coverage e indicadores de normal, mas nao vence universalmente em RGB. Nao se aprova 2x f16, 32x, 64x ou 128x como arquitetura, nem se promove qualquer regra de feixes ou normal. A escala de derivacao da normal precisa ser explicita e testada em conjunto com a resolucao documental.

### 3.13 Causa da descontinuidade: quantizacao do numero de feixes de cerdas

A inspecao dos perfis exportados na Secao 3.12 encontrou uma transicao abrupta de coverage junto ao maior outlier de gradiente. Esta rodada seguiu o caminho de calculo ate o kernel do renderer e identificou a origem: o numero de feixes e quantizado por pixel a partir do raio interpolado.

#### Evidencia espacial e ciclo de vida do segmento

Os arquivos de diagnostico foram gerados em `crates/aladyn-engine/target/heightfield-diagnostics/` e permanecem artefatos locais ignorados pelo Git:

- `oil_compound_tile_1_2_coverage_map_16x.csv`: 65.536 celulas, com coverage 16x/32x/64x/128x, residuo, gradientes, mascara e distancia ao eixo do caminho.
- `oil_compound_tile_1_2_profiles_128x.csv`: 2.048 amostras horizontais e 2.048 verticais, com perfis de coverage e gradiente atraves do outlier.
- `oil_bristle_bundle_quantization_profile.csv`: perfil vertical de 128 fases com ledger real e candidatos de fase de cerdas.
- `oil_bristle_bundle_threshold_matrix.csv`: comparacao isolada dos limiares de contagem de 3.5 a 13.5 feixes.

O mapa confirma que a diferenca 64x/128x se concentra numa transicao muito estreita. No perfil vertical de 128x, coverage cai de **0.36068144** em y=274.058594 px para **0.16321546** em y=274.066406 px. A coordenada fica na vizinhanca do maior erro de gradiente identificado na tile (1,2).

A auditoria da projecao Hermite comparou quatro iteracoes de Newton com uma busca densa de 8.192 parametros no segmento. A diferenca maxima de parametro foi **0.0000606** e nao houve erro adicional de distancia observavel. A projecao do ponto mais proximo, portanto, nao explica essa transicao no segmento investigado.

O trace do ledger mostra que os pixels analisados permanecem em zero ate o segmento entre os eventos 36 e 37; o segmento 36->37 introduz a coverage final, e os eventos seguintes nao alteram esses valores. A diferenca nao e uma soma lenta de dezenas de segmentos anteriores.

#### Causa no kernel

No renderer `crates/aladyn-engine/src/brush/materials/swept_oil.rs`, o kernel deriva a contagem com:

```rust
num_bundles = clamp((radius / 3.0).round() as i32, 3, 14)
```

O valor inteiro e usado na coordenada transversal e na fase:

```rust
filament_coordinate = across_norm * bundle_count
phase = across_norm * bundle_count * PI + phase_offset
```

Isso transforma uma mudanca continua de raio em uma mudanca discreta de fase. No pixel que atravessa o limiar:

| Grandeza | Amostra inferior | Amostra superior |
|---|---:|---:|
| Raio | 16.49996779 px | 16.50003839 px |
| Raio / 3 | 5.49998926 | 5.50001280 |
| Feixes arredondados | 5 | 6 |
| across_norm | -0.75048828 | -0.75000000 |
| seno da fase das cerdas | +0.81164391 | -0.99973257 |
| Relevo das cerdas | +0.14733216 | -0.17318346 |
| Coverage final do ledger | 0.36068144 | 0.16321546 |

O raio muda somente **0.00007060 px**, mas a contagem passa de cinco para seis e a fase desloca-se aproximadamente 2.54 radianos. A combinacao de fase e relevo das cerdas explica a queda abrupta. A mascara Round do preset nao introduz outra mascara procedural de ponta; a descontinuidade observada nasce no perfil das cerdas.

A formula do kernel foi reproduzida no harness com as duas retencoes separadas: `groove_retention = 0.55 + 0.45 * viscosity` e `relief_retention = 0.80 + 0.20 * viscosity`. Contra os 128 valores de ledger preservados da renderizacao completa, a reproducao do metodo atual teve **MAE 0.000009808, RMSE 0.000069761 e MAX 0.000673624**. Esse erro pequeno fecha o caminho entre a equacao reproduzida e o sinal observado no ledger.

#### Comparacao dos candidatos no perfil real de 128 fases

O perfil real atravessa o limiar 5->6 feixes em oito das 128 fases; nas outras 120 fases a contagem atual ja e seis. O maior salto adjacente do metodo atual foi **0.197465980**.

| Candidato de pesquisa | Maior salto adjacente | MAE contra o metodo atual | RMSE contra o metodo atual | Maior diferenca contra o metodo atual |
|---|---:|---:|---:|---:|
| Contagem inteira atual | 0.197465980 | 0 | 0 | 0 |
| Contagem continua radius/3 | 0.002195477 | 0.112458134 | 0.113332454 | 0.129061460 |
| Transicao cruzada entre feixes vizinhos | 0.001219332 | 0.089617290 | 0.090890615 | 0.103717208 |
| Seis feixes constantes, derivados do tamanho nominal de 36 px | 0.002280980 | 0.012189147 | 0.048758865 | 0.197858498 |

A contagem continua e a transicao cruzada suavizam a borda local, mas mudam o relevo ao longo de grande parte do perfil. O candidato de seis feixes constantes preserva os 120 pontos em que o metodo atual ja escolhe seis, mas altera os oito pontos inferiores; seu maior desvio ocorre na fase 7 (**-0.19785850**), justamente no lado de cinco feixes. Por isso tem MAE menor, mas MAX alto. Nenhum candidato pode ser escolhido apenas pelo menor salto: a distribuicao e identidade dos feixes, a fidelidade do volume normalizado e a aparencia visual precisam ser comparadas no traco completo.

#### Matriz de limiares independentes

Uma segunda prova isolou a formula da fase das cerdas em onze limiares, de 3.5 a 13.5 feixes. Foram usados sete valores de coordenada transversal normalizada e cinco fases de distancia, totalizando **385 comparacoes pareadas**. A geometria local variou com o raio; a contagem constante por stroke foi derivada do raio nominal `size_px / 2`, convertido em feixes de 3 px.

| Estrategia | Media do salto absoluto | Maior salto observado |
|---|---:|---:|
| Arredondamento atual | 0.080649877 | 0.198142961 |
| Contagem continua | 0.000000086 | 0.000000417 |
| Transicao cruzada | 0.000000092 | 0.000000536 |
| Contagem nominal constante por stroke | 0.000000202 | 0.000001013 |

O pior limiar atual foi 5.5 feixes. A matriz demonstra que a quantizacao cria descontinuidades em toda a faixa de contagem, nao apenas no caso de raio 16.5 px. Como esta matriz e uma avaliacao isolada da equacao, os seus valores nao substituem a comparacao no renderer real.

#### Compatibilidade da contagem fixa com a pressao real do stroke

Para testar se uma contagem calculada uma vez pelo tamanho nominal seria um substituto neutro, o harness percorreu a curva composta com cinco tamanhos de pincel e extraiu os raios reais produzidos por `BrushEngine::build_dabs_for_sample`. A pressao continuou a mesma funcao nao monotona. A comparacao foi entre a contagem atual `round(dab.radius / 3)` em cada pose e a hipotese fixa `round(size_px / 6)`.

| Tamanho nominal | Poses | Contagem atual ao longo do stroke | Trocas da contagem atual | Contagem fixa nominal | Poses com contagem diferente |
|---|---:|---:|---:|---:|---:|
| 12 px | 208 | 3..3 | 0 | 3 | 0/208 (0.0%) |
| 24 px | 197 | 3..4 | 4 | 4 | 155/197 (78.7%) |
| 36 px | 132 | 3..6 | 12 | 6 | 112/132 (84.8%) |
| 48 px | 99 | 4..8 | 16 | 8 | 89/99 (89.9%) |
| 72 px | 67 | 6..12 | 24 | 12 | 63/67 (94.0%) |

A contagem nominal fixa remove a troca por pose e mantem o numero de feixes constante, mas nos pincéis de 24 a 72 px diverge da resposta atual em 78.7-94.0% das poses. Portanto, nao e uma substituicao neutra para o comportamento de pressao existente. Isso nao prova que a contagem fisica de cerdas deva variar: o valor atual representa uma aproximacao de feixes em contato e nao um inventario de fibras fisicas. A escolha do estado material correto exige especificar se o documento deve preservar fibras, feixes ativos em contato ou o perfil efetivo do deposito.

O CSV `oil_stroke_bundle_count_audit.csv` registra cada pose, raio, pressao, contagem atual e divergencia em relacao ao candidato fixo. Essa prova usa dabs construidos pelo engine real; ela mede a entrada do rasterizador, nao um stroke completo renderizado sob os quatro kernels candidatos.

#### Decisao e proxima prova

- **Causa identificada:** o arredondamento de `radius / 3` e a multiplicacao dessa contagem inteira na fase das cerdas introduzem mudanca discreta no campo de coverage.
- **Projecao Hermite descartada para o segmento analisado:** a busca densa e Newton concordaram dentro de 0.0000606 no parametro, sem erro de distancia observavel.
- **Nenhum patch de producao foi aplicado.** As quatro estrategias ainda sao comparadores de pesquisa.
- A comparacao de tracos completos esta registrada na Secao 3.14. A normal derivada do campo final max-unido e a imagem RGB estao avaliadas na Secao 3.15. O proximo benchmark deve comparar estimadores de gradiente na mesma escala documental e medir a sensibilidade a resolucao, sem promover qualquer variante.
- A contagem fisica de cerdas e discreta; uma contagem continua nao deve ser adotada por conveniencia numerica sem justificar o significado material. A transicao cruzada mistura dois padroes de filamentos. O crossfade continua promissor para coverage, mas a Secao 3.15 mostra que a melhora de coverage e normal nao garante melhor RGB em todos os strokes. Nenhuma variante esta aprovada.

**Conclusao provisoria:** o outlier de gradiente nao exige por si so aumentar a resolucao espacial. A evidencia localizou uma descontinuidade estrutural no kernel de cerdas; a Secao 3.14 comparou os candidatos em strokes completos e a Secao 3.15 avaliou normais derivadas do campo max-unido e imagens RGB. A normal depende da escala documental e o crossfade nao vence em todas as metricas visuais. Antes de decidir resolucao, formato de armazenamento ou arquitetura Heightfield, devemos comparar estimadores de gradiente e sua sensibilidade a resolucao. Os resultados continuam sendo do StrokeInkLedger.coverage normalizado, nao altura fisica, volume em micrometros ou calibracao de tinta real.

### 3.14 Comparacao das variantes em strokes completos

A etapa anterior comparava as formulas sobre 128 fases de um perfil transversal e ainda nao demonstrava que o resultado sobreviveria ao ciclo de vida do renderer. Esta prova fecha essa lacuna para o campo de coverage: cada variante e aplicada a mesma sequencia de dabs reais, incluindo a tampa inicial, todos os segmentos consecutivos e `finish_last`.

O benchmark foi executado com o comando:

```powershell
cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark -- --bundle-fullstroke-candidates-only
```

A matriz contem **30 strokes**: cinco tamanhos nominais (12, 24, 36, 48 e 72 px), duas geometrias (curva composta de inflexoes e figura-oito com cruzamento) e tres envelopes de pressao (0.30 constante, perfil composto nao monotono 0.28-0.95 e 0.95 constante). Foram produzidas 90 linhas de comparacao, tres variantes para cada stroke.

#### Integridade da referencia e escopo da copia experimental

A referencia e renderizada pelo `OilSweptStrokeRenderer` real, com `begin`, `extend` para cada pose e `finish_last`. Os dabs sao construidos pelo `BrushEngine::build_dabs_for_sample`, nao sintetizados por uma curva matematica isolada.

A copia experimental rasteriza somente o campo de coverage normalizado. Ela reproduz a geometria swept, a projecao Hermite, os caps, a mascara de borda, a fase das cerdas e a acumulacao `max(previous_height, height)` do ledger. Os tres campos candidatos sao calculados na mesma passagem por segmento:

- `rounded_current`: contagem inteira arredondada atual;
- `continuous_count`: usa `clamp(radius / 3, 3, 14)` como valor continuo;
- `crossfade`: interpola o relevo entre os padroes inteiros inferior e superior.

O gate de fidelidade foi aplicado aos 30 strokes. Em todos eles, `rounded_current` reproduziu o ledger real com **MAE = 0, MAX = 0 e zero pixels com diferenca de suporte** na precisao exportada. Portanto, os resultados abaixo nao dependem de uma aproximacao que diverge da referencia para a formula atual.

Condicoes congeladas: preset `flat-oil-impasto` Round, textura desativada, wet mix desativado, depletion zero, viscosidade 0.75, sem selecao e sem alpha lock. O estudo nao mede cor final, iluminacao especular, normal completa nem tinta fisica. O resultado continua sendo `StrokeInkLedger.coverage` normalizado.

#### Resultados agregados

Oito dos 30 casos nao atravessaram uma mudanca efetiva de contagem de feixes; as variantes coincidem nesses casos. Nos **22 casos afetados**, o crossfade apresentou:

| Comparacao crossfade contra contagem continua | Resultado nos 22 casos |
|---|---:|
| MAE contra o coverage atual menor | 22/22 |
| MAX contra o coverage atual menor | 22/22 |
| P95 do gradiente menor | 22/22 |
| Reducao relativa media do MAE contra o continuo | 13.2% |
| Reducao relativa media do MAX contra o continuo | 26.5% |
| Reducao relativa media do P95 contra o continuo | 11.4% |

Comparado ao renderer atual, o crossfade reduziu a media do P95 dos gradientes condicionados ao suporte em **11.3%**, o maior gradiente adjacente medio em **6.9%** e a quantidade media de arestas com salto superior a 0.05 em **10.6%**. As estatisticas de gradiente consideram apenas arestas que tocam pixels de suporte do stroke; o fundo vazio nao entra no percentil.

Exemplos individuais:

| Stroke | P95 atual | P95 crossfade | MAX contra atual: continuo | MAX contra atual: crossfade |
|---|---:|---:|---:|---:|
| 36 px, figura-oito, pressao composta | 0.17697 | 0.14718 | 0.13785 | 0.10195 |
| 72 px, figura-oito, pressao alta | 0.13357 | 0.10452 | 0.12950 | 0.09070 |

Nos 22 casos afetados, o crossfade mudou o estado de suporte (coverage maior que 0.002) em media **348 pixels por stroke**, aproximadamente **1.60%** do suporte de referencia. Portanto, a melhora nao e uma simples mudanca de metrica: existe alteracao real, embora localizada, na regiao considerada pintada.

#### Decisao e limite da evidencia

O crossfade e o candidato numericamente mais promissor para reduzir as descontinuidades do campo de coverage. A Secao 3.15 mostra, porem, que esse ganho nao se traduz em vitoria universal de RGB e que a normal derivada do campo final depende da escala documental. A contagem continua e o crossfade permanecem como variantes de pesquisa.

**Nenhuma variante foi promovida para producao.** A Secao 3.15 mostra que o crossfade melhora coverage, shade e indicadores angulares nos 22 casos afetados, mas o RGB pareado favorece o crossfade em 18/22 e a media RGB contra a imagem atual e pior que a do continuo. A normal do campo max-unido tambem altera a iluminacao e depende da escala de amostragem; perfil de feixes, escala de normal e modelo de shading continuam sendo decisoes separadas.

A comparacao da normal do campo max-unido e da imagem RGB esta registrada na Secao 3.15. A proxima etapa deve comparar estimadores de gradiente (diferenca central, Sobel e derivadas suavizadas) na mesma escala documental e medir sua sensibilidade a resolucao. Depois, ampliar a matriz para viscosidade, grooves, impasto, tip, textura e depletion, sem promover o crossfade nem a normal do campo final para producao.

Arquivos de diagnostico locais (ignorados pelo Git):

- `oil_bristle_bundle_fullstroke_candidates.csv`: 90 linhas de metricas por stroke e variante.
- `oil_bristle_bundle_fullstroke_36px_compound_map.csv`: mapa 256x256 do ledger real e das tres variantes no caso composto de 36 px.

O exemplo e o protocolo sao os unicos arquivos de codigo/documentacao alterados nesta rodada. Nenhum arquivo de producao foi modificado. Todos os resultados sao normalizados e nao podem ser interpretados como micrometros, altura fisica ou volume de tinta
### 3.15 Normais derivadas do campo de altura final e imagem RGB

A Secao 3.14 demonstrou a diferenca entre contagem arredondada, continua e crossfade no campo normalizado de coverage. Esta etapa leva os quatro controles ate a imagem iluminada, com uma mudanca metodologica importante: as normais experimentais passam a ser calculadas **depois do stroke completo**, sobre o campo de altura/coverage final, ja combinado pelo maximo entre todos os segmentos. Isso evita estimar a normal de um segmento isolado quando outro segmento pode dominar a mesma regiao no ledger.

Comando:

~~~powershell
cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark -- --bundle-fullstroke-shading-candidates-only
~~~

#### Quatro variantes e referencias

Os mesmos 30 strokes da Secao 3.14 foram renderizados pelo `OilSweptStrokeRenderer` real. A imagem RGBA e o ledger real sao as referencias. O harness em pesquisa calcula:

- `rounded_current`: altura/coverage e aproximacao de normal/shade atuais do motor.
- `rounded_final_field_normal`: mesmo campo arredondado, mas normal obtida do gradiente do campo final max-unido.
- `continuous_final_field_normal`: contagem continua e normal obtida do campo final max-unido.
- `crossfade_final_field_normal`: relevo interpolado entre feixes inteiros vizinhos e normal obtida do campo final max-unido.

As tres variantes de campo final usam a mesma regra de derivacao de normal, a mesma iluminacao difusa/especular e a mesma composicao RGB. A variavel e o campo de altura/coverage que alimenta a derivacao. O campo final incorpora o maximo entre segmentos e, portanto, tambem os cruzamentos e sobreposicoes do stroke.

A normal e estimada por diferencas centrais no mapa documental, usando amostragem bilinear do campo final. O passo adotado nesta rodada e **1 px documental**, a escala nativa da grade. A implementacao usa `dH/dx` e `dH/dy` para construir o vetor normal e recalcula o shade a partir desse vetor. O alpha continua vindo da acumulacao do stroke. Textura, wet mix e depletion foram desativados para isolar relevo, normal e iluminacao.

#### Sensibilidade da normal a escala

A comparacao entre passos de diferenca central produziu:

| Passos comparados | Desvio angular medio | Desvio angular maximo |
|---|---:|---:|
| 0.5 px vs 1 px | 0.0000 graus | 0.0000 graus |
| 1 px vs 2 px | 2.7254 graus | 13.4020 graus |
| 2 px vs 4 px | 2.5850 graus | 12.4339 graus |

O resultado 0.5 px vs 1 px e uma equivalencia matematica da interpolacao bilinear usada: os dois passos produzem a mesma diferenca central neste raster. Nao representa convergencia independente em duas escalas. Ao aumentar o passo para 2 px, a normal muda em media 2.73 graus; para 4 px, muda mais 2.59 graus em media frente a escala de 2 px.

Portanto, a normal derivada de um Heightfield digital depende da escala de leitura. O passo de 1 px e uma convencao de amostragem documental usada no benchmark, nao uma escala fisica universal nem um parametro calibrado para tinta real. Qualquer arquitetura de normal/shading deve tornar essa escala explicita e testar seu comportamento em diferentes resolucoes.

#### Abordagem longitudinal por segmento descartada

Uma primeira tentativa estimou a derivada longitudinal por diferencas centrais, reavaliando o mesmo segmento swept em pontos deslocados ao longo da tangente. Foram usados 288 pares stroke/posicao/faixa transversal, com dabs reais do `BrushEngine`, dois caminhos, pressoes composta e alta e tamanhos de 24 a 72 px.

O passo foi varrido em 0.16, 0.08, 0.04, 0.02, 0.01 e 0.005 px. As diferencas entre derivadas sucessivas nao apresentaram convergencia monotona: em varios casos o erro cresceu ao reduzir o passo, especialmente em 0.01 -> 0.005 px. A quantizacao subpixel e a propria geometria local do swept tornam essa diferenca numerica sensivel ao passo. **Essa derivada por segmento foi descartada e nao alimenta as normais das imagens desta secao.** Os valores permanecem impressos no benchmark como diagnostico reproduzivel da hipotese rejeitada.

As auditorias independentes da fase/perfil de cerdas (972 diferencas centrais) e da funcao suave de altura (2.556 diferencas centrais) continuam passando com erro maximo inferior a 0.0000005. Elas verificam as formulas auxiliares, mas nao substituem a estimativa de normal do campo final adotada acima.

#### Fidelidade do metodo de producao

O controle `rounded_current` passou em **30/30 strokes**:
- coverage: MAE zero, MAX zero e zero pixels com divergencia de suporte;
- RGB final: zero pixels diferentes e erro maximo de canal zero.

Assim, a referencia experimental reproduz exatamente a saida RGB atual do motor quando conserva a aproximacao de normal de producao. A variante `rounded_final_field_normal` isola a mudanca de derivar a normal do campo max-unido, sem mudar a formula de contagem de feixes.

#### Resultados com normais do campo final

Nos **22 casos** em que o campo mudou em relacao ao metodo arredondado:

| Indicador, crossfade contra continuo | Casos em que crossfade melhora | Media do continuo | Media do crossfade |
|---|---:|---:|---:|
| MAE do coverage contra o metodo atual | 22/22 | 0.01803 | 0.01550 |
| MAE de shade contra rounded final-field normal | 22/22 | 0.008095 | 0.006945 |
| Desvio angular medio da normal | 22/22 | 1.1155 graus | 0.9561 graus |
| Desvio angular maximo medio da normal | 22/22 | 5.395 graus | 4.013 graus |
| MAE RGB pareado contra rounded final-field normal | 18/22 | 0.9491 | 0.8865 |

O crossfade reduziu o MAE RGB pareado medio em **6.6%** nos 22 casos afetados, mas perdeu para o continuo em quatro combinacoes:
- curva composta, 36 px, pressao alta: 0.9135 (continuo) vs 1.0404 (crossfade);
- figura-oito, 36 px, pressao alta: 1.0342 vs 1.2165;
- curva composta, 72 px, pressao baixa: 0.5108 vs 0.6758;
- figura-oito, 72 px, pressao baixa: 0.5791 vs 0.7264.

Quando comparadas diretamente com a imagem atual do motor em todos os 30 strokes, as medias do MAE RGB foram:
- `rounded_final_field_normal`: **1.9993**;
- `continuous_final_field_normal`: **2.4425**;
- `crossfade_final_field_normal`: **2.5257**.

Isso significa que o crossfade tem melhor resultado pareado que o continuo em 18 dos 22 casos afetados, mas sua media RGB contra o renderer atual e ligeiramente pior que a do continuo. A imagem atual nao e uma referencia fisica de verdade; e, contudo, o comportamento de compatibilidade que precisamos medir. Os dois comparadores respondem perguntas diferentes e nao devem ser confundidos.

#### Inspecao visual e decisao

Foram gerados e inspecionados o atlas 2x2 e o zoom 4x do stroke de 36 px, curva composta e pressao variavel:
- `oil_bristle_36px_tight_compound_pressure_pulse_final_field_normal_visual_atlas.bmp`;
- `oil_bristle_36px_tight_compound_pressure_pulse_final_field_normal_zoom_compare.png`.

As mudancas dos sulcos e da iluminacao sao localizadas e visiveis em ampliacao; em escala do stroke, as quatro imagens permanecem proximas. A inspecao nao demonstra uma melhoria visual universal do crossfade. O resultado tambem confirma que substituir a aproximacao de normal atual pela derivacao do campo final muda bastante a distribuicao de brilho, mesmo quando a altura arredondada permanece igual.

**Decisao: nenhuma variante foi promovida para producao.** O crossfade continua promissor para reduzir descontinuidades de coverage e para reduzir o desvio de shade/normal nos 22 casos afetados. Porem, o RGB final nao vence em todos os casos e sua media contra a saida atual e pior que a do continuo. A normal de campo final e conceitualmente mais alinhada a uma superficie documental max-unida, mas sua escala de derivacao precisa ser tratada como parte explicita do modelo.

A comparacao de estimadores, resolucao espacial e densidade de dabs foi registrada na Secao 3.16. A robustez por material, ponta, textura e depletion e o custo computacional foram medidos nas Secoes 3.17 e 3.18. As conclusoes permanecem limitadas a coverage normalizado e RGB; nao correspondem a altura fisica, micrometros, volume de tinta ou calibracao de oleo real.

Arquivos locais ignorados pelo Git:
- `oil_bristle_bundle_fullstroke_shading_candidates.csv`: 120 linhas, quatro variantes por stroke;
- `oil_bristle_36px_tight_compound_pressure_pulse_final_field_normal_visual_atlas.bmp`: atlas 2x2;
- `oil_bristle_36px_tight_compound_pressure_pulse_final_field_normal_zoom_compare.png`: recorte ampliado 4x.


### 3.16 Estimadores de gradiente, resolucao de leitura e densidade real de dabs

A Secao 3.15 mostrou que a normal derivada do campo final depende do passo documental. Esta etapa separa tres perguntas que nao devem ser misturadas:

1. Qual estimador de gradiente reduz a variacao angular local sem deslocar excessivamente a imagem?
2. O que acontece quando a mesma superficie e lida em uma grade mais grossa?
3. Quanto a sequencia real de dabs altera o campo final e as normais?

O estudo permanece em um harness de pesquisa no exemplo Rust. Nenhum kernel de producao, preset, documento ou formato de arquivo foi alterado.

Comando:

~~~powershell
cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark -- --bundle-gradient-estimator-matrix-only
~~~

#### Validacao analitica dos kernels

Foram comparados tres estimadores, todos expressos em pixels documentais:

- central_2tap: diferenca central simetrica com um vizinho de cada lado.
- sobel_3x3: derivada Sobel em uma dimensao combinada com suavizacao transversal 3x3.
- binomial_5x5: kernel derivativo [-1,-2,0,2,1] combinado com suavizacao binomial [1,4,6,4,1].

Antes do uso nos strokes, cada kernel foi aplicado a um plano sintetico com gradiente conhecido dH/dx = 0.013 e dH/dy = -0.021, e a um campo constante. Para cada estimador, foram verificados 286 componentes do gradiente no interior do plano, sem a regiao de borda afetada pelo padding.

| Estimador | MAE no plano | Erro maximo no plano | Maximo no campo constante |
|---|---:|---:|---:|
| Central 2-tap | 0.0000000043 | 0.0000000184 | 0 |
| Sobel 3x3 | 0.0000000030 | 0.0000000114 | 0 |
| Binomial 5x5 | 0.0000000012 | 0.0000000044 | 0 |

Os tres kernels recuperam o gradiente conhecido dentro da tolerancia de 1e-6 e produzem zero em um campo constante. Isso valida sinal, coeficientes e normalizacao do codigo experimental. Nao valida, por si so, qual filtro representa melhor a superficie de tinta.

#### Matriz de estimadores em strokes completos

Foram processados os mesmos 30 casos completos da matriz anterior: tamanhos de 12, 24, 36, 48 e 72 px; dois caminhos de estresse; tres envelopes de pressao. Cada caso foi avaliado com tres campos finais (rounded, continuous e crossfade) e tres estimadores, totalizando **270 combinacoes**.

Todos os estimadores recebem exatamente o mesmo campo de altura final max-unido. A unica variavel desta matriz e a derivacao do gradiente. A comparacao central na escala nativa e tambem um controle de identidade: ela precisa reproduzir exatamente a saida da implementacao anterior. Os 30 casos passaram por essa identidade, com desvio angular zero, shade MAE zero e RGB identico ao controle central.

Para quantificar a variacao local, normal_neighbor_mean_angle_deg mede o angulo entre cada par de normais horizontal ou vertical adjacentes no qual os dois pixels pertencem ao suporte pintado (height > 0.002). O P95 e o maximo sao calculados sobre os mesmos pares. A metrica nao inclui pares entre tinta e fundo, nao mede curvatura fisica e nao e uma especificacao de rugosidade metrologica.

Resultados medios nos 30 strokes, usando o campo rounded como referencia principal:

| Estimador | Desvio angular medio contra central | Roughness angular media entre vizinhos | P95 angular | Shade MAE contra central | RGB MAE contra o motor atual |
|---|---:|---:|---:|---:|---:|
| Central 2-tap | 0.0000 graus | 4.4616 graus | 9.5400 graus | 0 | 1.9993 |
| Sobel 3x3 | 1.2185 graus | 3.3628 graus | 7.5731 graus | 0.009696 | 2.3497 |
| Binomial 5x5 | 2.6348 graus | 2.0079 graus | 4.7145 graus | 0.018797 | 3.3008 |

O Sobel reduz a variacao angular media entre vizinhos em **24.6%** contra a diferenca central. O binomial 5x5 reduz essa variacao em **55.0%**. O P95 cai aproximadamente 20.6% com Sobel e 50.6% com o binomial. A reducao e sistematica nos tres campos finais; no crossfade, por exemplo, a roughness media passa de 4.0573 graus (central) para 3.0418 (Sobel) e 1.8400 graus (binomial).

A suavizacao tem custo visual. Na referencia rounded, a diferenca media das normais contra central e 1.2185 graus para Sobel e 2.6348 para binomial. O RGB MAE contra a imagem atual do motor passa de 1.9993 para 2.3497 e 3.3008, respectivamente. O Sobel altera menos a imagem que o binomial, mas nao preserva exatamente o comportamento atual. O binomial produz a menor variacao angular local, mas tambem o maior deslocamento de shading/RGB nesta matriz.

O resultado nao permite chamar o binomial de melhor superficie apenas porque seus pixels vizinhos tem normais mais parecidas. A diferenca central preserva a resposta de maior frequencia e a compatibilidade atual; Sobel ocupa um ponto intermediario; binomial remove mais variacao local junto com mais detalhe. A roughness angular e uma medida do campo calculado, nao uma medida independente da verdade fisica.

#### Sensibilidade a resolucao da grade de leitura

A mesma altura final 512x512 foi reduzida por media de area para pitches de 2 e 4 px documentais. O gradiente foi calculado na grade reduzida e os campos de gradiente foram reamostrados bilinearmente para a grade original antes da construcao das normais e do RGB.

A matriz contem seis strokes completos (12, 36 e 72 px; curva composta e figura-oito), tres campos finais e tres estimadores, totalizando **162 linhas**. A tabela abaixo resume o campo rounded:

| Estimador | Pitch | Desvio angular contra pitch nativo | Roughness angular media apos reamostragem | Shade MAE | RGB MAE contra nativo |
|---|---:|---:|---:|---:|---:|
| Central 2-tap | 1 px | 0 graus | 4.4882 graus | 0 | 0 |
| Central 2-tap | 2 px | 4.0410 graus | 1.1801 graus | 0.030227 | 2.8612 |
| Central 2-tap | 4 px | 5.4687 graus | 0.4329 graus | 0.040258 | 3.8057 |
| Sobel 3x3 | 1 px | 0 graus | 3.3456 graus | 0 | 0 |
| Sobel 3x3 | 2 px | 3.5730 graus | 0.8490 graus | 0.026908 | 2.5505 |
| Sobel 3x3 | 4 px | 4.8386 graus | 0.3318 graus | 0.036318 | 3.4280 |
| Binomial 5x5 | 1 px | 0 graus | 2.1108 graus | 0 | 0 |
| Binomial 5x5 | 2 px | 2.7499 graus | 0.5760 graus | 0.020654 | 1.9587 |
| Binomial 5x5 | 4 px | 3.8150 graus | 0.2132 graus | 0.028702 | 2.7029 |

A roughness menor na grade de 4 px decorre da remocao de detalhe pela media de area e pela reamostragem. Ao mesmo tempo, as normais se afastam da solucao nativa em varios graus e o RGB muda. Essa operacao **nao e um renderer 2x/4x independente** nem um estudo de convergencia por supersampling: ela mede somente a degradacao/reconstrucao de uma superficie ja rasterizada. Nao se pode usar a tabela para concluir que uma grade grossa e melhor, ou que uma grade fina corresponde a geometria fisica correta.

No crossfade, os desvios angulares contra o campo nativo foram um pouco menores que no campo arredondado em todos os pitches testados, mas continuaram relevantes: 3.6221 graus em 2 px e 5.0082 em 4 px com central; 3.2003 e 4.4664 com Sobel; 2.5418 e 3.6484 com binomial.

#### Sensibilidade a densidade real de dabs

Para separar a densidade de amostragem da escala de leitura do gradiente, o harness voltou a construir a sequencia real de dabs. A razao de espacamento do preset foi variada entre 0.04, 0.08 e 0.16; cada valor gera uma sequencia diferente no BrushEngine, e todo o ciclo do stroke foi preservado. A referencia nominal e 0.08.

Foram usados seis cenarios representativos: 12 px composto; 36 px composto com pressao baixa e composta; 36 px figura-oito; 72 px composto; 72 px figura-oito com pressao alta. O conjunto tem **162 comparacoes** (seis strokes, tres cadencias, tres campos de altura e tres estimadores).

| Spacing ratio | MAE de coverage contra 0.08 | Normal delta central | Normal delta Sobel | Normal delta binomial | RGB MAE central | RGB MAE Sobel | RGB MAE binomial |
|---|---:|---:|---:|---:|---:|---:|---:|
| 0.04 | 0.00133277 | 0.0837 graus | 0.0699 graus | 0.0425 graus | 0.1310 | 0.1222 | 0.1028 |
| 0.08 | 0 | 0 graus | 0 graus | 0 graus | 0 | 0 | 0 |
| 0.16 | 0.00309234 | 0.1868 graus | 0.1565 graus | 0.0946 graus | 0.2799 | 0.2626 | 0.2186 |

Nos seis casos escolhidos, a cadencia 0.04 fica mais proxima do resultado nominal 0.08 do que a cadencia 0.16. A diferenca de coverage e de RGB cresce quando o espacamento e aumentado. Isso e evidencia de sensibilidade da rasterizacao ao caminho de amostragem, nao prova de que 0.04 seja a cadencia ideal para todos os tamanhos, pressoes ou materiais. A matriz de densidade e um subconjunto deliberado de seis strokes, nao a matriz completa de 30 casos.

#### Inspecao visual e decisao

Foram gerados e inspecionados:
- oil_bristle_gradient_estimators_36px_tight_compound_pulse_3x3.bmp: linhas por campo de altura (rounded, continuous, crossfade) e colunas por estimador (central, Sobel, binomial);
- oil_bristle_gradient_estimators_36px_tight_compound_pulse_production.bmp: referencia RGB do motor atual.

No atlas, as diferencas entre estimadores sao visiveis, mas discretas na escala integral do stroke. As metricas confirmam que nao se trata apenas de diferenca de exibicao: roughness, direcao das normais, shade e RGB mudam de forma sistematica.

**Decisao: nenhum estimador foi promovido para producao.** A diferenca central permanece o controle de compatibilidade; Sobel 3x3 e o candidato mais equilibrado para uma proxima prova porque reduz cerca de um quarto da roughness angular com menor desvio de imagem que o binomial; binomial 5x5 permanece um limite de suavizacao mais forte, nao uma escolha aprovada. Nenhum deles foi comparado com um perfilometro ou com tinta a oleo fisica calibrada.

A robustez por material foi registrada na Secao 3.17; a distribuicao de divergencia local, os blends, o holdout e o custo dos pipelines fundidos foram medidos nas Secoes 3.19 a 3.21. Nenhum resultado promove uma mudanca de producao. A decisao de arquitetura ainda depende da auditoria do Heightfield persistente no documento, de dados metrologicos reais e da integracao com tiles, COW, historico, serializacao e compositor.

Arquivos locais ignorados pelo Git:
- oil_bristle_bundle_gradient_estimators.csv: 270 combinacoes em 30 strokes;
- oil_bristle_bundle_gradient_resolution.csv: 162 comparacoes de pitch;
- oil_bristle_bundle_gradient_pose_density.csv: 162 comparacoes de cadencia;
- oil_bristle_gradient_estimators_36px_tight_compound_pulse_3x3.bmp: atlas visual 3x3;
- oil_bristle_gradient_estimators_36px_tight_compound_pulse_production.bmp: referencia RGB do motor atual.

Todos os valores de altura/coverage continuam normalizados e adimensionais. Nenhuma dessas medidas representa micrometros, altura fisica ou volume de tinta.

### 3.17 Robustez do gradiente por material, formato da ponta, textura e depletion

A Secao 3.16 comparou os estimadores sobre campos de altura normalizados e mostrou que Sobel reduz a variacao angular local, mas altera a imagem final e tem maior custo. Esta etapa verifica se o comportamento se mantem quando os parametros materiais mudam. A pergunta nao e apenas se Sobel suaviza: e se a suavizacao continua util sem destruir caracteristicas que sao importantes para cada tipo de pincel.

A matriz foi executada pelo harness de pesquisa com os termos de mascara de ponta, textura e depletion reproduzidos a partir das funcoes deterministicas do engine. Antes de aceitar cada resultado, o mesmo stroke foi renderizado pelo OilSweptStrokeRenderer real e pelo rasterizador de pesquisa. O controle foi comparado em coverage e RGB.

Comando:

~~~powershell
cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark -- --bundle-material-robustness-only
~~~

#### Desenho experimental

Foi usado um teste de um fator por vez (OAT), mantendo os outros valores no baseline da configuracao de pesquisa. As 26 configuracoes foram:

| Fator | Valores testados |
|---|---|
| Viscosity | 0.35, 0.75, 1.00 |
| Bristle grooves | 0.00, 0.55, 1.00 |
| Impasto depth | 0.25, 0.65, 1.00 |
| Tip roundness | 0.20, 0.45, 0.90 |
| Tip shape | round, flat, chisel, rough-bristle |
| Texture | none 0; canvas-weave 0.25, 0.65 e 1.00; cold-press 0.65; charcoal-tooth 0.65 |
| Paint depletion | 0.00, 0.15, 0.50, 1.00 |

Cada configuracao usou quatro strokes reais:
- 12 px, curva composta, pressao composta;
- 36 px, curva composta, pressao composta;
- 36 px, figura-oito, pressao alta;
- 72 px, figura-oito, pressao alta.

Foram completados **104 strokes completos** (26 configuracoes x quatro strokes). Para cada stroke, foram avaliados os campos finais rounded e crossfade, cada um com diferenca central e Sobel. O CSV possui **416 linhas**. Texture e depletion foram ativados no preset real e na reproducao de pesquisa; o controle incluiu tambem a mascara tip shape e os termos de slope mascarados por tip.

#### Gate de fidelidade do renderer real

Todos os **104/104 strokes** passaram pelas verificacoes antes de as metricas de normal serem gravadas:
- MAE do coverage de controle <= 0.00002;
- erro maximo do coverage <= 0.001;
- zero pixels de divergencia de suporte;
- zero pixels RGB diferentes;
- erro maximo de canal RGB igual a zero.

O CSV repete os campos de controle em cada linha de estimador/altura: **416/416 linhas** registram o controle de producao exato. As colunas de diferenca de altura do candidato estao separadas das colunas de fidelidade do controle. Isso e importante porque o campo crossfade altera intencionalmente o relevo; essa diferenca nao deve ser contada como uma falha de reproducao do renderer atual.

#### Resultado: suavidade angular por familia de material

Os valores abaixo sao medias sobre os strokes daquela familia. A roughness angular e o angulo entre normais vizinhas no suporte pintado, conforme definido na Secao 3.16; nao e rugosidade fisica medida.

| Grupo / campo final | Central | Sobel | Reducao da variacao angular | RGB MAE central vs engine | RGB MAE Sobel vs engine |
|---|---:|---:|---:|---:|---:|
| Material/geometria, rounded | 4.6603 graus | 3.3880 graus | 27.3% | 2.1944 | 2.3880 |
| Material/geometria, crossfade | 4.1585 graus | 2.9874 graus | 28.2% | 2.8265 | 2.9786 |
| Texture, rounded | 4.3336 graus | 3.2482 graus | 25.0% | 1.8206 | 2.0780 |
| Texture, crossfade | 3.7639 graus | 2.7923 graus | 25.8% | 2.4527 | 2.6493 |
| Depletion, rounded | 3.2173 graus | 2.4464 graus | 24.0% | 1.6508 | 1.8202 |
| Depletion, crossfade | 2.7724 graus | 2.0918 graus | 24.5% | 2.1619 | 2.2881 |

O efeito de suavizacao e persistente: Sobel reduz a variacao angular media em aproximadamente 24-28% nos grupos comuns. Isso nao se traduziu em melhor compatibilidade RGB geral. Em 208 pares (26 configuracoes x quatro strokes x dois campos finais), Sobel teve RGB MAE menor que central em **28 pares**; central teve MAE menor em **180 pares**; nao houve empates. A media de RGB_MAE(Sobel) - RGB_MAE(central) foi **+0.181476**, portanto Sobel ficou mais distante da saida atual quando agregado sobre os casos pareados.

Esse comparador mede compatibilidade com o engine atual, nao proximidade da tinta fisica. Ainda assim, a taxa 28/208 vs 180/208 e evidencia contraria a promocao universal de Sobel.

#### Excecao relevante: rough-bristle

O tipo rough-bristle foi a excecao mais forte e repetida nos quatro strokes:
- Rounded: roughness angular media de **8.5022** para **4.6307 graus** (reducao de 45.5%).
- Crossfade: **8.5178** para **4.6612 graus** (reducao de 45.3%).
- RGB MAE contra o renderer atual, rounded: **2.3250** (central) para **1.6772** (Sobel).
- RGB MAE contra o renderer atual, crossfade: **2.3540** para **1.7097**.

Nos strokes selecionados, Sobel melhora tanto a continuidade angular quanto a compatibilidade RGB para esse formato de ponta. Esse sinal e suficientemente forte para justificar uma prova especifica para rough-bristle, mas nao autoriza inferir que qualquer pincel de cerdas, textura ou geometria de ponta tenha o mesmo comportamento.

#### Regioes em que Sobel perde

O aumento de grooves para 1.0 elevou bastante a variacao do campo, e Sobel reduziu essa variacao. Contudo, no stroke de 12 px, curva composta e pressao composta, a diferenca de RGB MAE contra o engine foi **+0.8956** para Sobel em relacao a central. O mesmo caso apareceu nas duas variantes de altura. Tambem houve perdas de compatibilidade em varios strokes de 12 px com roundness alta, grooves altos, impasto alto e viscosidade alta.

Existem excecoes adicionais em que Sobel melhora RGB, como alguns casos de impasto alto em 36/72 px e depletion maxima. Mas essas excecoes nao anulam o resultado pareado agregado. Uma decisao por nivel de parametro exigiria mais strokes e amostras, inclusive em pressoes intermediarias e trajetorias adicionais.

#### Decisao

**Nenhum estimador foi promovido para producao.** A diferenca central permanece a referencia geral de compatibilidade. Sobel continua sendo um candidato para casos especificos de relevo com maior variacao local, especialmente rough-bristle, mas precisa passar por uma matriz ampliada e inspecao visual focada antes de qualquer especializacao por material ou ponta. Nao usar a roughness angular isoladamente como objetivo: reduzir a variacao pode eliminar sulcos que fazem parte da aparencia pretendida.

Arquivos locais ignorados pelo Git:
- oil_bristle_gradient_material_robustness.csv: 416 linhas, 104 strokes completos, 26 configuracoes OAT;
- analyze_material_robustness.py e analyze_sobel_rgb_cases.py: scripts de agregacao e comparacao pareada.

Todos os valores de altura/coverage continuam normalizados e adimensionais. Nenhum deles representa micrometros, altura fisica, volume ou calibracao de tinta real.

### 3.18 Custo computacional e memoria dos estimadores

A Secao 3.17 mostrou que Sobel nao e uma substituicao universal, embora rough-bristle seja um caso de interesse. Antes de considerar um uso condicional, o custo de calcular a normal em uma superficie documental completa precisa ser conhecido.

Comando:

~~~powershell
cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark -- --bundle-gradient-cost-only
~~~

#### Metodo

Foram avaliados **36 casos**: seis configuracoes (baseline_round, rough_bristle, high_grooves, high_impasto, canvas_texture, depletion_050), tres strokes (12 px composto, 36 px composto, 72 px figura-oito) e dois campos finais (rounded e crossfade). Cada caso compara central e Sobel, gerando **72 linhas** no CSV.

O campo de entrada tem **512 x 512 pixels** e e construido antes da regiao cronometrada. A regiao medida inclui a geracao dos dois planos dH/dx e dH/dy, aplicacao do gradiente nas normais e no shade, leitura observavel por black_box e liberacao dos dois buffers. Nao inclui a rasterizacao do stroke, a composicao RGB completa nem o restante do ciclo do documento.

Foram feitos 4 blocos alternados de medicao (central->Sobel e Sobel->central), com tres warmups por estimador em cada bloco (**12 warmups totais**) e **21 amostras cronometradas por estimador/caso**. A ordem alternada reduz, mas nao elimina, vieses de cache e escalonamento. Mediana, P95 e media das amostras sao preservadas no CSV.

#### Resultados

A coluna agregada abaixo e a media das medianas por caso, nao a mediana de todas as amostras misturadas:

| Estimador | Media das medianas por caso | Throughput derivado por campo de 512 x 512 | Scratch por caso |
|---|---:|---:|---:|
| Central 2-tap denso | **1.6787 ms** | 156.2 Mpixel/s | **2,097,152 bytes** |
| Sobel 3x3 denso | **2.1531 ms** | 121.7 Mpixel/s | **2,097,152 bytes** |

A razao Sobel/central foi:
- media das 36 razoes por caso: **1.2858x**;
- mediana das 36 razoes: **1.2846x**;
- minimo: **1.2180x**;
- maximo: **1.4081x**.

Esses valores substituem a primeira leitura de custo, porque o benchmark foi endurecido para tornar observaveis os quatro planos completos de saida (normal_x, normal_y, normal_z e shade) com black_box; a medicao anterior tornava observavel apenas um pixel. A diferenca central/Sobel densa ficou cerca de **28.6%** mais lenta no Sobel. Os dois estimadores usam o mesmo scratch: duas grades f32 de 512 x 512, totalizando **2 MiB**. A implementacao com suporte ativo e stencil compartilhado e medida separadamente na Secao 3.21.

O runner tambem verifica o controle de producao para cada caso antes de cronometrar: coverage dentro dos limites de fidelidade, zero divergencia de suporte e RGB identico. As verificacoes de tamanho dos buffers confirmam o scratch de 2,097,152 bytes para ambos os estimadores.

#### Limites e decisao

Os tempos representam esta maquina, esta build Release, este tamanho de campo e esta implementacao especifica. Nao sao previsao de latencia para qualquer resolucao, GPU, dispositivo ou arquitetura de documento. Tambem nao incluem a criacao do campo pelo renderer ou a composicao completa da pintura. O custo adicional de Sobel e consistente nesta prova, mas deve ser medido novamente se o algoritmo, a arquitetura de tiles ou o processamento paralelo mudar.

**Decisao: nao adotar Sobel como estimador geral.** A reducao de roughness angular nao compensa por si so o afastamento RGB em 180/208 pares, e o caminho denso custa cerca de 1.29x. O caso rough-bristle permanece uma excecao promissora para estudo condicional. O blend parametrico, o holdout de strokes nao usados na escolha dos limiares e o custo do pipeline fundido foram medidos nas Secoes 3.19 a 3.21. A evidencia favorece estudar uma selecao restrita a rough-bristle, mas ainda nao autoriza mudar o renderer ou os presets de producao.

Arquivo local ignorado pelo Git:
- oil_bristle_gradient_estimator_cost.csv: 72 linhas, 36 casos, 21 amostras cronometradas por estimador/caso;
- analyze_gradient_cost.py: agregacao de mediana, P95, razao por caso e scratch.

Nenhuma mudanca foi aplicada ao kernel de producao, aos presets padrao ou ao formato do documento.


### 3.19 Distribuicao de divergencia local e selecao de blend central/Sobel

A Secao 3.17 mostrou que a discordancia entre diferenca central e Sobel depende fortemente do material e do tamanho do pincel. Uma media por stroke nao informa quantos pixels precisam realmente de suavizacao. Esta etapa mede a distribuicao por pixel e testa pesos fixos e locais, sem alterar o campo de altura.

#### Auditoria de divergencia

Foram usados oito cenarios de material/geometria, quatro strokes completos por cenario e os campos rounded e crossfade: **32 strokes e 64 distribuicoes**. O controle de coverage e RGB do renderer real passou em todos os strokes.

Alguns resultados representativos:
- Pincel redondo baseline, 36 px composto: divergencia angular media central/Sobel de aproximadamente **0.91 graus**, P95 de **2.01 graus**.
- rough-bristle, 36 px composto: media de **3.92 graus**, P95 de **9.47 graus** e maximo de **15.43 graus**.
- rough-bristle, 36 px figura-oito: media de **3.19 graus**, P95 de **8.71 graus**.
- rough-bristle, 72 px figura-oito: media de **2.22 graus**, P95 de **6.57 graus**.
- Grooves no maximo, 12 px composto: media de **4.49 graus**, P95 de **8.43 graus**.

A divergencia local confirma que o caso de cerdas tem um campo de normais muito mais sensivel. Ela nao demonstra, isoladamente, que Sobel seja mais proximo da pintura fisica; mede apenas o desacordo entre duas aproximacoes numericas do mesmo campo.

#### Matriz de pesos

Foram testados oito modos:
- Pesos fixos de Sobel: 0, 0.25, 0.50, 0.75 e 1.0.
- Adaptativos: transicao suave entre 1-4, 2-8 e 4-8 graus de discordancia angular.

O algoritmo adaptativo calcula a diferenca central e Sobel por pixel. Quando a discordancia fica abaixo do limite inferior, preserva o central; acima do limite superior, usa Sobel; no intervalo, aplica smoothstep. O calculo angular usa comparacao por cosseno ao quadrado para os casos que saturam nos extremos e uma aproximacao polinomial de acos apenas na faixa intermediaria.

O teste de equivalencia numerica percorreu **12.003 amostras angulares**: erro maximo do peso igual a zero na grade de teste e erro maximo de angulo de **1.7619e-8 graus**.

A matriz de imagem usou oito cenarios, quatro strokes completos e dois campos finais, produzindo **512 linhas** (32 strokes x dois campos x oito modos). Todos os controles do renderer real passaram.

#### Resultado agregado

| Modo | RGB MAE vs engine | Variacao angular entre vizinhos | Peso Sobel medio |
|---|---:|---:|---:|
| Central | 2.5015 | 5.1869 graus | 0.000 |
| Fixo 0.25 | 2.5019 | 4.7387 graus | 0.250 |
| Fixo 0.50 | 2.5165 | 4.3176 graus | 0.500 |
| Fixo 0.75 | 2.5515 | 3.9405 graus | 0.750 |
| Adaptativo 1-4 graus | 2.5030 | 4.0540 graus | 0.220 |
| Adaptativo 2-8 graus | **2.4780** | 4.4991 graus | 0.080 |
| Adaptativo 4-8 graus | 2.4788 | 4.7021 graus | 0.045 |
| Sobel integral | 2.6133 | **3.6399 graus** | 1.000 |

Os numeros mostram um compromisso, nao uma dominancia:
- O adaptativo 2-8 reduziu a media de RGB MAE contra o engine em **0.0235** em relacao ao central, com **32 pares melhores, 23 piores e 9 empates** em 64 comparacoes pareadas.
- O adaptativo 4-8 teve quase a mesma media RGB (2.4788), com peso medio ainda menor; empatou em 31 dos 64 pares da matriz agregada.
- O Sobel integral reduz mais a variacao angular, mas tem RGB MAE maior que o central no agregado.
- O adaptativo 2-8 usa peso Sobel medio de apenas **8%**: preserva o central na maior parte do suporte e intervem nos pixels de maior discordancia.

A excecao principal continua sendo rough-bristle: o adaptativo reduz a rugosidade local e melhora a compatibilidade RGB nos strokes testados. Em contrapartida, no caso generico de grooves altos e pincel de 12 px, o adaptativo 2-8 elevou o RGB MAE em aproximadamente **0.60** num dos pares; portanto, o criterio angular nao pode ser aplicado globalmente a todo material.

#### Inspecao visual

Foi gerado oil_bristle_gradient_blend_visual_atlas_36px.bmp, com quatro linhas de cenarios (baseline 12 px, baseline 36 px, rough-bristle 12 px e rough-bristle 36 px) e quatro colunas (renderer, central, adaptativo 2-8 e Sobel). As diferencas sao discretas na escala geral dos strokes redondos e mais visiveis nos sulcos e highlights do rough-bristle. A inspecao nao substitui a metrica nem prova correspondencia com oleo fisico.

**Decisao: nenhum blend foi promovido para producao.** O adaptativo 2-8 e o melhor compromisso geral desta matriz, mas o ganho RGB medio e pequeno e ainda ha perdas localizadas. O caso rough-bristle justifica uma prova condicional separada. O limiar angular continua empirico, nao uma constante fisica.

Arquivo local ignorado pelo Git:
- oil_bristle_gradient_disagreement_distribution.csv: 64 distribuicoes;
- oil_bristle_gradient_blend_selection.csv: 512 comparacoes;
- oil_bristle_gradient_blend_visual_atlas_36px.bmp: atlas 4 x 4;
- analyze_gradient_disagreement.py e analyze_gradient_blends.py: analises agregadas.

### 3.20 Holdout de strokes e gate condicional por formato da ponta

Uma regra por tipo de ponta pode apenas memorizar os strokes da matriz anterior. Para reduzir esse risco, foi executado um holdout com combinacoes de tamanho, geometria e pressao nao usadas na escolha dos limiares adaptativos.

#### Desenho do holdout

Foram usadas **13 configuracoes de material**:
- baseline redondo;
- rough-bristle baseline, grooves no maximo, viscosidade 0.35, roundness 0.20, roundness 0.90, textura canvas-weave 0.65 e depletion 0.50;
- grooves no maximo no pincel redondo;
- impasto no maximo;
- ponta chisel;
- textura canvas-weave 0.65;
- depletion 0.50.

Cada configuracao foi testada em quatro combinacoes reservadas:
- 12 px, curva composta, pressao steady-low;
- 24 px, figura-oito, pressao steady-low;
- 48 px, curva composta, pressao steady-high;
- 72 px, figura-oito, pressao composta.

Total: **52 strokes completos**, dois campos finais (rounded e crossfade) e quatro pipelines (central, adaptativo 2-8, Sobel e tip-gated), resultando em **416 linhas**.

A regra tip-gated executa o adaptativo 2-8 somente quando tip_shape_id == rough-bristle; para as demais pontas, executa exatamente a diferenca central.

#### Gate de fidelidade

Todos os **52/52 strokes** passaram antes da comparacao:
- coverage de controle dentro das tolerancias;
- divergencia de suporte igual a zero;
- RGB do renderer real identico ao controle de pesquisa.

Os campos de controle foram repetidos em todas as linhas: **416/416** sem erro. A equivalencia do gradiente sobre suporte ativo foi verificada tanto no campo rounded quanto em crossfade.

#### Resultado pareado

Em **104 pares** (52 strokes x dois campos finais), contra central:
- Adaptativo 2-8 geral: **77 melhores, 19 piores e 8 empates**; delta medio de RGB MAE **-0.18485**.
- Sobel integral: 70 melhores, 34 piores e nenhum empate; delta medio **-0.17695**.
- Tip-gated: **56 melhores, zero piores e 48 empates**; delta medio **-0.18327**.

Os 56 ganhos do tip-gated correspondem aos sete cenarios rough-bristle (baseline, high-grooves, low-viscosity, duas roundness, textura e depletion), quatro strokes cada e dois campos finais. Cada cenario rough-bristle venceu **8/8 pares**. Para os outros seis cenarios de ponta nao rough-bristle, o pipeline produziu a mesma normal e o mesmo RGB do central, resultando nos 48 empates.

O adaptativo geral tambem foi consistente nos sete grupos de rough-bristle, mas apresentou perdas em algumas combinacoes de materiais sem essa ponta, especialmente grooves altos. A selecao por ponta preserva o comportamento conhecido nesses casos em vez de aplicar o filtro onde a evidencia nao mostrou beneficio.

#### Limites e decisao

O holdout reforca a hipotese de que o beneficio observado esta ligado ao formato rough-bristle, e nao a todos os strokes de oleo. Contudo, continua limitado a um conjunto definido de curvas, tamanhos e envelopes de pressao. O teste de roundness, textura e depletion ampliou as interacoes, mas nao cobre todas as combinacoes possiveis nem a variabilidade de entrada de uma sessao real de pintura.

**Decisao: manter tip-gated como candidato de pesquisa, sem integracao no renderer de producao.** O fato de nao ter perdas neste holdout nao constitui garantia universal; trata-se de 52 strokes sinteticos completos, em quatro familias de trajeto/pressao. A ampliacao sintetica de trajetorias, perfis de pressao e espacamentos esta registrada na Secao 3.22. Ainda falta comparacao visual cega com artistas e validacao em uma sessao de pintura completa antes de promover a especializacao.

Arquivo local ignorado pelo Git:
- oil_bristle_gradient_blend_holdout.csv: 416 linhas, 52 strokes completos, 13 configuracoes e quatro pipelines;
- analyze_gradient_holdout.py: comparacao pareada e verificacao de fidelidade.

### 3.21 Custo do pipeline fundido central/Sobel e especializacao tip-gated

A Secao 3.20 identificou um candidato que preserva central nos materiais sem rough-bristle e aplica adaptacao somente a essa ponta. Antes de considerar a arquitetura, o custo precisa ser medido no caminho fundido que calcula um unico stencil 3 x 3 e grava somente dois planos de gradiente.

#### Metodo

Foram medidos **36 casos**: seis configuracoes (baseline redondo, rough-bristle, grooves altos, impasto alto, canvas-texture e depletion 0.50), tres strokes (12 px composto, 36 px composto e 72 px figura-oito) e dois campos finais. Cada caso executou seis pipelines: central, fixed 0.25, adaptativo 1-4, adaptativo 2-8, tip-gated e Sobel.

Cada pipeline teve **12 warmups** (tres em cada um de quatro blocos alternados) e **21 amostras cronometradas** por caso. O runner foi executado em **duas invocacoes Release independentes**, mantendo e agregando as medianas de cada caso; as duas matrizes completas foram preservadas em CSVs separados. O benchmark tornou observaveis os quatro planos completos de saida (normal_x, normal_y, normal_z, shade) com black_box, evitando que o compilador elimine pixels nao lidos.

A equivalencia do gradiente calculado apenas no suporte ativo contra a implementacao densa foi verificada em ambos os campos de altura, com erro maximo <= **1e-7**. O caminho adaptativo fundido foi comparado ao calculo em dois passes; o maior erro de normal/shade foi **1.19e-7**, abaixo do limite **1e-6**. Todos os pipelines usaram duas grades f32 de 512 x 512, **2,097,152 bytes (2 MiB)** de scratch.

#### Custo observado

Os valores sao a media das medianas por caso nas duas execucoes independentes, ambas na mesma maquina e build Release:

| Pipeline | Media das medianas |
|---|---:|
| Central com suporte ativo | **1.0061 ms** |
| Sobel com suporte ativo | 1.0396 ms |
| Tip-gated adaptativo 2-8 | **1.0546 ms** |
| Blend fixo 0.25 | 1.0977 ms |
| Adaptativo 2-8 geral | 1.2184 ms |
| Adaptativo 1-4 geral | 1.3056 ms |

Na media das razoes por caso das duas execucoes, Sobel/central foi **1.0301x**. O Sobel com suporte ativo ficou, portanto, cerca de **3.0%** acima do central nesta implementacao. Isso e diferente do caminho denso medido na Secao 3.18: ali a razao foi **1.2858x**. O suporte ativo e o compartilhamento de um stencil mudam o custo e devem ser preservados como parte da comparacao de arquitetura.

O pipeline tip-gated ficou **4.9%** acima do central na media das razoes por caso das duas execucoes. A razao media do adaptativo 2-8 geral foi 1.1906x e a do adaptativo 1-4 foi 1.2660x. Desagregado por material, a media das razoes tip-gated/central foi aproximadamente:
- baseline redondo: 1.040x;
- canvas texture: 0.999x;
- depletion 0.50: 1.005x;
- grooves altos: 1.005x;
- impasto alto: 0.993x;
- rough-bristle: **1.252x**.

A media geral depende da proporcao real de strokes rough-bristle; ela nao e uma previsao de carga de trabalho de usuarios. Nos casos com essa ponta, o adaptativo executa trabalho extra e foi aproximadamente **25.2%** mais lento que central na media das duas execucoes. Os tempos absolutos variaram pouco entre os dois processos, mas as razoes por caso sao a comparacao principal e devem ser novamente medidas se o hardware ou a estrategia de paralelismo mudar.

#### Decisao e limites

**O pipeline tip-gated e o candidato mais promissor, mas nao foi promovido.** No holdout, melhorou a compatibilidade RGB em todos os pares rough-bristle testados e preservou exatamente o central nos demais. O custo medio equilibrado ficou proximo do central, embora o grupo rough-bristle tenha custo adicional mensuravel.

Os tempos referem-se a esta maquina, build Release, campos 512 x 512, suporte ativo e apenas o calculo/aplicacao de gradientes em normais/shading. Nao incluem rasterizacao do stroke, composicao RGB completa, GPU, UI ou ciclo de vida do documento. O scratch de 2 MiB cobre apenas os dois planos temporarios de gradiente, nao a memoria total da superficie, do ledger ou do documento.

A ampliacao sintetica de trajetorias, pressao e cadencia foi executada na Secao 3.22. A proxima prova antes de qualquer integracao e recolher strokes reais de artistas, fazer comparacoes visuais cegas e medir o impacto numa sessao de pintura completa e em diferentes tamanhos/resolucoes. A decisao final deve manter um caminho de compatibilidade e ser revogavel por material/ponta.

Arquivos locais ignorados pelo Git:
- oil_bristle_gradient_blend_cost.csv: matriz mais recente, 216 linhas;
- oil_bristle_gradient_blend_cost_runB.csv e oil_bristle_gradient_blend_cost_runC.csv: duas execucoes independentes, 216 linhas cada, seis pipelines e 36 casos por execucao;
- oil_bristle_gradient_blend_selection.csv: 512 comparacoes da matriz de selecao;
- oil_bristle_gradient_blend_holdout.csv: 416 comparacoes de holdout;
- analyze_gradient_blend_cost.py, analyze_gradient_blends.py e analyze_gradient_holdout.py: scripts de analise.

Nenhuma alteracao foi aplicada ao kernel de producao, aos presets padrao ou ao formato do documento.


### 3.22 Holdout ampliado: geometria, pressao e cadencia de entrada

A matriz anterior concentrava-se em duas familias de trajetoria e poucas combinacoes de pressao. Esta etapa amplia o conjunto sintetico para verificar se a especializacao tip-gated continua consistente quando a geometria, a curva de pressao e a densidade de poses variam de forma independente.

Comando:

~~~powershell
cargo run --release --manifest-path crates/aladyn-engine/Cargo.toml --example heightfield_oil_multires_resolution_benchmark -- --bundle-gradient-motion-cadence-holdout-only
~~~

#### Desenho experimental

Foram renderizados **120 strokes completos**: dois materiais x cinco trajetorias x quatro perfis de pressao x tres razoes de espacamento. Cada stroke gerou dois campos finais (rounded e crossfade) e quatro pipelines (central, adaptativo 2-8 graus geral, Sobel integral e tip-gated adaptativo 2-8 graus), totalizando **960 linhas** e 240 comparacoes campo/metodo pareadas.

| Tamanho | Trajetoria sintetica |
|---:|---|
| 18 px | tight compound, com inflexoes compostas |
| 24 px | figura-oito com cruzamento |
| 36 px | zigue-zague arredondado com oscilacao secundaria |
| 48 px | espiral de raio decrescente |
| 72 px | Lissajous multi-loop com cruzamentos |

Os perfis de pressao foram: steady low (0.30), compound pulse (0.28-0.95), ramp-up/plateau/release (0.28-0.95) e triple pulse (0.28-0.95). As razoes spacing_ratio do preset foram 0.04, 0.08 e 0.14. Esses valores alteram a geracao real de poses no BrushEngine; nao sao reamostragem posterior de um stroke ja rasterizado.

Os materiais foram limitados deliberadamente ao controle redondo e a ponta rough-bristle. Isso isola a pergunta principal desta etapa: a regra deve ativar a adaptacao somente onde a evidencia anterior identificou beneficio e permanecer exatamente neutra fora desse envelope?

#### Controles e fidelidade

Em todas as 960 linhas:
- o controle de altura do renderer de producao teve MAE **0**, erro maximo **0** e divergencia de suporte **0**;
- a imagem RGB de producao teve **zero pixels alterados** e erro maximo de canal **0**;
- a equivalencia entre o caminho adaptativo fundido e o calculo em dois passes permaneceu abaixo de 1e-6;
- o candidato tip-gated no material redondo produziu os mesmos planos de normal e shade do central.

O erro entre os campos finais de pesquisa e o renderer atual continua sendo medido separadamente. Ele nao e um erro do controle de producao, nem representa altura fisica.

#### Resultado pareado por stroke

Para evitar contar os dois campos finais como strokes independentes, cada resultado abaixo agrega rounded e crossfade dentro de cada stroke. Assim, cada material tem 60 unidades pareadas independentes.

| Material / pipeline vs central | Melhores / piores / empates | Delta medio de RGB MAE |
|---|---:|---:|
| Redondo, adaptativo 2-8 geral | 42 / 18 / 0 | +0.019061 |
| Redondo, Sobel integral | 0 / 60 / 0 | +0.342264 |
| Redondo, tip-gated | 0 / 0 / 60 | 0.000000 |
| Rough-bristle, adaptativo 2-8 | **60 / 0 / 0** | **-0.570368** |
| Rough-bristle, Sobel integral | **60 / 0 / 0** | **-0.756770** |
| Rough-bristle, tip-gated | **60 / 0 / 0** | **-0.570368** |

Nos 60 strokes rough-bristle, o adaptativo tip-gated melhorou ambos os campos finais em todos os strokes: **120/120 pares de campo**. A mesma consistencia apareceu nas cinco geometrias (12/12 strokes por geometria), nos quatro perfis de pressao (15/15 por perfil) e nas tres razoes de espacamento (20/20 por razao). No material redondo, os 60 strokes permaneceram exatamente iguais ao central.

A leitura agregada de RGB MAE no rough-bristle foi 2.423283 com central, 1.852915 com adaptativo e 1.666513 com Sobel. O Sobel integral, portanto, ficou mais proximo da imagem produzida pelo renderer atual nesta metrica; porem, tambem suavizou mais a variacao angular local. A media do angulo entre normais vizinhas foi 8.653615 graus com central, 5.859605 com adaptativo e 4.536298 com Sobel. A mudanca media de shade contra central foi 0.014730 no adaptativo e 0.028035 no Sobel.

Isso registra um trade-off: Sobel integral altera mais fortemente o relevo e melhora mais a compatibilidade RGB do rough-bristle; o adaptativo 2-8 preserva uma parte maior da variacao local. Nenhuma dessas duas propriedades prova, por si so, que o resultado seja visualmente preferivel ou fisicamente mais fiel.

#### Interpretacao, limites e decisao

**A evidencia sintetica para manter o gate por ponta foi ampliada e ficou consistente nos cinco desenhos de trajetoria, quatro perfis de pressao e tres cadencias testadas.** O tip-gated nao altera o caminho redondo e ativa a adaptacao somente para rough-bristle neste harness.

**Nenhum pipeline foi promovido para producao.** O comparador RGB mede compatibilidade com o renderer atual, nao verdade fisica nem preferencia artistica. As curvas de movimento e pressao sao deterministicas e sinteticas; nao representam a distribuicao de gestos, oscilacoes, latencia, jitter ou eventos perdidos de uma mesa digitalizadora real. A prova tambem nao inclui avaliacao cega, sessao completa de pintura, GPU, compositor final ou ciclo de vida do documento.

O proximo gate passa a ser a captura de entradas reais de artistas sem alterar o rasterizador: preservar amostras originais de coordenada, timestamp, pressao e inclinacao; registrar dispositivo, transformacao de viewport, preset e parametros resolvidos; exportar a sequencia sem suavizacao ou reamostragem oculta; e associar cada captura a uma comparacao visual cega com identificadores de pipeline randomizados. A captura deve separar os eventos recebidos do dispositivo das poses/dabs derivadas pelo BrushEngine, para permitir auditar onde a amostragem foi alterada.

Artefatos desta etapa:
- CSV local ignorado pelo Git, oil_bristle_gradient_motion_cadence_holdout.csv: 960 linhas, 120 strokes completos, dois materiais, cinco trajetorias, quatro pressoes, tres espacamentos e quatro pipelines.
- Analisador versionado, crates/aladyn-engine/examples/analyze_heightfield_oil_motion_cadence.py: validacao de pareamento, controles, neutralidade do gate e agregacao por stroke.

Nenhum codigo de producao, preset padrao ou formato do documento foi alterado nesta etapa.

### 3.23 Auditoria da entrada real da caneta e contrato de captura/replay

Esta auditoria foi somente leitura. O caminho de entrada existente foi rastreado da camada WebView2 ate o motor Rust. A conclusao e que o projeto ja possui uma boa **telemetria de entrega**, mas ainda nao possui uma captura lossless e reproduzivel de strokes reais.

#### Caminho efetivo de um stroke

~~~text
WebView2 PointerEvent
  -> CanvasViewport
  -> getCoalescedEvents() em ordem
  -> clientX/clientY mapeados para coordenadas do documento
  -> normalizacao de pressure e tilt
  -> PointerSample { x, y, pressure, tiltX, tiltY, timestampMs }
  -> StudioBridge adapter
  -> NativeEngineSessionClient (fila FIFO, sequencia e ACK)
  -> NativePointerSample no host Tauri
  -> AladynPaintingEngineFacade
  -> Engine::begin_stroke / move_stroke
  -> pressure calibration
  -> StrokeEngine stabilization e emit_spaced_samples
  -> BrushEngine::build_dabs_for_sample
  -> rasterizacao dos dabs
~~~

A fonte das amostras por contato e o Pointer Events do WebView2. O modulo Tauri tablet_win32 consulta GetPointerDevices e GetPointerDeviceProperties para inventariar dispositivos e capacidades HID, mas nao entrega uma segunda corrente de amostras. O contrato NativeTabletInfo inclui nome, classe integrada/externa, contatos maximos, faixa logica de pressao, tilt, twist e disponibilidade das propriedades. Ele nao exporta um identificador de dispositivo que possa ser associado ao PointerEvent.pointerId. Esse ID e apenas a identidade do ponteiro dentro do fluxo WebView, nao um serial HID.

#### O que a captura v2 efetivamente preserva

A captura atual esta implementada em src/ui/core/canvas-viewport/pen-input-diagnostics.ts e e ligada em src/ui/boundary/index.tsx ao tab Caneta do Developer Inspector.

| Etapa | Comportamento verificado |
|---|---|
| Pointer down | Mapeia para documento, normaliza e envia um PointerSample; notifica o recorder depois do envio ao bridge |
| Pointer move | Recupera eventos coalescidos, preserva a ordem, inclui o evento pai se ele acrescentar informacao, mapeia/normaliza e envia cada amostra |
| Recorder v2 | Armazena apenas pressure, tiltX, tiltY e timestampMs |
| Contagem | Preserva contagem total, eventos, coalescidas, invalidas, timestamps regressivos e estatisticas de pressao/tilt |
| Buffer | Ring buffer de 4096 amostras; o JSON exporta a janela retida, nao toda a sequencia quando ha overflow |
| Entrega nativa | Correlaciona requestId, sessionId, sequence, contagem de amostras, timestamps extremos, ACK/uncertain e round-trip |
| Inventario | Exporta a lista Windows de dispositivos e capacidades consultadas |

A captura v2 observa exatamente os PointerSample normalizados enviados pelo canvas, mas descarta varios campos antes de exportar. PenInputSampleBatch recebe pointerId e phase, porem o recorder nao os preserva nas amostras. O tipo armazenado PenInputDiagnosticSample nao possui x/y. Tambem nao guarda clientX/clientY, pressao anterior a normalizacao, buttons/button, twist, dimensoes do contato ou outros campos do PointerEvent.

A v2 nao grava pointerup nem pointercancel; portanto, nao delimita strokes e nao permite separar liftoff normal de cancelamento. O relatorio tambem nao inclui um snapshot completo do preset resolvido, da calibracao de pressao, do viewport ou do documento base. A lista HID anexada ao export e contexto de inventario, nao uma identificacao provada da caneta que gerou cada evento.

**Conclusao:** a v2 e adequada para diagnosticar distribuicao de pressao/tilt, frequencia aparente e confirmacao de entrega. Nao deve ser usada como arquivo de replay, dataset espacial ou prova de que todas as amostras antigas de uma sessao longa foram preservadas.

#### Uma segunda classe de artefato: Stroke Replay Capture v1

A recomendacao arquitetural foi materializada como um artefato separado, aladyn.stroke-replay/v1, implementado na Secao 3.24. O contrato de diagnostico aladyn.pen-input-diagnostics/v2 permanece inalterado. Sao duas finalidades diferentes:

- *Diagnostico*: estatisticas, buffers recentes e observabilidade de entrega.
- *Replay*: sequencia completa, ordenada e sem descarte silencioso, suficiente para reconstruir a entrada que o motor recebeu e o contexto em que a processou.

O novo artefato deve conter quatro fluxos correlacionados, sem fundi-los num unico conceito de "amostra":

1. **Eventos fisicos observados pelo WebView2.** pointerdown, pointermove, pointerup e pointercancel, incluindo o motivo quando conhecido. Em movimentos, preservar a lista efetivamente retornada por getCoalescedEvents() e o evento pai quando o helper o acrescentar. Cada item deve preservar o indice/origem dentro do lote, pointerId local, pointerType, isPrimary, clientX/clientY, button/buttons, timeStamp e os campos disponiveis de pressure, tiltX/Y, twist, tangentialPressure, width/height, altitudeAngle e azimuthAngle. Campos ausentes ou nao finitos devem permanecer distinguiveis de um zero real.

2. **Amostras mapeadas e enviadas ao bridge.** Para cada evento-fonte que gere uma amostra, guardar o PointerSample exato enviado: x/y do documento, pressure apos normalizacao, tilt apos fallback, timestampMs e indice do evento bruto correspondente. A coleta bruta e a conversao devem ocorrer numa unica leitura ordenada do evento/coalesced list, para evitar que duas chamadas a getCoalescedEvents produzam sequencias diferentes.

3. **Comandos que afetam a simulacao do stroke.** Registrar em ordem pointer_down, cada amostra de pointer_move, tick_stroke_catchup com o currentTimeMs exato, pointer_up e pointer_cancel. Preservar os limites de cada evento de movimento e os indices de amostras associados. A captura deve distinguir o que veio do dispositivo do que foi solicitado pelo scheduler da aplicacao.

4. **Entrega e ambiente de reproducao.** Associar os eventos de entrega nativa existentes (session, sequence, contagem e ACK) sem duplicar payload. Guardar o commit do aplicativo/motor, versoes de runtime relevantes, performance.timeOrigin, viewport CSS rect, zoom/pan/rotacao/flip, devicePixelRatio, dimensoes do documento, preset resolvido, calibracao de pressao, cor, simetria, selecao, alpha-lock e estado inicial do documento/camada. O inventario Windows deve ser uma fotografia datada do ambiente. A identificacao do dispositivo ativo deve ser informada como desconhecida ou anotada manualmente; nao inferir uma ligacao entre pointerId e um item do inventario.

#### Por que o replay precisa de mais que os eventos fisicos

O motor nao rasteriza diretamente cada PointerEvent. No begin_stroke e em cada move_stroke, ele aplica PressureCalibrationSpec, executa StrokeEngine::stabilize_sample, estima velocidade e deriva espacamento com base no preset. emit_spaced_samples pode produzir varias poses entre amostras fisicas; a quantidade pode ser limitada por limites de dabs dependentes do raio. Cada pose alimenta BrushEngine::build_dabs_for_sample e a rasterizacao.

Ha ainda dois comandos de controle que alteram o resultado:

- O loop RAF do CanvasViewport chama tickStrokeCatchup(performance.now()) quando um stroke continua ativo e houve pelo menos 20 ms sem movimento. Esse comando pode gerar amostras suavizadas e dabs adicionais sem um novo evento do dispositivo. Os timestamps e a ordem desses ticks precisam ser reproduzidos.
- pointer_up chama end_stroke, que esvazia o lookahead restante e aplica o taper final. pointer_cancel chama cancel_stroke e descarta esse caminho de finalizacao.

Logo, uma lista de coordenadas com pressao nao e suficiente para reproduzir a pintura. O arquivo deve armazenar a sequencia ordenada de entrada e comandos de controle. O replay deve usar o mesmo commit, preset, calibracao e documento inicial. Se a saida do replay nao reproduzir o hash/estado de referencia sob o mesmo build, a proxima investigacao deve adicionar uma trilha derivada de poses/dabs no motor de pesquisa; nao assumir que a telemetria de input prova equivalencia interna.

#### Restricoes para implementacao

- Captura explicitamente opt-in, local e de pesquisa; nao altera o renderizador nem o protocolo persistente do documento.
- Nao adicionar um segundo caminho Windows Raw Input/WM_POINTER para amostras. Isso criaria duas fontes de gesto; WebView2 continua sendo a fonte usada pelo produto. A enumeracao Tauri permanece apenas metadado do ambiente.
- Nao reutilizar o ring buffer v2 como arquivo de replay. Um replay parcial e invalido: limite de memoria deve ser medido, e qualquer overflow deve marcar a captura como incompleta e impedir sua apresentacao como dataset lossless.
- A captura deve registrar um stroke completo desde down ate up/cancel, com identificador local e ordem monotona dos eventos. Uma captura interrompida por perda de foco/ponteiro deve ser marcada como interrompida, nunca fechada artificialmente como sucesso.
- Quando desligada, a captura nova nao deve introduzir serializacao, alocacao de arrays ou IPC no caminho de pintura. Quando ligada, a extracao de campos brutos deve acontecer apenas uma vez por evento/batch e nao deve mudar os valores enviados ao bridge.
- O documento inicial precisa ser reproduzivel. Preferir uma camada/documento de teste controlado e guardar o snapshot ou um arquivo base com hash; nao executar comparacoes de replay sobre um estado inicial desconhecido.
- pointerId identifica o fluxo do navegador, nao o modelo ou serial fisico do dispositivo. O inventario HID deve ser guardado como contexto, e a identidade ativa deve permanecer explicitamente nao vinculada quando nao puder ser provada.

#### Gates de validacao antes de coletar o dataset de artistas

1. Testes unitarios provam ordem e correspondencia 1:1 entre eventos brutos, coalescidas e PointerSample mapeado, incluindo evento pai duplicado/nao duplicado, valores nao finitos e fallback de normalizacao.
2. Testes de ciclo de vida cobrem down/move/up, cancel, lost pointer capture, troca de ponteiro e strokes interrompidos.
3. Testes de scheduler registram e reproduzem os ticks de catch-up com os mesmos performance.now e na mesma ordem dos eventos do pointer.
4. Teste de overflow comprova que uma captura incompleta e marcada como invalida; nao ha descarte circular silencioso no artefato lossless.
5. Replay sobre o mesmo documento inicial, build, preset e calibracao reproduz o hash/estado de saida de referencia. O processo deve declarar quais partes sao bit-exact e quais usam tolerancia numerica.
6. A captura desligada mantem o mesmo fluxo de bridge e os mesmos resultados do renderer, sem comandos adicionais.

**Decisao desta auditoria:** nao alterar o renderer, PointerSample do contrato de producao, protocolo de sessao nativa ou formato do documento. A camada de captura opt-in foi implementada e testada na Secao 3.24. Ainda falta implementar o executor de replay, demonstrar reproducao do estado/hash do motor e validar manualmente o fluxo com uma mesa digitalizadora real. Somente depois dessas provas deve-se coletar um conjunto de strokes de artistas e iniciar comparacao visual cega entre pipelines de gradiente.


### 3.24 Implementacao opt-in de Stroke Replay Capture v1

A primeira implementacao do artefato foi concluida sem alterar o caminho de pintura do motor, o contrato de PointerSample, o protocolo de sessao Tauri ou o formato persistente do documento. O codigo esta em:

- src/ui/core/canvas-viewport/stroke-replay-capture.ts
- src/ui/core/canvas-viewport/stroke-replay-capture.test.ts
- src/ui/core/canvas-viewport/pointer-input.ts
- src/ui/core/canvas-viewport/pointer-input.test.ts
- src/ui/core/canvas-viewport/index.tsx
- src/ui/boundary/index.tsx
- src/ui/core/developer-inspector/index.tsx

#### Operacao no aplicativo

A captura e opt-in e fica no Developer Inspector, tab Caneta, secao **Stroke Replay Capture v1 (pesquisa)**. O usuario arma a captura, desenha o proximo stroke com uma caneta e exporta o JSON quando o stroke termina e todos os ACKs nativos daquele stroke foram resolvidos. A captura de diagnostico v2 continua disponivel separadamente.

Antes de armar, o aplicativo exporta o documento-base .lumen/JSON e registra o contexto atual. Durante essa preparacao, o pointer-down do canvas fica temporariamente bloqueado para impedir que um stroke nao registrado altere o estado que sera usado como base. Como a exportacao e assincrona, o aplicativo compara antes/depois uma assinatura que inclui undo/redo count e activeTiles (os campos de revisao/session do snapshot nativo nao sao expostos pelo contrato UI atual), metadados de documento, preset, cor, simetria, selecao, camadas, calibracao, transformacao/medidas do viewport e devicePixelRatio; se algum deles mudar durante a exportacao, o armamento e abortado. A captura inclui o estado exportado, o tamanho em bytes e SHA-256 do documento-base, identidade da sessao nativa e revisoes/geracao/undo-redo do snapshot que serviu de base, preset ativo resolvido, calibracao, cor, simetria, selecao/camada ativa, dimensoes/DPI do documento, transformacao e retangulo CSS do viewport, devicePixelRatio, performance.timeOrigin, versao de aplicacao/runtime e inventario Windows disponivel; o SHA do commit de aplicacao permanece explicitamente desconhecido nesta build.

A associacao entre inventario HID e pointerId permanece explicitamente **desconhecida**. pointerId e local ao WebView; o arquivo nao inventa identidade fisica nem associa automaticamente um dispositivo enumerado ao stroke.

#### Fluxos armazenados

O JSON aladyn.stroke-replay/v1 preserva, em comandos ordenados:

1. **Eventos brutos:** campos disponiveis de PointerEvent, incluindo coordenadas client/page/screen, buttons, pressure, tilt, twist, dimensoes de contato, altitude/azimuth, timestamp, tipo/origem, e listas de campos ausentes ou nao finitos.
2. **Amostras mapeadas:** o PointerSample exato encaminhado ao bridge, com x/y do documento, pressao/tilt normalizados e timestamp.
3. **Comandos do ciclo de vida:** pointer_down, lotes pointer_move_batch, tick_stroke_catchup com currentTimeMs, pointer_up, pointer_cancel e observacoes fisicas tardias de pointerup/lostpointercapture.
4. **Entrega nativa:** submissao e conclusao/estado incerto correlacionados por requestId, em fluxo separado dos comandos de input.

Cada evento bruto recebe mappedSampleIndex. Um valor numerico aponta para a amostra correspondente no lote; null indica um evento bruto preservado apenas por carregar metadados adicionais. Essa distincao evita uma regressao importante: o evento pai pode conter mudancas em buttons, twist ou dimensao de contato mesmo quando os campos que geram amostra sao identicos ao ultimo coalesced. Nesse caso, o JSON ret?m o evento pai, mas nao inventa outro PointerSample nem outro dab.

O modo de captura chama getCoalescedEvents() uma unica vez por lote. A lista de PointerSample retornada pelo novo helper foi comparada em teste com a lista do helper original. Fora do modo explicitamente armado, CanvasViewport continua usando o helper de baixo custo existente, sem arrays de eventos brutos nem serializacao adicional.

A captura do pointer_down ocorre imediatamente antes da chamada ao bridge para que a notificacao sincrona de submissao nativa ja pertenca ao stroke. Os comandos de movimento, catch-up e encerramento preservam a ordem em que sao observados. Eventos ACK posteriores ao pointer_up continuam associados ao mesmo conjunto de request IDs.

#### Integridade, limites e estados

- O artefato nao usa ring buffer circular. Atingir o limite invalida a captura; nenhuma janela parcial pode ser exportada como lossless.
- Documento-base: maximo de 32 MiB.
- Eventos brutos: maximo de 65.536.
- Amostras mapeadas: maximo de 65.536.
- Comandos ordenados: maximo de 131.072.
- Eventos de entrega: maximo de 8.192.
- Arquivo JSON final: maximo de exportacao de 128 MiB.
- Exportacao exige terminal pointerup/pointercancel, estado completo e zero ACKs/submissoes pendentes do stroke.
- Capturas abortadas, interrompidas, com identidade de ponteiro inconsistente, correspondencia bruta/amostra invalida ou overflow sao marcadas como invalidas e nao podem ser exportadas.
- As atualizacoes do estado exibido no Inspector sao limitadas a uma publicacao por 100 ms durante a captura; transicoes de estado e conclusoes de ACK sao publicadas imediatamente.

#### Testes e verificacao

A verificacao local desta implementacao passou:

| Verificacao | Resultado |
|---|---:|
| TypeScript (npm run lint) | passou |
| Testes automatizados | **206/206**, 22 suites |
| Build de producao (Vite) | passou; 2.117 modulos transformados |
| Tempo de build reportado | 3,32 s |
| Formato de amostras de producao | contrato nao alterado |
| Protocolo Tauri / host Rust | nao alterado |
| Renderer / presets / documento | nao alterados |

Os testes cobrem uma unica leitura de getCoalescedEvents, paridade da lista de amostras com o helper anterior, eventos pais apenas brutos, preservacao dos campos ausentes/nao finitos, ordem de comandos, ticks, encerramento/cancelamento, observacao tardia de pointerup, limites/overflow, correlacao de ACK por requestId, espera por ACKs tardios e taxa limitada de publicacao da UI.

#### O que esta implementado e o que ainda nao esta

**Implementado:** coleta e exportacao de um stroke completo, com eventos brutos, amostras enviadas, comandos de catch-up/ciclo de vida, contexto e documento-base, alem de protecoes contra captura incompleta.

**Ainda nao implementado:** um executor que abra o documento-base, valide a versao/build, reaplique os comandos na mesma sequencia e compare o estado/hash resultante com a referencia. Portanto, stroke-replay e por ora o nome/versionamento do arquivo de captura; nao significa que o aplicativo ja possua replay automatico.

**Ainda nao verificado fisicamente:** esta implementacao passou compilacao e testes, mas ainda nao foi usada numa sessao manual com a caneta/tablet real. Nao ha dataset de artista, avaliacao visual cega, medicao de overhead em hardware real ou prova de equivalencia bit a bit.

O proximo gate e verificar a captura no Tauri em execucao com a mesa digitalizadora, exportar alguns strokes controlados e auditar os JSONs. Depois disso deve ser implementado o executor de replay sobre um documento-base isolado, primeiro com strokes deterministas de teste e comparacao de hash/revisoes; somente entao abrir a coleta de artistas. Nenhum pipeline de gradiente deve ser promovido a producao antes dessa validacao.


## 4. Amostras, padroes e cadeia de rastreabilidade

### 4.1 Padroes de referencia obrigatorios

Solicitar certificados vigentes e valores medidos, nao apenas valores nominais, para:

1. **Padrao de altura escalonada:** pelo menos tres alturas distribuidas pela faixa Z util que sera ensaiada. Registrar valor certificado, incerteza, laboratorio, metodo, data e temperatura de referencia.
2. **Referencia plana:** padrao de planicidade/forma adequado para ruido, deriva e estabilidade Z. A especificacao de planicidade e incerteza precisam ser documentadas.
3. **Padrao lateral:** grade, pitch ou artefato com distancias X/Y certificadas para verificar escala, ortogonalidade e distorcao.
4. **Referencia de inclinacao/forma:** artefato com rampa ou geometria conhecida para verificar perda de retorno em superficies inclinadas e transicoes.

Os padroes devem cobrir a regiao efetivamente usada e nao somente um ponto central. Medir centro e regioes perifericas da linha/area quando o fabricante declarar desempenho espacialmente variavel.

Um certificado rastreavel nao elimina erro de montagem. Registrar temperatura, orientacao, suporte, limpeza, data de validade e qualquer ajuste executado pelo fornecedor. Nao ajustar o equipamento entre repeticoes sem registrar e reiniciar a serie correspondente.

### 4.2 Referencial mecanico independente da tinta

Usar uma placa rigida com fixacao repetivel e identificacao de coordenadas. Preferir referencias fiduciais fora da regiao molhada. O suporte deve impedir deslocamento, rotacao ou flexao mensuravel durante a captura.

Definir **coordinate_frame_id**, eixos X/Y, origem, sentido positivo, plano Z e **reference_plane_id**. O plano pode ser materializado por regioes de referencia nao pintadas/co-planares ou por um artefato de referencia medido na mesma montagem. Sua cota e incerteza devem ser medidas antes e depois da serie.

Medir o substrato antes da aplicacao. Se a superficie de base nao for plana, preservar o mapa inicial e subtrair somente por comparacao no mesmo referencial, sem ajustar um plano sobre a tinta. Nao usar auto-leveling, best-fit da superficie pintada ou registro automatico para fazer a amostra parecer plana.

### 4.3 Amostras de tinta

Usar tinta a oleo artistica real, com marca, linha, lote, pigmento(s), aglutinante, medium, solvente, proporcao de mistura, data de abertura e condicao de armazenamento registrados. Usar o substrato efetivamente pretendido para o Aladyn; se a escolha ainda nao estiver fechada, incluir um painel rigido de referencia e um cupom do substrato artistico pretendido, sem tratar os dois como equivalentes.

A triagem deve cobrir, sem montar um fatorial enorme antes de provar repetibilidade:
- pigmentos claros, escuros e de alta cromaticidade;
- formulacoes opacas e translucidas quando disponiveis;
- filme liso/fino, deposito espesso, crista, vale e transicao inclinada;
- superficies com brilho especular distinto;
- diferentes idades do filme apos aplicacao.

Primeiro executar cupons que isolem uma dificuldade optica por vez. Depois testar combinacoes que representem a pincelada real. Nao misturar lotes ou medios dentro de um mesmo grupo de repeticao.

Para cada condicao de triagem, produzir pelo menos cinco pinceladas independentes em cupons separados. Cinco e o minimo inicial de screening, nao uma amostra estatistica universal. Aumentar n quando a variancia, a deriva ou o intervalo de incerteza nao permitirem a decisao. Repetir a serie em outra sessao/dia para medir reproducibilidade entre sessoes.

### 4.4 Matriz minima de triagem em tinta

| ID | Condicao principal | Pergunta metrologica |
|---|---|---|
| O-01 | Substrato sem tinta | Ruido, textura base, plano e falso retorno |
| O-02 | Filme fino e liso, pigmento claro/opaco | Retorno na superficie superior |
| O-03 | Filme fino e liso, pigmento escuro/opaco | Dependencia de cor/pigmento |
| O-04 | Filme translucido ou com medium transparente | Interface superior versus retorno interno |
| O-05 | Filme espesso e brilhante | Saturacao, reflexo direto e faixa Z |
| O-06 | Crista de pincelada com inclinacao | Perda de pontos em faces ingremes |
| O-07 | Vale e transicao crista-vale | Retorno em cavidades e multiplos caminhos |
| O-08 | Textura/brilho distintos na mesma amostra | Sensibilidade a reflexao e iluminacao |

A matriz e um screening minimo, nao um fatorial completo. Cada cupom precisa de fotografia contextual, mapa do substrato antes da tinta, procedimento de aplicacao e timestamp de pen-up. A fotografia documenta a amostra; nao e uma referencia de altura.

## 5. Etapa A - qualificacao do instrumento com padroes

Executar antes de qualquer conclusao baseada em tinta.

1. Identificar instrumento, sensor, numero de serie, firmware, software, lente/sonda, faixa Z, distancia de trabalho, calibracao vigente e configuracao.
2. Aguardar estabilizacao conforme fabricante e registrar tempo, temperatura e condicao ambiental.
3. Capturar a referencia plana em pelo menos cinco repeticoes independentes, sem remontar; calcular ruido, repetibilidade e deriva.
4. Medir os padroes escalonados em posicoes centrais e perifericas, com pelo menos cinco repeticoes por posicao.
5. Medir o padrao lateral nos eixos X e Y; repetir com a amostra rotacionada em 90 graus quando a montagem permitir.
6. Testar rampas/arestas em orientacoes distintas para revelar dependencia de inclinacao e direcao.
7. Remontar o conjunto pelo menos tres vezes e repetir a referencia principal. Separar repetibilidade sem remontagem de reproducibilidade apos remontagem.
8. Repetir a referencia plana e um degrau ao final da sessao para quantificar deriva pre/post.

Para cada padrao, comparar resultado e certificado com incertezas declaradas. Quando as incertezas expandidas tiverem a mesma probabilidade de cobertura, usar como diagnostico **En = (medido - certificado) / sqrt(U_medicao^2 + U_certificado^2)**. Registrar o fator de cobertura e as premissas; considerar correlacoes quando existirem. Nao usar **|En| <= 1** sem que ambos os U sejam comparaveis, completos e independentes ou com a covariancia incorporada.

## 6. Etapa B - compatibilidade optica com oleo umido

A configuracao validada na Etapa A deve ser congelada. Fazer a triagem com os cupons O-01 a O-08, em ordem randomizada dentro de blocos praticaveis.

Para cada cupom:
1. Medir o substrato no referencial fixo antes da tinta.
2. Aplicar tinta usando procedimento documentado. Registrar pincel, largura, carga, diluicao, percurso, velocidade, pressao quando medida e instante de pen-up.
3. Capturar a regiao sem tocar na amostra. Registrar todas as linhas, posicoes do encoder e tempos reais.
4. Preservar dados brutos, flags de validade, intensidade/espectro/retornos quando o sensor disponibilizar.
5. Repetir a captura sem reposicionar para estimar repetibilidade de leitura; depois fazer nova montagem para separar erro de remount.
6. Medir novamente padrao plano/degrau ao final do bloco para verificar deriva.
7. Repetir com CSI ou outra tecnologia independente na mesma regiao, quando possivel, usando fiduciais e preservando o referencial. CSI e uma comparacao independente, nao verdade absoluta, ate sua propria qualificacao.

Registrar para cada ROI: numero total de amostras, pontos validos, ausentes, saturados, ambiguos/multiplos, rejeitados, cobertura percentual, maior lacuna contigua, localizacao de lacunas e distribuicao espacial dos pontos perdidos. Nao preencher lacunas para calcular a cobertura.

Analisar separadamente crista, flanco, vale, filme liso e substrato exposto. Uma cobertura media alta nao compensa a perda sistematica exatamente nas cristas ou nos vales que definem o impasto.

Comparar a resposta entre cores, brilho, inclinacoes e idades do filme. Uma mudanca de altura aparente correlacionada a pigmento ou angulo, sem mudanca geometrica correspondente comprovada, e evidencia de interacao optica e deve ser tratada como erro sistematico ou limitacao do instrumento.

## 7. Etapa C - dinamica da pincelada

Executar somente apos A e B passarem pela revisao tecnica.

Usar pelo menos cinco pinceladas independentes por condicao critica, com ordem randomizada e controle de lote, substrato, ferramenta e ambiente. Fazer series de aquisicao nominalmente proximas de pen-up (por exemplo 0, 1, 10 e 60 s), mas registrar o tempo real da primeira linha, de cada linha e da ultima linha. Nunca gravar "0 s" se o primeiro perfil comecou depois.

O sensor de linha varre a area sequencialmente. Por isso:
- cada linha deve ter **line_index**, timestamp UTC, timestamp monotonic, contador/posicao do encoder e coordenada Y;
- guardar inicio/fim da captura e duracao total do mapa;
- manter o mesmo ROI e referencial entre repeticoes;
- se o filme mudar durante a varredura, analisar a serie como aquisicao espaco-temporal, nao como mapa instantaneo;
- repetir a captura em pelo menos duas sessoes/dias para avaliar reproducibilidade temporal.

Usar uma testemunha de evaporacao/controle pareada quando o objetivo incluir perda de massa ou volume. Seguir o protocolo fisico existente para testemunhas do pincel e da superficie. Nao atribuir a diferenca entre scans somente a redistribuicao se evaporacao, movimento da amostra ou deriva do instrumento nao foram medidos.

## 8. Massa e volume como verificacao independente

Quando houver dados de massa, medir em balanca calibrada com resolucao e incerteza adequadas ao deposito. Medir densidade do lote e sua incerteza por metodo documentado. Controlar evaporacao com testemunhas pareadas e tempos equivalentes.

Calcular volume topografico apenas sobre regioes com suporte valido e referencial de substrato conhecido. Para uma comparacao de deposito, a grandeza conceitual e a integral da diferenca entre superficie apos e antes da aplicacao, no mesmo XY e sem preencher pontos ausentes. Reportar area valida e area ausente separadamente.

A conversao massa-volume usa densidade medida e deve incluir sua incerteza. Comparar massa corrigida, volume topografico e incertezas combinadas. Nao ajustar uma curva de densidade ou um fator arbitrario para forcar fechamento. Discordancia acima do envelope de incerteza deve bloquear a promocao dos dados e gerar investigacao de causa.

Massa nao valida por si so a topografia local; uma concordancia de volume integrado pode esconder cristas e vales errados. Manter ambas as verificacoes.

## 9. Dados brutos, proveniencia e integridade

Cada sessao de demonstracao deve ter um identificador unico e uma pasta imutavel apos encerramento:

    session-<id>/
      protocol-and-requirements/
      instrument-config/
      reference-certificates/
      native/
      normalized/
      specimens/
      environment/
      reports/
      SHA256SUMS.txt

Obrigatorio por scan:
- arquivo nativo original do instrumento e SHA-256;
- fabricante, modelo, serie, firmware, software, lente/sonda e configuracao completa;
- unidades, eixos, origem, pitch, coordenadas, faixa Z e referencial;
- plano de referencia e forma de obtencao;
- timestamp UTC e timestamp monotonic; por linha, encoder/posicao Y e tempo;
- contador de pontos validos/ausentes/saturados/multiplos/rejeitados;
- metodo e versao de qualquer conversao;
- grid normalizado e SHA-256, quando existir;
- parametros de filtro, averaging, threshold, smoothing ou reconstrucao;
- fotos contextuais, identificacao do cupom e registro do procedimento.

Preservar os arquivos nativos sem editar, reexportar ou sobrescrever. O grid derivado deve apontar para o hash do original e para a versao exata do conversor. Se o fabricante entregar somente uma superficie filtrada, exigir o dado bruto ou documentar essa limitacao como bloqueio de proveniencia.

Nao aplicar leveling, registro, interpolacao, preenchimento de buracos, smoothing, remocao de outliers ou correcoes de cor silenciosas no caminho primario. Se o fornecedor exigir algum processamento, preservar antes/depois, parametros, mascara de pontos alterados e algoritmo/versao. A analise exploratoria pode gerar derivados, nunca substituir o original.

O contrato X3P V1 nao deve ser alterado para acomodar um sensor que nao exporte X3P. O futuro adaptador sera especifico do formato/SDK real e somente sera especificado depois de receber uma captura nativa representativa.

## 10. Orcamento de incerteza

Apresentar um orcamento separado para Z, X, Y e para o volume integrado. Incluir, quando aplicavel:
- incerteza do padrao certificado e sua rastreabilidade;
- escala, linearidade e nao linearidade do sensor;
- repetibilidade de perfil e variacao entre linhas;
- deriva termica e pre/post;
- escala e ortogonalidade XY;
- encoder, velocidade e sincronismo;
- localizacao do plano de referencia e montagem;
- registro XY entre substrato e scans posteriores;
- interacao optica com pigmento, brilho, transparencia e inclinacao;
- pontos ausentes, multiplos retornos e algoritmo de reconstrucao;
- variacao temporal do filme durante a varredura;
- densidade, balanca e testemunhas de evaporacao para comparacao massa-volume.

Para cada contribuicao registrar estimativa, unidade, Tipo A/Tipo B, distribuicao, divisor, graus de liberdade quando conhecidos, coeficiente de sensibilidade, contribuicao padrao e fonte. Registrar correlacoes quando relevantes. Calcular incerteza combinada e expandida somente com premissas explicitas e fator de cobertura justificado.

Resolucao nominal, numero de casas decimais, repetibilidade isolada ou linearidade de catalogo nao equivalem a incerteza total. Nao reduzir incerteza por media sem justificar independencia e estabilidade das observacoes. Efeitos sistematicos nao caracterizados nao podem ser convertidos em ruido aleatorio conveniente.

## 11. Criterios de aprovacao, aprovacao condicionada e bloqueio

### Gate 0 - requisitos congelados

**Status apos auditoria do engine: PARCIAL.** A escala XY documental esta quantificada: pitch de pixel de 21.1667 um a 1200 DPI e gate de amostragem do sensor de 10.5833 um em X/Y para cobrir todo o intervalo documental com oversampling 2x. Esse valor pode ser usado para screening de fornecedores, condicionado a confirmacao como requisito do produto.

Continuam bloqueados: delta_z_min_um, altura maxima fisica, U95 vertical admissivel, tempo maximo para o primeiro perfil/mapa, ROI/field of view para o envelope completo, envelope de inclinacao, tamanho maximo de lacuna e menor feicao fisica da tinta. O estudo do perfil realmente rasterizado confirmou que 12 px / pressao 0.30 tem quatro linhas nativas ativas na janela central e cerca de 1.71 amostras por ciclo; os outros cinco cenarios medidos ficaram entre 3.42 e 5.13. O benchmark da Secao 3.8 mostrou, em seis cenarios, reducao do RMSE de coverage e do erro de gradiente com 2x frente a 1x; 2x f16 e 2x f32 ficaram praticamente empatados. A Secao 3.9 repetiu essa tendencia em cinco cenas curvas com pressao variavel, incluindo canvas-weave, wet pickup e deplecao. A Secao 3.10 estressou uma curva composta com pressao nao monotona e cadencias 0.5x/1x/2x (262/132/67 poses): a cadencia esparsa perdeu 0.00087 do pico teorico de pressao e mudou mais coverage que a nominal; no mesmo cenario, 2x f16 reduziu o value RMSE em 50.43% frente a 1x f32 e ficou praticamente empatado com 2x f32. A Secao 3.11 refinou a cadencia ate 0.125x: o coverage MAE entre eventos sucessivos caiu de 0.0000737 para 0.0000179 e 0.0000065, mas o erro maximo local subiu no ultimo refinamento para 0.0848707. A Secao 3.12 repetiu a comparacao 8x/16x/32x em duas tiles selecionadas por criterios diferentes (maior soma de coverage e maior soma de gradiente nativo fora da primeira); em ambas, 16x reduziu Value RMSE em aproximadamente 29-32% e Gradient RMSE em 20-21% frente a 8x, sob mascara fixa da referencia 32x. A mesma secao testou uma janela local 16x16 em 16x/32x/64x/128x. Contra a referencia direta 128x, 64x ainda apresentou Value RMSE 0.00139180, Gradient RMSE 0.14753587 e Gradient MAX 13.69564629; o nivel 128x consumiu 90.91 s e 16 MiB de payload somente nessa ROI. Portanto, 64x nao foi demonstrado como estabilizado, e 128x nao pode ser tratado como verdade continua. Os testes 4x/8x e 8x/16x da linha reta tambem nao estabeleceram convergencia. O preset flat-oil-impasto nao mapeia tilt para geometria. Todos esses ensaios usam coverage normalizado do renderer, nao altura fisica. A Secao 3.13 localizou uma descontinuidade do kernel no arredondamento do numero de feixes de cerdas: no limiar radius=16.5 px, uma variacao de 0.00007060 px muda a contagem 5->6 e produz salto local de coverage 0.19747. Uma matriz de 385 pares confirmou saltos em todos os limiares de 3.5 a 13.5 feixes. Contagem continua, cruzada e fixa por stroke sao apenas candidatos matematicos; o traco completo e a avaliacao visual ainda estao pendentes. A auditoria dos dabs reais em cinco tamanhos de pincel mostrou que a contagem nominal fixa diverge da contagem atual em 78.7-94.0% das poses para tamanhos de 24-72 px, portanto nao e uma substituicao neutra da resposta de pressao. Portanto, 2x f16 e qualquer regra de contagem de feixes continuam candidatas de pesquisa, nao decisoes aprovadas.

Pode-se executar uma demonstracao exploratoria para medir esses envelopes. Nao se pode declarar o instrumento adequado ao produto, selecionar compra ou congelar a arquitetura enquanto os requisitos verticais, temporais e de cobertura nao forem aprovados e as limitacoes de raster forem tratadas.

### Gate A - padroes rastreaveis

**Aprovar** somente quando:
- certificados e cadeia de rastreabilidade estiverem completos;
- erros de altura/lateral forem comparados aos valores certificados e ao orcamento de incerteza;
- repetibilidade sem remontagem, reproducibilidade com remontagem e deriva pre/post estiverem separados;
- pitch X/Y e resolucao lateral efetiva atenderem aos limites congelados;
- faixa Z cobrir a amostra sem clipping ou troca de escala nao documentada.

**Bloquear** se os padroes nao forem medidos, se a incerteza nao puder ser montada ou se os resultados dependerem de ajuste nao documentado.

### Gate B - tinta real

**Aprovar para a proxima etapa** somente quando:
- o retorno identificado corresponder a superficie superior da tinta nos casos avaliados;
- cristas, flancos e vales criticos nao sofrerem perda sistematica de pontos;
- ausencias, saturacoes e multiplos retornos forem expostos e localizados;
- variacoes por pigmento, brilho, transparencia e inclinacao forem quantificadas;
- repeticoes independentes e comparacao cruzada forem compativeis com o orcamento de incerteza;
- nenhum filtro/leveling oculto for necessario para produzir um mapa aparentemente plausivel.

Uma porcentagem global de cobertura nao aprova o sensor sozinha. Antes do ensaio, marcar ROIs criticas e declarar o limite de lacuna aceitavel para a menor feicao que o produto deve preservar. Se esse limite nao estiver definido, a equipe deve classificar a cobertura como observacao exploratoria, nao como aprovacao.

### Gate C - evolucao temporal

**Aprovar** somente quando timestamps e encoder permitirem reconstruir o tempo de cada linha, e a duracao do mapa for compativel com a variacao observada do filme. Se a superficie mudar significativamente durante uma varredura e o sensor nao registrar tempo/posicao por linha, nao promover o resultado como mapa em um instante especifico.

### Gate D - dados e adaptador

**Aprovar prototipo de aquisicao** somente quando os arquivos nativos, metadados, unidades, coordenadas, flags e configuracao puderem ser preservados e verificados por hash. A conversao deve ser reproduzivel, sem passos implicitos, e validada em padroes independentes. Isso autoriza um prototipo de ingestao, nao a integracao do Heightfield persistente em producao.

### Razoes de reprovacao imediata

- leitura acompanha pigmento, brilho ou angulo em vez da geometria, sem modelo de correcao validado;
- interface interna confundida com a superficie livre;
- cristas/vales criticos saturam ou desaparecem;
- dados brutos/flags nao sao acessiveis nem auditaveis;
- coordenada Y e tempo nao podem ser reconstruidos;
- plano de referencia depende de nivelamento automatico da tinta;
- incerteza vertical/lateral nao e quantificavel;
- mapa completo demora tanto que mistura mudanca temporal com geometria sem timestamp por linha.

## 12. Folha de resultado da demonstracao

Preencher uma linha por instrumento/configuracao e anexar evidencias:

| Criterio | Resultado medido | Incerteza/evidencia | Estado |
|---|---|---|---|
| Certificados e rastreabilidade | PENDENTE | | |
| Erro Z nos degraus | PENDENTE | | |
| Ruido e repetibilidade Z | PENDENTE | | |
| Deriva pre/post | PENDENTE | | |
| Escala e pitch X | PENDENTE | | |
| Escala, pitch e encoder Y | PENDENTE | | |
| Resolucao lateral efetiva | PENDENTE | | |
| Faixa Z sem saturacao | PENDENTE | | |
| Cobertura em filme liso | PENDENTE | | |
| Cobertura em cristas e vales | PENDENTE | | |
| Dependencia de pigmento/brilho | PENDENTE | | |
| Multiplos retornos/interface superior | PENDENTE | | |
| Duracao e timestamp por linha | PENDENTE | | |
| Exportacao nativa e flags | PENDENTE | | |
| Volume versus massa independente | PENDENTE | | |

Estados permitidos: **PASS**, **CONDITIONAL**, **FAIL**, **NOT_TESTED**. Nao substituir NOT_TESTED por aprovacao. Qualquer condicao deve declarar o sub-envelope exato em que o instrumento funcionou e o que permanece excluido.

## 13. Perguntas objetivas ao fornecedor para a demonstracao

1. A demonstracao pode usar nossos cupons reais de tinta a oleo umida, incluindo pigmentos claros/escuros, brilho e cristas ingremes?
2. O fornecedor entrega todos os perfis nativos, sem smoothing/leveling, com valores Z, intensidade/espectro e flags de validade?
3. Qual a incerteza de medicao Z e XY no modelo/configuracao oferecidos, separada de resolucao e linearidade?
4. Como o software identifica multiplos retornos e escolhe a superficie superior em filme translucido?
5. Qual pitch Y pode ser obtido com encoder e qual frequencia real permanece disponivel com faixa Z completa?
6. Qual a taxa de perfil e duracao de mapa em nossa ROI, incluindo configuracao real de exposicao e processamento?
7. Qual a faixa angular demonstrada em reflexao direta, nao apenas em alvo difuso?
8. Como sao exportados timestamps, encoder, flags, unidades, origem e transformacoes de coordenadas?
9. Qual a divergencia entre 2.624 pontos/perfil na tabela CLI8500-7 e 2.688 pontos na nota de linearidade? Qual valor e aplicavel ao equipamento entregue?
10. O fornecedor disponibiliza padroes certificados, certificados de calibracao, SDK e emprestimo/demonstracao com exportacao nativa?

Solicitar os arquivos de exemplo antes da visita, para verificar formato, metadados e API. Nao assumir que GigE Vision/SDK significa exportacao X3P.

## 14. Posicao especifica do CLI8500-7 antes do ensaio

Os dados publicados no documento de selecao indicam linha X de 7 mm, resolucao lateral declarada de 2.7 um, faixa Z de 2.1 mm e frequencia maxima declarada de 10 kHz. A escala X nominal parece promissora frente ao limite preliminar de 10.5833 um; ainda precisa ser verificada com padrao certificado. O eixo Y, o encoder e a frequencia real com tinta sao decisivos.

A faixa Z de 2.1 mm precisa ser confrontada com o maior impasto que o produto pretende medir. O envelope numerico de 50-5000 um nao e requisito aprovado, mas mostra por que nao se deve declarar cobertura universal com base na ficha. Se o produto exigir mais que 2.1 mm em uma unica captura, este modelo nao cobre esse requisito sem outra configuracao/tecnologia.

A ficha informa 2.624 pontos em tabela e 2.688 em nota de linearidade; a demonstracao nao pode prosseguir com essa ambiguidade sem resposta escrita. A inclinacao em reflexao direta pode ser inferior a declaracao para alvo difuso. Nenhum desses valores prova desempenho em tinta a oleo.

**Conclusao previa:** pedir demonstracao controlada e dados nativos. Nao recomendar compra. Apos o ensaio, comparar resultados, incerteza, cobertura, tempo e proveniencia com CSI e com os requisitos congelados.

## 15. Regra de promocao da evidencia para arquitetura

A sequencia obrigatoria e:

1. **Benchmark:** medir padroes e amostras reais, com repeticoes, controles e tempos reais.
2. **Evidencia:** preservar dados nativos, hashes, certificados, incertezas, flags, falhas e relatorios.
3. **Arquitetura:** somente entao especificar adaptador de fabricante, formato normalizado e limites operacionais.
4. **Prototipo:** validar a conversao contra padroes rastreaveis e capturas repetidas.
5. **Promocao:** integrar ao fluxo do Heightfield apenas depois de aprovar persistencia, COW, historico, serializacao, composicao e custo com o dado fisico validado.

Nao converter uma demonstracao comercial em escolha de arquitetura por impressao visual. Um mapa bonito, uma resolucao nominal alta ou um volume integrado plausivel nao substituem a evidencia metrologica completa.

## 16. Referencias internas e externas

- **heightfield-oil-profilometry-method-selection.md** - comparacao de tecnologias, evidencias publicadas e ficha CLI8500-7.
- **heightfield_oil_spatial_scale_study.rs** - estudo analitico reproduzivel de pitch documental, pressao/tamanho e escala das ranhuras do renderer atual.
- **heightfield_oil_raster_profile_study.rs** - perfil medido no rasterizador swept real, com analise de fases subpixel e criterio de subamostragem.
- **heightfield_oil_multires_resolution_benchmark.rs** - comparacao direta 1x/2x/4x, quantizacao das cerdas, strokes completos, estimadores, pitch de leitura, densidade de dabs, robustez de material, blend central/Sobel, holdout tip-gated, matriz ampliada de movimento/pressao/cadencia e custo dos pipelines, sempre em coverage normalizado.
- **analyze_heightfield_oil_motion_cadence.py** - agregacao reproduzivel do holdout de trajetoria, pressao e espacamento, com asserts de integridade e dos limites do tip-gate.
- **pen-input-diagnostics.ts / pointer-input.ts / CanvasViewport / native_session.rs** - cadeia auditada da captura v2 e do processamento de amostras no WebView2, bridge, host Tauri e motor Rust; especificacao Stroke Replay Capture v1 na Secao 3.23.
- **stroke-replay-capture.ts / stroke-replay-capture.test.ts** - controlador, contrato JSON, limites lossless, correlacao de ACK e testes da captura opt-in v1, Secao 3.24.
- **heightfield-dimensional-model-study.md** - unidade em micrometros, escala DPI e limites do relevo normalizado atual.
- **heightfield-oil-physical-calibration-protocol.md** - massa, volume, densidade, evaporacao, testemunhas e series temporais.
- **heightfield-oil-calibration-session.schema.json** e **heightfield-oil-calibration-session.template.json** - contrato existente para sessoes de calibracao de transferencia; nao substituem o registro completo de uma demonstracao de instrumento.
- ISO 25178-600:2019, ISO 25178-700:2022 e ISO 25178-602:2025 para metrologia areal e sonda confocal cromatica; ISO 25178-604:2025 para CSI.
- Micro-Epsilon, ficha confocalLINE: https://www.micro-epsilon.co.uk/fileadmin/download/products/cat--confocalLINE--en.pdf

**Estado final desta etapa:** protocolo registrado para execucao futura com fornecedor e amostras reais. Nenhum sensor foi selecionado, comprado ou integrado.
