# Profilometria para tinta a oleo - comparacao metrologica e plano de selecao

**Status:** estudo de viabilidade; nenhum instrumento selecionado
**Data:** 2026-12-02
**Escopo:** medir o campo de altura da superficie livre da tinta umida, preservando geometria lateral, altura assinada relativa a um plano de referencia, evolucao temporal e dados nativos.

## 1. Decisao desta etapa

A primeira tecnologia a submeter a uma demonstracao pratica deve ser a **profilometria confocal cromatica de linha**. E a candidata com o melhor conjunto inicial de evidencias para combinar medicao sem contato, perfil 2D denso, operacao em superficies refletivas/translucidas e aquisicao de linha em alta frequencia. Ha evidencia publicada de medicao confocal cromatica em filme umido em processo, embora o material estudado fosse um filme polimerico farmaceutico, nao tinta a oleo artistica.

Isto e uma prioridade de investigacao, **nao uma selecao de compra**. Ainda nao ha demonstracao independente de que um modelo comercial especifico consiga medir com fidelidade uma camada de oleo artistico umida, brilhante, pigmentada, com pinceladas ingremes, vales, cristas e reflexos especulares. A superficie da tinta pode produzir retornos opticos diferentes dos materiais utilizados nos estudos e nas fichas comerciais.

A segunda frente a avaliar e a **interferometria de varredura por coerencia (CSI)** em uma area pequena e controlada, como metodo de referencia cruzada para a topografia. A CSI oferece aquisicao areal, mas a reflectividade, inclinacao, transparencia e selecao da iluminacao podem alterar os resultados. Ela nao deve ser presumida como referencia absoluta para oleo molhado.

A **terahertz** deve permanecer como opcao complementar para espessura de filme e estrutura de camadas, nao como substituta de um mapa microtopografico. A **triangulacao a laser** serve como controle de escala macroscopica, mas os estudos encontrados nao demonstram a mesma resolucao areal necessaria para o impasto fino.

## 2. O mensurando que o Aladyn precisa

O objetivo nao e apenas obter uma espessura media. Precisamos observar um campo:

\[
Z(x,y,t)
\]

em que:
- x,y sao coordenadas laterais fixadas por um referencial conhecido;
- Z e a altura da superficie livre da tinta, relativa a um plano de referencia mensuravel;
- t e o tempo desde um evento definido, como pen-up;
- amostras ausentes, saturadas, multiplos retornos e pontos rejeitados sao preservados como tais, nao preenchidos silenciosamente.

E importante separar tres medicoes diferentes:

1. **Topografia da superficie livre:** forma espacial da face superior da tinta. Este e o dado primario para o Heightfield e para o impasto.
2. **Espessura de filme:** distancia entre a superficie superior e a interface tinta/substrato. Pode exigir deteccao de duas interfaces ou um metodo complementar.
3. **Textura superficial:** parametros de rugosidade em uma superficie filtrada/banda espacial definida. Nao e sinonimo de altura absoluta ou volume depositado.

Uma medicao de espessura media, mesmo muito repetivel, nao reconstrui a geometria Z(x,y). Uma camera que produz uma imagem bonita tambem nao fornece, por si so, alturas calibradas. O conversor X3P V1 criado na etapa anterior resolve o intercambio de uma matriz regular; ele nao valida a qualidade metrologica de um sensor e nao supoe que o equipamento futuro exporte X3P.

## 3. Evidencia por tecnologia

| Tecnologia | O que mede / vantagem | Limitacao relevante para oleo umido | Papel recomendado agora |
|---|---|---|---|
| Confocal cromatica de linha | Altura por perfil 2D denso; sem contato; linha em alta frequencia; pode produzir mapas 3D com movimento perpendicular a linha | Retorno pode variar com brilho, angulo, pigmento, transparencia, multiplas interfaces e inclinacao local; a ficha nao substitui ensaio na tinta | **Primeira candidata para demonstracao** |
| CSI / interferometria de luz branca | Topografia areal; adequada a mapas locais detalhados; candidata a referencia cruzada de pequenas areas | Sensivel a reflectividade, iluminacao, inclinacao, vibracao e reconstrucao de superficies dificeis; area e velocidade podem limitar series temporais | Metodo independente a investigar em amostras pequenas |
| Microscopia confocal de imagem | Topografia areal por varredura optica; principio diferente para comparacao | Requer aquisicao/varredura; alcance, velocidade, abertura numerica e inclinacoes precisam ser compativeis com as cristas da tinta | Alternativa de laboratorio / referencia cruzada |
| Variacao de foco | Pode lidar com superficies asperas e inclinacoes elevadas | Precisa de textura/contraste; superficies muito lisas ou com baixo contraste sao problematicas; nao presumir robustez em filme brilhante | Nao priorizar sem demonstracao |
| Triangulacao a laser | Faixa macroscopica e aquisicao rapida; ha estudo especifico de filme de oleo sobre agua | Reflexao especular e transparencia causam retornos multiplos ou perda de sinal; estudo de oleo encontrado mede espessura numa geometria diferencial, nao topografia de pincelada | Controle macroscopico, nao candidato primario |
| Terahertz (TDS/FMCW) | Medicao nao destrutiva de espessura de filmes umidos e, em certas configuracoes, interfaces de camadas | A evidencia publica encontrada e de espessura/material, sem especificacao suficiente de pitch lateral e mapa 3D microtopografico para impasto | Complemento para espessura global / interface |
| Interferometria multicomprimento de onda | Demonstracao cientifica de forma de gotas/filmes de oleo muito finos | Estudo de gota sobre safira, com alcance de caminho optico pequeno; nao demonstra medicao de cristas de tinta espessa | Tecnica especializada de laboratorio, nao primeiro prototipo |

### 3.1 Confocal cromatica de linha - prioridade de demonstracao

Um estudo de 2018 implementou uma sonda confocal cromatica em linha para determinar espessura de filme polimerico umido durante fabricacao continua. O artigo reportou linearidade R2 = 0,999, coeficiente de variacao inferior a 2% entre filmes e robustez as formulacoes transparentes/nao transparentes, agentes de coloracao, particulas e viscosidades testadas. E a evidencia mais diretamente relevante encontrada para medicao confocal sem contato em um filme umido; continua sendo um polimero farmaceutico em processo, nao oleo artistico, impasto espesso ou mapa 3D de uma pincelada.

A norma ISO 25178-602:2025 trata especificamente das caracteristicas metrologicas de instrumentos com sonda confocal cromatica. A linha mede uma dimensao lateral por perfil; para formar uma area, e preciso adquirir perfis sucessivos com movimento conhecido na direcao perpendicular a linha. Uma linha rapida nao equivale a um mapa areal instantaneo. A velocidade real do mapa dependera da taxa de perfil, do movimento Y, do sincronismo, da exposicao, do volume de dados e da fracao de pontos validos.

#### Referencia comercial para comparacao: Micro-Epsilon confocalLINE CLI8500-7

A ficha tecnica atual consultada declara:

| Caracteristica | Declaracao da ficha |
|---|---:|
| Faixa de medicao Z | 2,1 mm |
| Posicao da faixa Z | inicio 14,85 mm; centro 15,9 mm; fim 16,95 mm |
| Resolucao Z | 200 nm |
| Linearidade de linha Z | <= +/-0,05% |
| Comprimento da linha X | 7 mm |
| Resolucao lateral X | 2,7 um |
| Pontos por perfil | 2.624 |
| Frequencia de perfil | <= 10 kHz |
| Interface | GigE Vision; entradas digitais para trigger/encoder; SDK |
| Inclinacao ao longo da linha | faixa declarada entre +/-35 e +/-85 graus, conforme condicoes |

**Resolucao nao e exatidao nem incerteza.** Os 200 nm sao resolucao Z declarada; nao devem ser usados como incerteza de altura. A linearidade de linha tambem nao e, sozinha, um orcamento de incerteza para a tinta, e precisa ser interpretada conforme a definicao e as condicoes de calibracao do fabricante.

A ficha tem uma divergencia que precisa ser resolvida por escrito com o fabricante: a tabela informa **2.624 pontos/perfil**, mas a nota da linearidade fala em media sobre **2.688 pontos**. A noticia comercial de setembro de 2026 tambem declara 2.624 pontos, reforcando a tabela, mas nao elimina a inconsistencia da nota tecnica.

A nota sobre inclinacao e igualmente importante para nosso caso: a ficha explica que o angulo maximo utilizavel e especificado em superficies difusamente refletivas e que, em superficies com reflexao direta, pode cair para apenas +/-35 graus. Tinta a oleo envernizada ainda nao e o alvo; mesmo a tinta umida pode ter reflexos especulares e angulos locais extremos. A marca afirma operacao em materiais refletivos e transparentes, mas isso nao comprova a fidelidade sobre a composicao, brilho, cor e geometria especificas da nossa tinta.

O sensor oferece saida de perfis calibrados ou nuvens de pontos via GigE Vision/SDK. **Nao foi confirmado que exporte X3P.** Se for avaliado, sera necessario obter uma captura real e construir um adaptador especifico do formato/stream fornecido, mantendo o arquivo nativo original e sem presumir que a saida do equipamento coincide com o contrato X3P.

### 3.2 CSI - referencia cruzada, com ressalvas

CSI e uma tecnologia padronizada para topografia areal pela ISO 25178-604:2025. E interessante para pequenas areas porque fornece um mapa de superficie em vez de uma unica linha. Pode ajudar a comparar a geometria obtida por confocal cromatica, especialmente em cristas e vales de escala pequena.

Entretanto, um estudo publicado em 26 de novembro de 2026 mostrou que reflectividade e iluminacao influenciaram significativamente a concordancia entre CSI, confocal de imagem, variacao de foco e fusao confocal, quando comparados com perfilometria de contato em aco inox polido e revestimentos. Os materiais nao eram tinta; portanto, o estudo e um alerta sobre dependencia optica, nao uma validacao ou reprovacao direta da CSI sobre oleo.

Para a nossa aplicacao, uma demonstracao CSI precisa responder:
- O retorno acompanha a interface superior da tinta ou penetra/transmite parcialmente?
- Como se comporta em pigmentos claros/escuros e superficies muito brilhantes?
- Qual a fracao de pontos ausentes em inclinacoes e cavidades?
- Qual o alcance Z util antes de perder franjas ou saltar para outra interface?
- O mapa e repetivel sem mudar a orientacao da amostra, e quanto tempo leva por area?

### 3.3 Terahertz - medir espessura nao e reconstruir o impasto

O Fraunhofer ITWM declara uso de terahertz para filmes umidos em revestimentos industriais, incluindo a faixa de 10-500 um, reprodutibilidade inferior a 1 um e ate 1.600 medicoes de espessura por segundo. A instituicao descreve a tecnologia como adequada a filmes molhados em substratos metalicos e nao metalicos e tambem a sistemas multicamadas.

Essa evidencia e valiosa para espessura e evolucao do revestimento, mas a informacao publica consultada nao fornece o pitch lateral nem demonstra uma matriz areal com resolucao espacial adequada as cristas de uma pincelada. O metodo deve ser tratado como **complementar para espessura de filme e interfaces**, ate que um fornecedor demonstre um mapa Z(x,y) e os respectivos limites de resolucao espacial.

### 3.4 Triangulacao - prova de possibilidade, nao equivalencia

Um artigo de 2013 descreveu um arranjo diferencial de triangulacao a laser para espessura de filme de oleo sobre agua. O estudo informa faixa de 0,1-10 mm, resolucao de 2,3 um e erro absoluto experimental inferior a +/-25 um com padroes de referencia. E util como prova de que geometrias opticas diferenciais podem medir filme de oleo.

O arranjo, porem, mede espessura numa geometria especifica de oleo sobre agua. Nao demonstra medicao de topografia 3D de tinta sobre tela/painel. A triangulacao tambem precisa ser testada quanto a retornos especulares, transparencia, cor e multiplos reflexos; esses efeitos podem causar pontos fantasmas, saltos ou ausencia de leitura.

## 4. O que os estudos recentes mudam na selecao

A literatura mais recente de medicao areal em aquisicao single-shot ressalta que velocidade, resolucao lateral, resolucao axial, alcance e rastreabilidade nao sao objetivos independentes. As tecnicas convencionais confocal, CSI e variacao de foco frequentemente usam varredura axial, lateral ou aquisicao sequencial. Um sensor confocal de linha permite obter perfis densos rapidamente, mas ainda exige movimento relativo em Y para reconstruir uma area. Metodos de aquisicao unica existem, porem distribuem a informacao em espaco, espectro ou angulo e assumem compromissos proprios de resolucao e faixa.

O estudo de reflectividade de 2026 acrescenta que a superficie optica reconstruida pode divergir da superficie mecanica e que reflectividade/iluminacao afetam a concordancia de metodos opticos. Para uma tinta parcialmente translucida ou muito brilhante, o primeiro retorno, a interface superior e qualquer retorno interno precisam ser identificados experimentalmente - nao podemos presumir qual deles o sensor reportara como altura da tinta.

## 5. Referencial de metrologia e rastreabilidade

A selecao e qualificacao devem seguir a familia ISO 25178, na edicao aplicavel ao principio instrumental:

- **ISO 25178-600:2019** - caracteristicas metrologicas comuns de metodos de topografia areal; a edicao foi confirmada em 2024.
- **ISO 25178-700:2022** - procedimentos genericos para calibracao, ajuste e verificacao de caracteristicas metrologicas comuns dos instrumentos areais.
- **ISO 25178-602:2025** - caracteristicas de instrumentos com sonda confocal cromatica.
- **ISO 25178-604:2025** - caracteristicas de instrumentos de interferometria de varredura por coerencia (CSI).

Calibracao, ajuste e verificacao sao coisas diferentes. O fabricante ajustar o sensor ou fornecer uma resolucao nominal nao demonstra rastreabilidade do nosso processo de medicao. O relatorio de qualificacao precisa registrar padroes de referencia, valores certificados e incertezas, condicoes de medicao, residuos, repetibilidade, deriva, regiao de operacao e limitacoes observadas.

## 6. Plano de qualificacao - sem comprar equipamento antecipadamente

### Etapa A - padroes e estabilidade do sistema

1. Medir padroes rastreaveis de altura escalonada, plano e geometria lateral, usando a faixa de trabalho e a mesma montagem que sera usada na tinta.
2. Caracterizar ruido Z em uma superficie de referencia estavel, repetibilidade de perfil e estabilidade ao longo do tempo.
3. Verificar pitch X e Y, escala Z, linearidade no alcance util e erro de reconstrucao em bordas/cristas.
4. Repetir apos remontagem e em outro dia; separar repetibilidade de curto prazo da reprodutibilidade entre sessoes.
5. Registrar todas as configuracoes de iluminacao, exposicao, ganho, filtro, threshold, averaging e algoritmo de reconstrucao.

### Etapa B - compatibilidade optica com oleo

Preparar cupons descartaveis do mesmo substrato pretendido e uma matriz de filmes de tinta real. Nao usar o X3P de referencia como dado fisico. Incluir:
- cores/pigmentos claros, escuros e saturados;
- filmes finos e camadas espessas;
- regioes lisas/brilhantes e texturizadas;
- cristas, vales, bordas e inclinacoes variadas;
- diferentes tempos desde aplicacao, mantendo temperatura e ambiente registrados.

Para cada condicao, medir o mapa e registrar a taxa de pontos validos, saturacao, retornos multiplos, deslocamento de altura aparente, dependencia angular, ruido e tempo necessario para um mapa completo. Nao aplicar leveling ou preenchimento de buracos no dado bruto.

### Etapa C - dinamica da pincelada

Somente apos A e B apresentarem repetibilidade suficiente:
- fixar o plano de referencia independente da tinta;
- capturar uma pincelada controlada e uma regiao de substrato sem tinta no mesmo referencial;
- adquirir mapas em tempos definidos apos pen-up, por exemplo 0, 1, 10 e 60 s, com timestamps reais;
- executar pelo menos cinco repeticoes independentes como triagem inicial e repetir em sessoes diferentes;
- comparar as series sem alterar a orientacao do sensor ou do substrato;
- medir massa transferida gravimetricamente em ensaio separado para comparar volume integrado, sem forcar que uma tecnica compense o erro da outra.

A triagem de cinco repeticoes nao e garantia universal de tamanho amostral. Se a variacao observada ou a incerteza forem altas, aumentar repeticoes e redesenhar o experimento.

## 7. Perguntas obrigatorias ao fabricante de um sensor confocal cromatico

Antes de aceitar uma demonstracao como satisfatoria, pedir respostas documentadas:

1. Qual a exatidao/linearidade e a incerteza por ponto, separadas da resolucao nominal? Qual a definicao do +/-0,05% e a faixa usada no calculo?
2. Por que a ficha CLI8500-7 informa 2.624 pontos/perfil na tabela e 2.688 pontos na nota sobre linearidade?
3. Qual frequencia de perfil e atingivel com a faixa Z completa, linha X completa e configuracao de exposicao necessaria? O limite de 10 kHz e valido para essa combinacao?
4. Qual o angulo utilizavel em uma superficie com reflexao direta e quais criterios definem um ponto valido?
5. O software distingue a interface superior de multiplos retornos em tinta translucida ou com particulas/pigmentos? Como sao identificados NaN, saturacao e multiplas superficies?
6. Pode ser fornecida uma demonstracao com amostras reais de tinta a oleo umida, incluindo pigmentos claros/escuros, superficies brilhantes e cristas ingremes?
7. Quais formatos nativos, metadados, coordenadas calibradas, timestamps, flags de validade e sinais espectrais podem ser exportados via GigE Vision/SDK? E possivel salvar os dados brutos sem suavizacao ou filtros?
8. Como funcionam trigger, encoder, sincronizacao e carimbo temporal para reconstruir a coordenada Y sem acumular erro de movimento?
9. Que padroes certificados sao usados para calibrar vertical/lateralmente o modelo especifico e qual certificado/incerteza sera entregue?
10. E possivel realizar teste de emprestimo ou demonstracao tecnica com nossas amostras antes de cotacao/compra?

## 8. Criterios de avanco / bloqueio

**Avancar para prototipo de aquisicao** somente se a demonstracao mostrar, com amostras reais:
- topografia superior coerente com padroes e referencia;
- erro/repetibilidade compativeis com a menor estrutura de impasto que queremos preservar;
- cobertura de pontos e angulo utilizavel suficientes nas cristas e vales;
- estabilidade entre cores, brilho e diferentes estados de molhamento;
- sincronismo XY e timestamps verificaveis;
- exportacao de dados nativos/calibrados com unidades, coordenadas, flags de validade e configuracao registrada.

**Bloquear a selecao** se a medida variar com pigmento/angulo de modo nao caracterizado, se houver retorno de interface interna confundido com a superficie superior, se o sensor so entregar valores ja filtrados sem proveniencia, se as lacunas forem preenchidas sem transparencia, ou se o tempo de mapa for incompativel com a evolucao do filme.

A selecao comercial fica suspensa ate existir esse pacote de evidencias. O CLI8500 e a primeira demonstracao a pedir, nao uma compra recomendada nem um sensor ja validado para Aladyn.

## 9. Consequencia arquitetural para o Aladyn

Manter o contrato neutro de medicao:
- arquivo nativo imutavel com SHA-256;
- adaptador especifico do fabricante, versionado, que converte para ALADYN_HEIGHT_GRID_CSV_V1;
- metadados de unidade, eixo, pitch, origem, referencial, plano Z e incerteza;
- bitmap/flags de validade preservados sem tratar overlays como mascara;
- captura e conversao separadas de analise temporal;
- sem registro, nivelamento, interpolacao ou filtragem implicitos.

O importador X3P V1 permanece util como primeira porta de entrada interoperavel. Nao se deve estender o contrato X3P para acomodar um equipamento que nao exporte X3P. Quando um sensor for escolhido, criar um adaptador proprio para o arquivo/stream real, preservar a origem, e validar o grid exportado com padroes e medicoes repetidas.

## 10. Fontes e limitacoes da evidencia

1. Niese, S. & Quodbach, J. (2018), *Application of a chromatic confocal measurement system as new approach for in-line wet film thickness determination in continuous oral film manufacturing processes*, International Journal of Pharmaceutics 551, 203-211. DOI: https://doi.org/10.1016/j.ijpharm.2018.09.028. Demonstra filme polimerico umido, nao oleo artistico.
2. Li, J. et al. (2024), *High-Precision Chromatic Confocal Technologies: A Review*, Micromachines 15(10), 1224. DOI: https://doi.org/10.3390/mi15101224. Revisao da tecnologia e seus compromissos entre fonte espectral, deteccao e processamento.
3. Michihata, M., Masui, S. & Takahashi, S. (30 Nov 2026), *Single-shot optical measurement of areal surface topography for manufacturing: a review*, Micro Nano Manufacturing 2, 24. DOI: https://doi.org/10.1007/s44374-026-00033-w. Revisao recente de aquisicao areal single-shot; nao demonstra que o metodo seja adequado a tinta a oleo.
4. Niemczewska-Wojcik, M. et al. (26 Nov 2026), *The influence of surface reflectivity on the accuracy of surface topography mapping with non-contact measurement techniques*, Scientific Reports. DOI: https://doi.org/10.1038/s41598-026-82176-4. Estudo em aco polido/revestimentos, nao oleo; usado como alerta para reflectividade e iluminacao.
5. Micro-Epsilon, *Data Sheet confocalLINE*, modelo CLI8500-7: https://www.micro-epsilon.co.uk/fileadmin/download/products/cat--confocalLINE--en.pdf. Fonte do fabricante para os valores tabulados. A inconsistencia entre 2.624 e 2.688 pontos requer esclarecimento do fornecedor.
6. Micro-Epsilon, *Next-generation 3D measurement technology*, 22 Sep 2026: https://www.micro-epsilon.com/newsroom/news/next-generation-3d-measurement-technology/?sLang=en. Fonte comercial do fabricante; afirma uso em superficies refletivas/translucidas, nao validacao independente em tinta.
7. Fraunhofer ITWM, *Paint Thickness Measurement for the Highest Quality*: https://www.itwm.fraunhofer.de/en/departments/processes-materials/layer-thickness-measurement/coating-thickness-measurement-multi-layer.html. Fonte institucional de aplicacao para filme umido e camadas; trata de espessura, nao prova um mapa areal de impasto.
8. Ge, B. et al. (2013), *Designing an optical set-up of differential laser triangulation for oil film thickness measurement on water*, Review of Scientific Instruments 84, 013105. DOI: https://doi.org/10.1063/1.4788937. Filme de oleo sobre agua em arranjo diferencial; nao equivale a tinta sobre substrato.
9. ISO 25178-600:2019 - caracteristicas metrologicas de metodos de topografia areal: https://www.iso.org/standard/67651.html.
10. ISO 25178-700:2022 - calibracao, ajuste e verificacao: https://www.iso.org/standard/78204.html.
11. ISO 25178-602:2025 - sonda confocal cromatica: https://www.iso.org/standard/79674.html.
12. ISO 25178-604:2025 - CSI: https://www.iso.org/standard/79676.html.

Nenhuma dessas fontes, isoladamente, demonstra que um equipamento comercial consiga medir todas as superficies, cores, espessuras, inclinacoes e estados de cura relevantes para o Aladyn. Essa lacuna deve ser fechada com demonstracao em tinta real, dados nativos e orcamento de incerteza antes de qualquer decisao comercial ou integracao de producao.
