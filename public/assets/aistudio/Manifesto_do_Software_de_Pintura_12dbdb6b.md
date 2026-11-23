# Manifesto do Software de Pintura

*Como construir um estúdio de pintura digital, do primeiro pixel ao instalador. Guia agnóstico de tecnologia, destilado do projeto Lumenia Art Studio / Aladyn Engine.*

Versão 1.0 · 26 de outubro de 2026 · Base: o repositório lumenia-art-studio (fork antigravity v2): documentação, código do motor C++, da ponte e da interface, testes e changelog de decisões.

## Como ler este manifesto

Este texto tem uma ambição: que uma pessoa que nunca construiu um programa de pintura consiga, só com ele, projetar e construir um. E que quem já construiu reconheça nele as armadilhas que custam meses. Ele não ensina uma linguagem nem uma biblioteca. Ensina **decisões**, na ordem em que precisam ser tomadas, com as razões, os números que servem de ponto de partida e os erros reais que já foram cometidos e corrigidos.

Três marcas aparecem ao longo do texto:

- **\[LEI\]**: regra que, se violada, cobra juros compostos. Não negocie sem registrar a exceção e o motivo.
- **\[PRÁTICA\]**: o caminho que funcionou. Alternativas existem, mas exija evidência para trocar.
- **\[REFERÊNCIA\]**: um valor medido ou escolhido no projeto-base. É ponto de partida, não dogma: meça no seu hardware e substitua.

**Nota de honestidade.** O projeto-base escreveu, por semanas, frases como “latência menor que 1,2 ms” e “725 testes” sem medir. Depois mediu e corrigiu: o traço de 120 amostras custava em média 19 ms no motor (cerca de 0,16 ms por amostra), e a latência ponta a ponta com mesa digitalizadora no Windows ainda não tinha sido medida. A documentação também dizia “tiles de 64×64” enquanto o código usa 128×128. Por isso este manifesto cita números com a condição em que foram obtidos e trata como hipótese o que não foi medido. Faça o mesmo no seu projeto.

**Vocabulário mínimo.** *Motor*: o código que guarda e transforma pixels. *Casca*: o código que mostra e recebe gestos (interface). *Ponte*: o que liga os dois quando estão em linguagens diferentes. *Dab* (carimbo): uma aplicação instantânea da ponta do pincel numa posição, com tamanho, opacidade, ângulo e cor; um traço é uma sequência de dabs espaçados ao longo de um caminho. *Tile*: bloco quadrado de pixels, unidade de armazenamento, compressão, histórico e atualização. *Documento*: a tela do artista (camadas, papel, seleção, cor, câmera). O glossário completo está no apêndice.

## Parte I. A promessa

### 1. O que um software de pintura promete

Um programa de pintura é uma máquina que transforma gesto em pixels. Tudo o que ele faz bem decorre de três promessas ao artista; tudo o que faz mal é uma promessa quebrada.

1. **Resposta.** O traço aparece onde e quando a mão esperou. O artista não pode perceber o programa entre a caneta e a tela: sem engasgo ao rodar a tela, sem diálogo travado, sem espera para salvar. O projeto-base chama isso de *estado de fluxo*: o software deve desaparecer e operar como extensão do braço.
2. **Integridade.** Nada que o artista fez se perde: nem por queda de energia, nem por disco cheio, nem por atualização de versão, nem por falta de memória. O arquivo pertence a ele, em formato aberto e documentado.
3. **Fidelidade.** O que ele vê é o que exporta e o que imprime: cor gerenciada, prévia idêntica ao resultado, a mesma matemática na tela e no arquivo.

**Corolário de produto: decida cedo o que você não é.** O projeto-base registrou como decisão em aberto se disputaria animação, vetor e quadrinhos (terreno do Clip Studio) ou ficaria no nicho “pintura rápida e leve, sem assinatura” (terreno do Paint Tool SAI e do Infinite Painter). Cada capacidade a mais é superfície a mais para testar, documentar e manter. Um programa que é excelente em pintar vence um que é mediano em tudo.

### 2. As dezoito leis

São numeradas porque são citadas ao longo do texto. Cada uma nasceu de um defeito real.

- **Lei 1. O traço é sagrado.** Nada entra no caminho caneta → pixel que não seja imprescindível: nada de alocar sem necessidade, bloquear, formatar texto ou tocar a rede.
- **Lei 2. Todo pixel do documento mora numa estrutura só.** No projeto-base, “pixel que não está na grade de tiles não é salvo nem desfeito”. Forma e texto rasterizados pela interface são *entregues* ao motor e passam a morar na grade.
- **Lei 3. O motor não conhece a casca.** Sem interface, sem script, sem rede: só a biblioteca padrão e paralelismo. Assim ele é testável sozinho.
- **Lei 4. Um algoritmo, um lugar.** Duas implementações da mesma conta divergem. A interface liga o motor, nunca reimplementa (snap, simetria, transformação, morfologia de seleção ficam no motor).
- **Lei 5. A interface não promete o que o motor não faz.** Item de menu, opção de combo ou painel sem comportamento real é defeito, não lacuna, e vem antes de qualquer feature nova.
- **Lei 6. Meça antes de afirmar.** Número sem comando e data é adjetivo. Intuição de desempenho não vira arquitetura antes de benchmark.
- **Lei 7. Estado tem um dono.** Dado mostrado por mais de uma tela mora num estado compartilhado; as telas são views dele.
- **Lei 8. Atomicidade.** Nunca deixe o documento pela metade: aloque tudo antes de mexer no estado vivo, valide tudo antes de trocar, grave num temporário e substitua.
- **Lei 9. Falhe alto.** Nenhum erro engolido. Falha de disco no histórico aborta o passo de forma limpa, preserva a memória e avisa o artista.
- **Lei 10. Determinismo.** Mesmo traço, mesmos bytes, em qualquer máquina: ruído por inteiros, ordem de soma fixa, física do pincel sem relógio de parede.
- **Lei 11. Exatidão antes de velocidade.** Otimização que muda um byte só entra com tolerância declarada, medida e testada.
- **Lei 12. Memória proporcional ao que foi pintado.** Uma tela de 16K custa o que foi tocado, não o que existe.
- **Lei 13. O arquivo é do artista.** Formato aberto, versionado, migrável, com o perfil de cor dentro.
- **Lei 14. Soberania.** Funciona sem login e sem rede; nada que contenha arte sai da máquina sem consentimento explícito.
- **Lei 15. Decomponha por responsabilidade, não por linhas.** Fatiar um arquivo de 450 linhas em três de 150 que continuam sendo um objeto só não resolve nada.
- **Lei 16. Regra sem teste é desejo.** Toda lei arquitetural tem um teste que a faz cumprir, com uma catraca que só deixa o número melhorar.
- **Lei 17. Fundação antes de andares.** Uma fatia vertical mínima, de ponta a ponta, antes de largura.
- **Lei 18. A documentação é parte do código.** Cada pasta tem um README verdadeiro, e um teste falha quando ele envelhece.

## Parte II. Arquitetura

### 3. Três pilares e uma fronteira

**\[LEI\]** Separe o programa em três pilares, mesmo que seja uma única linguagem.

- **Motor.** Linguagem compilada de alto desempenho. No projeto-base: C++20, sem Qt e sem Python, só biblioteca padrão e OpenMP. Guarda pixels, compõe camadas, desenha dabs, desfaz, serializa tiles.
- **Ponte** (só se houver duas linguagens). Traduz tipos, valida buffers, mapeia erros. **Sem regra de negócio.** Um único módulo da casca a importa.
- **Casca.** Apresentação, orquestração, ferramentas interativas, painéis, arquivos, configurações. No projeto-base: Python com Qt.

Se o seu programa é monolíngue, mantenha os três como pastas de topo com as mesmas regras de dependência; a ponte vira a pasta de adaptadores.

**Camadas dentro do motor \[PRÁTICA\].** Quatro camadas, com inclusão só para baixo e um teste que falha em qualquer ciclo: `utils` (tipos de valor e funções puras) → `infrastructure` (compressão, disco de rascunho, minidump, telemetria) → `core` (os domínios) → `boundary` (orquestradores e API pública). Dentro do `core` declare uma ordem, de baixo para cima, e trate-a como contrato entre irmãos:

1. `math`: Bézier, viewport, simetria, snap de guias, trajetória.
2. `texture`: texturas 2D e procedurais (ponta e papel).
3. `color`: perfis, espaço linear, HSV.
4. `stroke`: eventos de ponteiro, velocidade, estabilizador.
5. `canvas`: tiles, grade, mipmaps.
6. `selection`: máscara, varinha, formas, morfologia.
7. `brush`: perfil do pincel e dinâmica.
8. `document`: camadas, pilha, composição.
9. `history`: desfazer/refazer.
10. `raster`: dabs, interpolação, balde, transformação.
11. `engines`: os mini-motores de pincel (o mais alto; ninguém o inclui).

O projeto-base chegou a ter 9 pares de pastas em ciclo e os desfez movendo responsabilidades: tipos de valor (ponto, retângulo, cor, dab) desceram para `utils` porque quase todos os módulos os usavam; o histórico saiu de `canvas` porque precisa conhecer a pilha de camadas e a seleção; a seleção saiu de `raster` para que o histórico a guarde sem depender de rasterização. **Lição:** um ciclo de pastas quase sempre indica um tipo de valor ou uma responsabilidade no lugar errado, não um problema de `include`.

**Fachada única e orquestradores \[PRÁTICA\].** A API pública do motor é uma fachada que *traduz e delega*. Qualquer método com mais de umas quatro linhas é lógica que pertence a um orquestrador (o projeto-base deixou a fachada chegar a 929 linhas antes de decompô-la). Orquestradores são funções sem estado próprio que recebem explicitamente um contexto de documento (pilha de camadas, compositor, buffer de saída, cor de fundo, geração do documento, mipmap). Uma fábrica é o único lugar que conhece a lista concreta de pincéis.

**Um contexto de motor por documento \[PRÁTICA\].** Cada documento aberto tem sua própria instância (pixels, histórico, camadas isolados). Trocar de aba é trocar o contexto ativo em tempo constante. Depois da troca, ressincronize no motor o estado do pincel (cor, tamanho, preset), ou o artista pintará com o pincel da aba anterior.

**A ponte \[LEI quando existir\].**

- Contrato tipado e versionado (stub de tipos) mais uma constante de versão nos dois lados, e um teste que compara o contrato com o binário compilado. Mudou o contrato? Suba a versão.
- Posse de buffers: nenhum ponteiro cru atravessa a fronteira. Exporte cópias imutáveis, para eliminar uso-após-liberação.
- Política de threads: o motor não é reentrante; **uma única thread** (a da interface) o chama. O bloqueio global do interpretador só é solto em trabalho que não toca a fachada e que opera sobre objetos que a chamada possui sozinha (compressão de um instantâneo copy-on-write, decodificação de camada na abertura, prévia de pincel em buffer próprio). Um teste conta as liberações e reprova uma nova que não esteja numa tabela documentada.
- Capacidade exposta sem chamador de produção precisa de razão registrada e de cobertura de teste. Não a apague nem a esqueça.

### 4. Contratos entre componentes

O projeto-base viveu o pior caso e o documentou. Diagnóstico em uma frase: **o teto de linhas foi cumprido fatiando arquivos, não responsabilidades**. Por meses havia zero arquivos acima do limite e mesmo assim o código virou espaguete. Medido num dia: 781 `hasattr`, 408 `getattr` com valor padrão, 349 acessos ao estado privado de outro objeto, 15 exceções engolidas. Depois das correções do mesmo dia: 465, 265, 71 e 0.

**Os quatro caminhos permitidos \[LEI\].** Todo fluxo de informação entre duas peças usa exatamente um destes:

1. **Estado compartilhado (fonte única).** Para dado que mais de uma tela mostra ou edita. O estado tem setters que validam e sinais que avisam. Valor igual não emite, então não há laço.
2. **Serviço registrado.** Um provedor registra a implementação de um contrato; o consumidor pede pelo tipo e a **injeta pelo construtor** nos seus widgets. Nenhum widget faz busca global.
3. **Sinal público do dono.** Para avisar “aconteceu X” sem saber quem se importa. Declarado na classe, com tipos, documentado.
4. **Contrato do motor.** Tudo que toca pixels ou o perfil nativo passa por um contrato (interface) do motor, e só ele. Ninguém além do cliente da ponte importa o módulo nativo.

**Padrões proibidos, cada um com um caso real:**

- **Tatear objeto alheio** (`hasattr`, `getattr`): o chamador não sabe o tipo e adivinha. Corrigido fazendo o painel escrever no estado do pincel e se atualizar pelo sinal dele.
- **Mesmo dado em vários donos sincronizados à mão:** a cor existia em seis lugares (workspace, canvas, roda, painel, barra, motor). Corrigido com uma cor única e as demais como views.
- **Dois caminhos até o motor para o mesmo valor:** o painel escrevia o tamanho no motor e emitia um sinal que o workspace transformava em outra escrita. Corrigido com um único escritor `estado → motor`.
- **Decomposição falsa:** função livre `f(painel)` que mexe em `painel._x`. Ao dividir uma classe, extraia um **colaborador** que possui o estado que usa, recebe dependências no construtor e expõe API pública pequena.
- **Mixin que pergunta por si mesmo** (`hasattr(self, ...)` repetido 30 vezes): o método pertence a uma base comum ou o mixin vira colaborador.
- **Teste que fixa o espaguete:** um teste “provava” que a miniatura atualizava chamando um método num `MagicMock`, que aceita qualquer atributo. O método não existia em lugar nenhum, o teste passava e a miniatura nunca mudava. Teste contrato com objetos reais ou fakes com os métodos do contrato.
- **Duas cópias da mesma tela** sincronizadas à mão, e **publicar o dicionário inteiro** (mudar o “modo” reescrevia a interpolação com o valor velho). Publique só o campo editado.
- **Regra entre estados replicada em cada tela** (“formas usam a cor do pincel” existia em três lugares e uma cópia zerava a transparência do fundo): a regra mora em um arquivo.
- **Botão que alcança o canvas pelo pai** (`parent().canvas.commit()`): o botão emite um comando de um enum canônico.
- **Vários caminhos para a mesma coisa:** a câmera era empurrada ao motor por cinco cópias da mesma chamada; agora há uma só (`publish_view`).

**Como dividir um arquivo grande, do jeito certo \[PRÁTICA\]:** (1) liste as responsabilidades em frases; se não cabe numa frase, são várias; (2) para cada responsabilidade que sai, pergunte quem é dono do estado que ela usa, e o estado vai junto; (3) crie um colaborador com esse estado, dependências por construtor e API pequena; (4) nada de `def f(owner, ...)` lendo `owner._x`, nada de mixin novo; (5) meça o acoplamento antes e depois: os números do arquivo só podem cair.

### 5. Plugins e extensibilidade

No projeto-base até painel de pincéis, camadas e telemetria são plugins. Vale a pena se você quer terceiros ou módulos opcionais; custa disciplina.

- **Plugin nunca importa plugin** \[LEI\]. Falam pelo registro de serviços.
- **Ciclo de vida \[PRÁTICA\].** Descoberta → resolução de dependências por ordenação topológica (ciclo é erro) → ativação (instancia, ativa dependências, injeta contexto) → desativação em ordem inversa. **Rollback:** se a ativação falha, rode só os ganchos que já começaram e deixe o gerenciador sem estado parcial. Falha de plugin de sistema interrompe a inicialização.
- **Contexto mínimo.** O plugin recebe só o que precisa (registro de serviços e a janela). O projeto-base *removeu* do contexto o motor inteiro, porque ninguém o usava e ele entregaria o motor a pacotes de terceiros.
- **Pacotes externos:** manifesto declarativo (id, versão semântica, versão mínima da API, dependências, permissões de um conjunto fechado, hash SHA-256 por arquivo), extração segura (sem symlink, sem path traversal, sem entrada duplicada, limite de tamanho), promoção atômica e **quarentena** se o manifesto não bater com a classe carregada.
- **Seja honesto sobre permissões:** declarar “filesystem” ou “network” num manifesto é declaração de intenção verificada em esquema, **não um sandbox**. Não venda como segurança o que é metadado.

## Parte III. O modelo de dados

### 6. O canvas esparso por tiles

**\[LEI\]** Nunca guarde uma camada como um bitmap contíguo do tamanho do documento. Guarde uma **grade esparsa de tiles**.

- **Tile.** \[REFERÊNCIA\] 128×128 pixels: 64 KiB em RGBA de 8 bits, 128 KiB em 16 bits. Tamanhos menores aumentam sobrecarga de grade e de histórico; maiores desperdiçam cópia e compressão em traços pequenos. Meça o seu.
- **Tile ausente = transparente.** Alocar só ao primeiro pixel não transparente; podar vazios depois. Vazio é “alfa zero” (em 16 bits, alfa 1 não é vazio mesmo estreitando para 0).
- **Copy-on-write.** Cópias de tile compartilham o buffer até alguém escrever (`ensureUnique`). É o que torna instantâneos, histórico, opacidade de traço e prévias baratos.
- **Compressão sob demanda.** Tiles de camadas inativas são comprimidos com LZ4 (rápido, sem dependência). Leitura sem mudar o tile (`view`) descomprime num buffer de trabalho por thread e *mantém o tile comprimido*.
- **Formato de pixel como parâmetro, não como constante.** Um documento tem um formato (RGBA8 ou RGBA16, depois float). Toda camada, tile, grade, compositor e passo de histórico carrega esse formato; misturar é recusado antes de qualquer escrita. Escreva o código genérico uma vez e instancie para cada formato (o 8 bits não pode mudar um byte por causa do 16).
- **Conversões.** 8 → 16 por ×257 (exato: 255 vira 65535) e 16 → 8 pelo inteiro mais próximo.
- **Limites validados antes de alocar.** \[REFERÊNCIA\] 16384 px de lado em 8 bits e 8192 em 16 (o buffer composto de 16384² em 16 bits teria 2³¹ bytes). O motor é quem diz o limite; a interface pergunta e não repete o número. Recuse com exceção clara, nunca com `std::bad_alloc` depois.
- **Alocar sem zerar** quando o próximo passo escreve cada byte: zerar 1 GiB num canvas de 16384² é uma passada inteira desperdiçada.
- **Redimensionar preserva o que está fora da borda** (o artista pode estender a tela de volta); *recortar* descarta o exterior e translada a origem.
- **Retângulo de dano.** Toda escrita registra a união dos pixels alterados desde a última leitura (um retângulo ou vazio). Errar para mais custa trabalho; errar para menos mostra pixel velho na tela. Só o compositor escreve no buffer de saída, então só ele sabe o dano.
- **Pirâmide de mipmap** (1/2, 1/4, 1/8) para exibir com zoom afastado; refaz só a região avisada, e tudo quando o tamanho ou a cor do papel mudam.

**Alfa reto ou pré-multiplicado?** Decida uma vez e documente. O projeto-base armazena sRGB com alfa reto (preserva a cor em alfa baixo, que em 8 bits pré-multiplicado perde precisão) e faz a matemática de mistura em alfa pré-multiplicado para evitar halos cinzentos nas bordas semitransparentes.

### 7. Documento e camadas

- **Estrutura.** Árvore de nós: camada raster, grupo, camada de ajuste (filtro não destrutivo). Propriedades comuns: visibilidade, trava, trava de alfa (*alpha lock*), opacidade, modo de mesclagem, recorte (*clipping*) à camada de baixo. Visibilidade de grupo é recursiva sem alterar a propriedade dos filhos.
- **Identidade imutável.** Todo nó recebe um UID inteiro crescente, preservado por toda a vida do documento. O espelho do motor usa o *mesmo* UID, e a sincronização tem **um escritor único**.
- **Validação de integridade** (`validate_integrity`): UIDs únicos, referências pai/filho consistentes, **ausência de ciclos**, camada ativa existente. Se a estrutura divergiu entre casca e motor, a transação é abortada antes de corromper.
- **Camada 0 = papel.** Cor contínua (e textura opcional) renderizada sem ocupar bitmap.
- **Mesclar para baixo e achatar grupo** usam a mesma passada de mistura, com ou sem recorte à base, e recusam pilha de formatos mistos.
- **Modos de mesclagem.** \[REFERÊNCIA\] 13 modos (Normal, Multiplicar, Tela, Sobrepor...) mais Apagar. O enum é espelhado 1:1 nos dois lados e um teste de contrato o confere. **Modo novo entra em uma tabela só**, uma equação por canal, e vale para 8 e 16 bits. Escolha o modo **uma vez por pixel**, não por canal (escolher por canal custou 30% no Darken).
- **Grupos isolados** compõem num acumulador próprio e se fundem ao destino quando fecham (diferente de “passar através”).
- **Lacunas que o projeto-base admite:** máscara de camada (só existe recorte), camada de texto editável (o texto vira pixels), gradiente e recorte. Um software de pintura profissional precisa de máscara de camada cedo; planeje o espaço para ela.

### 8. Composição: transformar camadas em tela

**Espaço de mistura.** Há duas escolhas legítimas e o artista as sente: misturar nos valores sRGB codificados (o comportamento histórico do Photoshop e do SAI) ou em **luz linear** (fisicamente correto, gradientes e transparências mais naturais). Ofereça a escolha por documento e deixe claro qual é o padrão. No modo de alta precisão (*Deep Color*), acumule em ponto flutuante de dupla precisão e **quantize uma única vez** na conversão para a tela.

**Alfa sobre (pré-multiplicado).**

```
C_out = C_src + C_dst · (1 − α_src)
α_out = α_src + α_dst · (1 − α_src)
```

**Núcleo de mistura por linha \[PRÁTICA\].**

- Uma camada gera um **plano de mistura** uma vez (modo, gama, profundidade, opacidade, tabelas) e cada linha de pixels é misturada com ele.
- **SIMD escolhido na hora de rodar.** Detecte a CPU e despache entre escalar e AVX2 (8 pixels por vez, com `gather` em tabelas). Só as funções com alvo AVX2 levam a flag de compilação e só rodam *depois* do teste de CPU, para que o mesmo binário distribuído rode em qualquer máquina.
- **Tabelas em vez de `pow` por pixel:** sRGB ↔ linear por LUT (caminho rápido de 12 bits e um de precisão estendida). Em 16 bits: `toLinear` de 65536 entradas e `encode` interpolada de 16385 pontos, com erro máximo medido de 0,223 passo de 16 bits.
- **Regra de exatidão \[LEI\].** O laço de 8 bits é *exato*: dá os mesmos bytes que a **definição de referência** (lenta e clara, uma função por pixel), conferido em milhões de pixels. Em 16 bits o projeto-base tem um único laço aproximado (Normal em float), com erro máximo medido de 1 nível de 16 bits, e o teste falha se passar disso. Todo laço novo entra com sua linha no teste que o compara com a referência.

**Composição sob demanda (projeção) \[PRÁTICA\].** Não recomponha o documento inteiro a cada mudança.

- O buffer composto é dividido em tiles (128×128) com um bit de “velho”. Quem muda o documento **marca**; quem lê **recompõe só o que lê**.
- Composições por região (traço, colagem, balde, transformação) refazem inteiros os tiles velhos que tocam e deixam frescos os que cobrem por inteiro.
- **Filtros de área** (desfoque, nitidez) pedem vizinhos: componha a região com o dobro do alcance de contexto e escreva no buffer de saída só a área que a mudança pode alterar (região mais um alcance); a faixa de fora volta como estava.
- **O traço em andamento é composto como sobreposição logo acima da camada ativa, sem gravar nela.** É o que garante que a prévia e o resultado final sejam idênticos (WYSIWYG) e permite descartar o traço com Esc.
