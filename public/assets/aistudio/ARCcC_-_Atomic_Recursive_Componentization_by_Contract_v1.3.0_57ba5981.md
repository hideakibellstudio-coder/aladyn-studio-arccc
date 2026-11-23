<!-- ARCcC - Manifesto de Extensão e Atualização de Metodologia, v1.3.0 (2026-10-23)
     Escrito pelo Proprietário do Projeto e Designadores do Ecossistema Autónomo.
     v1.3.0 consolida a infraestrutura cibernética de desenvolvimento assistido por agentes de IA
     através da introdução dos novos Pilares 4 e 5 (mcp-practical-vision/ e telemetry-benchmarking/),
     extensão das Regras de Ouro (Regras 6 e 7) e da Seção 17: O Ciclo Empírico. -->

# ARCcC - Atomic Recursive Componentization by Contract

## Metodologia Universal de Arquitetura por Decomposição Recursiva e Isolamento Absoluto por Pastas
### Manifesto de Extensão e Atualização de Metodologia, v1.3.0 (2026-10-23)
*Escrito pelo Proprietário do Projeto e Designadores do Ecossistema Autónomo*

---

## Índice

1. [Fundamentos Filosóficos](#1-fundamentos-filosóficos)
2. [Pilares da Arquitetura](#2-pilares-da-arquitetura)
3. [Estrutura Hierárquica Detalhada](#3-estrutura-hierárquica-detalhada)
4. [Regras de Ouro e Aplicação Prática](#4-regras-de-ouro-e-aplicação-prática)
5. [Exemplos de Implementação](#5-exemplos-de-implementação)
6. [Padrões de Comunicação](#6-padrões-de-comunicação)
7. [Gatilhos de Decomposição](#7-gatilhos-de-decomposição)
8. [Benefícios e Trade-offs](#8-benefícios-e-trade-offs)
9. [Guia de Transição para ARCcC](#9-guia-de-transição-para-arccc)
10. [Ferramentas e Automatização](#10-ferramentas-e-automatização)
11. [Estudos de Caso e Aplicações](#11-estudos-de-caso-e-aplicações)
12. [Conclusão e Visão Final](#12-conclusão-e-visão-final)
13. [Referências e Leituras Adicionais](#13-referências-e-leituras-adicionais)
14. [Diretrizes Obrigatórias para Geração de Código por IA](#14-diretrizes-obrigatórias-para-geração-de-código-por-ia)
15. [Arquitetura Multi-Linguagem: Pilares e Ponte](#15-arquitetura-multi-linguagem-pilares-e-ponte)
16. [ARCcC em Projetos Existentes: Reconstrução Limpa sem Legado](#16-arccc-em-projetos-existentes-reconstrução-limpa-sem-legado)
17. [O Ciclo Empírico: Instrumentação Autônoma, Simulação Dinâmica e Governança Baseada em Evidências (Pilares 4 e 5)](#17-o-ciclo-empírico-instrumentação-autônoma-simulação-dinâmica-e-governança-baseada-em-evidências-pilares-4-e-5)

---

## 1. Fundamentos Filosóficos

### 1.1 O Princípio da Caixa Preta Universal

A ARCcC propõe que **todo diretório é uma caixa preta** que encapsula completamente sua lógica interna, expondo apenas o mínimo necessário para interação com o restante do sistema. Esta abordagem transcende linguagens, frameworks e domínios de aplicação.

### 1.2 Decomposição como Ferramenta Primária

Diferente de metodologias que priorizam padrões de projeto ou arquiteturas em camadas, a ARCcC coloca a **decomposição física como mecanismo principal de gerenciamento de complexidade**. A pergunta não é "qual padrão usar?" mas sim "como posso quebrar esta responsabilidade em partes menores e isoladas?".

### 1.3 A Hierarquia Natural da Complexidade

A metodologia reconhece que a complexidade em software é fractal - assim como um organismo vivo se divide em sistemas, órgãos, tecidos e células, o software deve se dividir em módulos, submódulos, componentes e unidades atômicas.

---

## 2. Pilares da Arquitetura

### 2.1 Isolamento Absoluto por Jurisdição

Cada pasta representa uma **jurisdição soberana** com suas próprias regras, estruturas de dados e lógica de negócio. Módulos irmãos não compartilham código diretamente - toda comunicação ocorre através de contratos bem definidos.

### 2.2 Recursividade Infinita

A decomposição não tem limite teórico. Se um submódulo cresce em complexidade, ele se divide em sub-submódulos, e assim sucessivamente, até que cada unidade contenha uma responsabilidade única e atômica.

### 2.3 Ponto Único de Entrada

Cada pasta deve conter um arquivo centralizador (`index`, `mod`, `init` ou similar) que atua como:
- **Porta de entrada** para o mundo externo
- **Guardião** que decide o que é público e privado
- **Orquestrador** das funcionalidades internas

### 2.4 Contratos Explícitos

A comunicação entre caixas pretas é sempre através de:
- **Interfaces bem definidas** (ex: TypeScript interfaces, Java interfaces, C headers)
- **Eventos/Sinais** (pub/sub desacoplado)
- **APIs públicas** (REST, gRPC, etc.)

---

## 3. Estrutura Hierárquica Detalhada

### 3.1 Estrutura Universal de Referência

```
projeto/
├── fronteira/                      # CAMADA DE ENTRADA E ORQUESTRAÇÃO
│   ├── publica/                    # Interfaces públicas do sistema
│   │   ├── api/                    # Endpoints, handlers, rotas
│   │   └── eventos/                # Eventos que o sistema pode receber
│   │
│   └── orquestrador/               # Orquestrador central
│       ├── dispatcher              # Distribui ações para módulos
│       └── contratos/              # Contratos com cada módulo
│
├── nucleo/                         # NÚCLEO DE NEGÓCIO PRINCIPAL
│   ├── modulo_A/                   # JURISDIÇÃO A
│   │   ├── publico/                # O que o módulo expõe
│   │   │   ├── interfaces/
│   │   │   ├── tipos/
│   │   │   └── servicos/
│   │   │
│   │   ├── privado/                # Implementação interna
│   │   │   ├── core/               # Lógica central
│   │   │   ├── validadores/
│   │   │   └── transformadores/
│   │   │
│   │   ├── sub_modulo_1/           # SUBMÓDULO (complexidade moderada)
│   │   │   ├── index               # Ponto de entrada do submódulo
│   │   │   ├── core/               # Lógica específica
│   │   │   ├── modelos/            # Estruturas locais
│   │   │   └── testes/             # Testes unitários locais
│   │   │
│   │   └── sub_modulo_2/           # SUBMÓDULO (alta complexidade)
│   │       ├── index
│   │       ├── core/
│   │       ├── sub_sub_modulo_X/   # SUB-SUBMÓDULO
│   │       │   ├── index
│   │       │   ├── algoritmo_X/
│   │       │   └── utilitarios/
│   │       │
│   │       └── sub_sub_modulo_Y/   # OUTRA RAMIFICAÇÃO
│   │           ├── index
│   │           └── algoritmo_Y/
│   │
│   └── modulo_B/                   # JURISDIÇÃO B (independente de A)
│       ├── publico/
│       ├── privado/
│       ├── instrumentos/           # Ferramentas internas do módulo
│       └── fabricas/               # Fábricas de objetos/instâncias
│
├── infraestrutura/                 # INFRAESTRUTURA COMPARTILHADA
│   ├── persistencia/               # Acesso a dados
│   ├── comunicacao/                # Clientes HTTP, filas, etc.
│   ├── logging/                    # Logging centralizado
│   └── monitoramento/              # Métricas e observabilidade
│
└── util/                           # UTILITÁRIOS COMUNS (não-núcleo)
    ├── helpers/                    # Funções auxiliares puras
    ├── constantes/                 # Constantes imutáveis
    └── formatadores/               # Formatadores de dados
```

### 3.2 Níveis de Aninhamento

| Nível | Nome | Descrição | Gatilho de Criação |
|-------|------|-----------|-------------------|
| 0 | Projeto | Todo o sistema | Início do projeto |
| 1 | Módulo | Jurisdição principal | Domínio de negócio ou funcionalidade macro |
| 2 | Submódulo | Especialização | Quando módulo > 500 LOC ou > 7 responsabilidades |
| 3 | Sub-submódulo | Micro-especialização | Quando submódulo > 300 LOC ou > 5 responsabilidades |
| 4+ | Unidade Atômica | Componente indivisível | Quando sub-submódulo > 150 LOC |

### 3.3 Arquivos Essenciais por Nível

Cada pasta deve conter, no mínimo:

```
pasta_qualquer/
├── index               # Ponto de entrada obrigatório
├── manifest.json       # Metadados (dependências, versão, descrição)
├── README.md           # Documentação específica do submódulo
└── testes/             # Testes isolados deste escopo
    └── (testes de unidade)
```

**Arquivo `index` (ponto de entrada) - Exemplo Conceitual:**

```typescript
// index.ts de um submódulo
export * from './publico/interfaces';
export * from './publico/tipos';
export * from './publico/servicos';

// Importante: NÃO exportar nada do 'privado/'
// Importante: NÃO exportar implementações internas
```

---

## 4. Regras de Ouro e Aplicação Prática

### 4.1 As 5 Regras Fundamentais

| # | Regra | Descrição | Consequência da Violação |
|---|-------|-----------|--------------------------|
| 1 | **Isolamento de Nível** | Arquivos em uma pasta só podem importar arquivos de suas subpastas ou de pastas de infraestrutura/nível superior explicitamente contratadas | Acoplamento quebradiço, testes frágeis |
| 2 | **Sem Depêndencia entre Irmãos** | Pastas irmãs não podem se importar diretamente | Dependências circulares, dificuldade de manutenção |
| 3 | **Contrato por Interface** | Toda comunicação pública deve ser via interface/contrato, nunca implementação concreta | Alto acoplamento, dificuldade de substituição |
| 4 | **Fracionamento Preventivo** | Divida antes que o arquivo cresça demais, não depois | Dívida técnica acumulada, arquivos monstro |
| 5 | **Ponto Único de Entrada** | Cada pasta tem exatamente UM arquivo de entrada público | Confusão sobre API pública, vazamento de implementação |
| 6 | **Contrato de Telemetria Prática** *(v1.3.0)* | Toda interface pública de um módulo que manipula fluxos quentes deve exportar payloads textuais padronizados (JSON, CSV ou strings vetoriais como hashes SVG) detalhando seu comportamento físico | Cegueira de fluxo, regressão silenciosa em ambiente de execução |
| 7 | **Isolamento de Logística de Teste** *(v1.3.0)* | O código de automação de testes práticos, sementes de simulação e comparadores vive no Pilar 5 ou nos subdiretórios locais `tests/simulation/`, nunca poluindo as pastas de core e produção | Vazamento de contexto, poluição de binários em produção |

### 4.2 O Teste da Caixa Preta

Para validar se uma pasta está corretamente isolada, aplique o **Teste da Mudança**:

1. Pegue uma pasta `sub_modulo_X/`
2. Mude completamente sua implementação interna
3. **Nenhuma outra pasta deve quebrar ou precisar de alteração** (desde que a interface pública permaneça a mesma)

### 4.3 O Teste do Arquivo Mínimo

Para cada pasta, pergunte:

> "Se eu tivesse que descrever o que esta pasta faz em UMA frase, eu conseguiria?"

Se a resposta exigir mais de uma frase, a pasta provavelmente está acumulando responsabilidades demais e precisa ser decomposta.

---

## 4.4 Workflow Geral de Construção

A ARCcC não define somente como o sistema deve ser organizado. Ela também define **como pensar e executar a construção de software complexo**.

O objetivo é evitar dois extremos:

- construir tudo antecipadamente, criando abstrações sem responsabilidade real;
- construir de forma puramente local, acumulando decisões que depois impedem a evolução do sistema.

A construção deve acontecer **do fundamento para cima**, em ciclos curtos de definição, implementação e validação. A complexidade só sobe de nível quando a camada inferior demonstrou possuir uma fronteira estável e uma responsabilidade clara.

### 4.4.1 Princípio: Fundação antes de Expansão

A regra geral é:

> **Construa primeiro a menor fundação correta capaz de sustentar a próxima responsabilidade. Depois suba uma camada e repita o processo.**

O fluxo conceitual é:

```
[FUNDAMENTO]
     ↓
[MODELO]
     ↓
[CONTRATO]
     ↓
[IMPLEMENTAÇÃO MÍNIMA]
     ↓
[TESTE]
     ↓
[EVIDÊNCIA]
     ↓
[PRÓXIMA RESPONSABILIDADE]
     ↓
[REPETIR]
```

Isso significa que uma funcionalidade futura pode ser **considerada arquiteturalmente agora sem ser implementada agora**.

A arquitetura deve deixar espaço correto para a evolução, mas a implementação deve nascer somente quando a responsabilidade existir de fato.

### 4.4.2 Ciclo Geral de Construção

Todo componente novo deve passar pelo seguinte ciclo:

```
1. ENTENDER
      ↓
2. DELIMITAR RESPONSABILIDADE
      ↓
3. MODELAR DADOS E FLUXOS
      ↓
4. DEFINIR CONTRATO
      ↓
5. IMPLEMENTAR O MÍNIMO CORRETO
      ↓
6. TESTAR ISOLADAMENTE
      ↓
7. VALIDAR COM OS CONSUMIDORES
      ↓
8. MEDIR QUANDO HOUVER QUESTÃO DE DESEMPENHO
      ↓
9. REGISTRAR EVIDÊNCIA
      ↓
10. SUBIR PARA A PRÓXIMA RESPONSABILIDADE
```

O ciclo não é necessariamente linear. Quando uma etapa revelar que o modelo inferior está incorreto, o processo **retorna para baixo**, corrige a fundação e só então continua.

### 4.4.3 Entender Antes de Codificar

Antes de criar qualquer arquivo ou classe, determine:

- qual problema está sendo resolvido;
- qual responsabilidade pertence a este componente;
- quais responsabilidades não pertencem a ele;
- quem produz seus dados;
- quem consome seus resultados;
- quais invariantes precisam permanecer verdadeiras;
- quais dependências são externas;
- qual é o menor contrato necessário.

A pergunta central é:

> **"Qual é a responsabilidade real que nasceu neste ponto do sistema?"**

Não:

> **"Qual pasta ou padrão podemos criar agora?"**

### 4.4.4 Responsabilidade antes de Estrutura

A existência de uma pasta deve ser consequência de uma responsabilidade real.

Não criar antecipadamente componentes como:

```
Manager
ManagerFactory
Registry
Coordinator
Service
Provider
Handler
System
```

apenas porque parecem úteis em uma arquitetura grande.

Primeiro deve existir uma responsabilidade concreta que não caiba corretamente no componente atual.

Só então ocorre:

```
RESPONSABILIDADE NOVA
        ↓
NOVA FRONTEIRA
        ↓
NOVO CONTRATO
        ↓
NOVA IMPLEMENTAÇÃO
```

### 4.4.5 Fundação, Andares e Fatias Verticais

Projetos complexos podem ser compreendidos em duas dimensões simultâneas.

**Dimensão vertical:** a profundidade da fundação.

```
Fundação
  ↓
Domínio
  ↓
Orquestração
  ↓
Apresentação
  ↓
Integrações
```

**Dimensão horizontal:** uma funcionalidade atravessando várias fronteiras.

```
Interface
   ↓
Interação
   ↓
Contrato
   ↓
Bridge
   ↓
Núcleo
   ↓
Infraestrutura
```

Uma implementação saudável combina as duas:

1. construir a fundação necessária;
2. criar uma pequena fatia vertical funcional;
3. validar a integração;
4. retornar à fundação para consolidar o que a evidência revelou;
5. subir novamente.

Assim, o projeto evita tanto a **arquitetura teórica sem execução** quanto o **protótipo rápido que não possui base para crescer**.

### 4.4.6 Regra da Fatia Vertical Mínima

Quando uma nova capacidade atravessar várias caixas, não é necessário completar todas as possibilidades antes de validar a primeira.

Construa uma versão mínima que atravesse o fluxo real:

```
Entrada
  ↓
Interpretação
  ↓
Contrato
  ↓
Núcleo
  ↓
Resultado observável
```

Depois valide o caminho inteiro.

Uma primeira fatia funcional serve para testar se os contratos entre caixas realmente representam o problema.

### 4.4.7 Retorno Sistemático à Fundação

Depois de uma fatia vertical funcionar, reavalie as camadas inferiores.

Pergunte:

- a responsabilidade ficou realmente no lugar correto?
- algum contrato ficou grande demais?
- algum componente passou a conhecer detalhes que não deveria conhecer?
- algum dado está sendo convertido mais de uma vez?
- uma nova responsabilidade surgiu claramente?
- alguma abstração criada antes deixou de fazer sentido?

Esse retorno deliberado é parte do método.

```
FUNDAMENTO
   ↓
FATIA
   ↓
EVIDÊNCIA
   ↓
REFINAMENTO DA FUNDAÇÃO
   ↓
PRÓXIMA FATIA
```

### 4.4.8 Regra Benchmark → Evidência → Arquitetura

Questões de desempenho devem seguir uma disciplina própria:

```
HIPÓTESE
   ↓
BENCHMARK
   ↓
MEDIÇÃO
   ↓
EVIDÊNCIA
   ↓
IDENTIFICAÇÃO DO GARGALO
   ↓
MUDANÇA ARQUITETURAL
   ↓
NOVO BENCHMARK
```

Nunca transformar uma intuição de performance em arquitetura antes de medir.

A pergunta correta não é:

> "MDI seria mais rápido?"

mas:

> "Qual etapa está consumindo tempo, sob qual carga e em qual cenário medido?"

Somente depois da evidência uma técnica específica deve ganhar uma posição permanente na arquitetura.

### 4.4.9 Complexidade Adiada, mas Não Ignorada

A ARCcC distingue duas ações:

**Adiar implementação:**

```
"Ainda não existe responsabilidade suficiente para criar isso."
```

**Ignorar arquitetura:**

```
"Não precisamos pensar nisso porque só existe o caso simples."
```

A primeira é desejável.

A segunda é perigosa.

O projeto deve registrar **pontos de extensão naturais** para necessidades futuras sem implementar mecanismos vazios.

Exemplo:

```
Hoje:
Stroke
  ↓
Brush

Futuro possível:
Stroke
  ↓
Layer
  ↓
Spatial Organization
  ↓
Tile
  ↓
Batch
  ↓
GPU
```

Os componentes futuros não precisam existir hoje. O importante é que os componentes atuais não criem uma estrutura que impeça sua existência amanhã.

### 4.4.10 Portas de Validação

Uma camada só deve ser considerada pronta para sustentar a próxima quando passar pelas portas adequadas:

```
[GATE 1] RESPONSABILIDADE CLARA
    ↓
[GATE 2] CONTRATO DEFINIDO
    ↓
[GATE 3] TESTE ISOLADO
    ↓
[GATE 4] INTEGRAÇÃO VALIDADA
    ↓
[GATE 5] INVARIANTES PRESERVADAS
    ↓
[GATE 6] PERFORMANCE MEDIDA, SE RELEVANTE
    ↓
[GATE 7] DOCUMENTAÇÃO ATUALIZADA
```

Nem toda capacidade exige benchmark. Toda capacidade exige responsabilidade, contrato, testes e validação proporcional ao risco.

### 4.4.11 Definição de Pronto Arquitetural

Uma responsabilidade está pronta quando:

- existe uma caixa que possui claramente essa responsabilidade;
- seu contrato público é menor que sua implementação interna;
- consumidores não precisam conhecer sua implementação;
- suas invariantes são testáveis;
- existe pelo menos uma integração real quando aplicável;
- documentação e estrutura física correspondem ao código;
- não existe complexidade artificial criada para possibilidades ainda inexistentes.

### 4.4.12 Fluxo Universal ARCcC

O workflow completo pode ser resumido assim:

```
┌─────────────────────────────┐
│ 1. PROBLEMA / NECESSIDADE   │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 2. RESPONSABILIDADE         │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 3. MODELO                   │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 4. CONTRATO                 │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 5. IMPLEMENTAÇÃO MÍNIMA     │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 6. TESTES                   │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 7. FATIA VERTICAL REAL      │
└──────────────┬──────────────┘
               ↓
┌─────────────────────────────┐
│ 8. EVIDÊNCIA                │
└──────────────┬──────────────┘
               ↓
        ┌──────┴──────┐
        │ Fundação    │
        │ continua?   │
        └──────┬──────┘
          sim  │  não
               ↓
       [SUBIR UMA CAMADA]
               ↓
          repetir ciclo

Quando desempenho for relevante:

BENCHMARK → EVIDÊNCIA → DECISÃO ARQUITETURAL → NOVA MEDIÇÃO
```

### 4.4.13 Regra Mestra

> **Não implemente o segundo andar antes de a fundação sustentar o primeiro. Não espere construir o segundo andar para descobrir que ele existia.**

Em termos práticos:

> **Considere o futuro na arquitetura; implemente apenas a responsabilidade presente; valide cada camada antes de subir; volte à fundação quando a evidência revelar uma necessidade nova.**

Esse princípio é aplicável a qualquer domínio: engines, aplicações web, sistemas distribuídos, ferramentas gráficas, sistemas embarcados, pipelines de dados, aplicações científicas ou qualquer software cuja complexidade precise crescer sem perder controle arquitetural.

---

## 5. Exemplos de Implementação

### 5.1 Exemplo: E-commerce (Processamento de Pagamentos)

```
ecommerce/
├── fronteira/
│   ├── api/
│   │   ├── controllers/
│   │   └── validators/
│   └── orquestrador/
│       └── checkout_orchestrator
│
├── nucleo/
│   ├── pagamentos/
│   │   ├── publico/
│   │   │   ├── interfaces/
│   │   │   │   └── ProcessadorPagamento.ts
│   │   │   └── tipos/
│   │   │       └── Transacao.ts
│   │   │
│   │   ├── processadores/
│   │   │   ├── index
│   │   │   ├── cartao_credito/
│   │   │   │   ├── index
│   │   │   │   ├── adquirentes/
│   │   │   │   │   ├── index
│   │   │   │   │   ├── stone/
│   │   │   │   │   │   └── cliente.ts
│   │   │   │   │   └── cielo/
│   │   │   │   │       └── cliente.ts
│   │   │   │   └── validadores/
│   │   │   │       └── bandeira.ts
│   │   │   │
│   │   │   └── boleto/
│   │   │       ├── index
│   │   │       ├── gerador/
│   │   │       └── registrador/
│   │   │
│   │   └── transacoes/
│   │       ├── index
│   │       ├── autorizador/
│   │       ├── capturador/
│   │       └── cancelador/
│   │
│   ├── produtos/
│   │   ├── publico/
│   │   └── estoque/
│   │
│   └── clientes/
│       ├── publico/
│       └── cadastro/
│
├── infraestrutura/
│   ├── banco/
│   ├── filas/
│   └── cache/
│
└── util/
    ├── numeros/
    ├── datas/
    └── validadores/
```

### 5.2 Exemplo: Motor de Jogos (Rendering Pipeline)

```
game_engine/
├── fronteira/
│   ├── entrada/
│   │   ├── teclado/
│   │   └── mouse/
│   └── cena/
│       ├── index
│       └── gerenciador_cena/
│
├── nucleo/
│   ├── renderizacao/
│   │   ├── publico/
│   │   │   └── Renderizador.ts
│   │   │
│   │   ├── pipeline/
│   │   │   ├── index
│   │   │   ├── vertex/
│   │   │   │   ├── index
│   │   │   │   ├── shaders/
│   │   │   │   └── buffers/
│   │   │   │
│   │   │   ├── rasterizacao/
│   │   │   │   ├── index
│   │   │   │   ├── triangulos/
│   │   │   │   └── linhas/
│   │   │   │
│   │   │   └── fragmento/
│   │   │       ├── index
│   │   │       └── blend/
│   │   │
│   │   └── texturas/
│   │       ├── index
│   │       ├── carregador/
│   │       ├── cache/
│   │       └── filtros/
│   │
│   ├── fisica/
│   │   ├── colisoes/
│   │   └── dinamica/
│   │
│   └── audio/
│       ├── reprodutor/
│       └── mixagem/
│
└── infraestrutura/
    ├── graphics_api/
    │   ├── vulkan/
    │   └── opengl/
    └── audio_api/
        ├── openal/
        └── wasapi/
```

### 5.3 Exemplo: Aplicação Mobile (Health Tracker)

```
health_tracker/
├── fronteira/
│   ├── ui/
│   │   ├── telas/
│   │   │   ├── dashboard/
│   │   │   ├── atividades/
│   │   │   └── perfil/
│   │   └── componentes/
│   │       ├── graficos/
│   │       └── cartoes/
│   └── navegacao/
│
├── nucleo/
│   ├── atividades/
│   │   ├── publico/
│   │   ├── registro/
│   │   │   ├── index
│   │   │   ├── steps/
│   │   │   ├── corrida/
│   │   │   └── musculacao/
│   │   └── analytics/
│   │       ├── index
│   │       ├── calorias/
│   │       └── distancia/
│   │
│   ├── usuarios/
│   │   ├── perfil/
│   │   └── preferencias/
│   │
│   └── saude/
│       ├── sono/
│       ├── hidratacao/
│       └── alimentacao/
│
├── infraestrutura/
│   ├── sensores/
│   │   ├── acelerometro/
│   │   └── gps/
│   ├── armazenamento/
│   └── sincronizacao/
│
└── util/
    ├── conversores/
    └── formatadores/
```

---

## 6. Padrões de Comunicação

### 6.1 Comunicação entre Módulos

```
[Modulo A] ----(interface pública)----> [Modulo B]
     |                                       |
     |                                         |
     +----(evento/sinal)-------------------> [Orquestrador]
                                                  |
                                                  +----(callback)----> [Modulo C]
```

### 6.2 Padrões Suportados

| Padrão | Uso | Exemplo |
|--------|-----|---------|
| **Injeção de Dependência** | Fornecer implementações para interfaces | `new ProcessadorPagamento(clienteCartao, validador)` |
| **Pub/Sub com Eventos** | Comunicação desacoplada | `eventBus.emit('pagamento.aprovado', dados)` |
| **Mediator/Orquestrador** | Coordenação entre módulos | `CheckoutOrchestrator.processar(pedido)` |
| **Factory** | Criação de objetos complexos | `FabricaTransacao.criar(tipo, dados)` |
| **Strategy** | Algoritmos intercambiáveis | `ProcessadorStrategy.calcular(metodo)` |

### 6.3 Contratos Explicitos

**Exemplo de Contrato (Interface):**

```typescript
// nucleo/pagamentos/publico/interfaces/ProcessadorPagamento.ts
export interface ProcessadorPagamento {
    processar(dados: DadosPagamento): Promise<ResultadoTransacao>;
    cancelar(transacaoId: string): Promise<CancelamentoResultado>;
    consultarStatus(transacaoId: string): Promise<StatusTransacao>;
}
```

**Exemplo de Evento:**

```typescript
// fronteira/eventos/EventosPagamento.ts
export const EventosPagamento = {
    PAGAMENTO_INICIADO: 'pagamento.iniciado',
    PAGAMENTO_AUTORIZADO: 'pagamento.autorizado',
    PAGAMENTO_CAPTURADO: 'pagamento.capturado',
    PAGAMENTO_CANCELADO: 'pagamento.cancelado',
    PAGAMENTO_FALHOU: 'pagamento.falhou',
} as const;
```

---

## 7. Gatilhos de Decomposição

### 7.1 Gatilhos Automáticos

| Métrica | Limiar | Ação |
|---------|--------|------|
| Linhas de código | > 500 LOC | Dividir em submódulos |
| Responsabilidades | > 5 funções/métodos públicos | Extrair para submódulo |
| Dependências externas | > 3 imports de alto nível | Isolar em submódulo |
| Complexidade ciclomática | > 10 | Refatorar ou decompor |
| Tempo de compilação | > 5s por arquivo | Quebrar em partes menores |

### 7.2 Gatilhos Semânticos

| Sintoma | Interpretação | Ação |
|---------|---------------|------|
| "Este arquivo faz X e também Y" | Mistura de responsabilidades | Criar submódulo para Y |
| "Este módulo é usado de 5 formas diferentes" | Muitos casos de uso | Extrair submódulos por caso de uso |
| "Preciso alterar X para mudar Y" | Acoplamento inadequado | Criar interface e implementações separadas |
| "As alterações em X afetam Y" | Efeitos colaterais | Isolar X e Y em submódulos distintos |

### 7.3 Fluxo de Decisão de Decomposição

```
[Arquivo/Módulo Analisado]
        ↓
    [Complexidade > Limiar?]
        ↓                    ↓
     Sim                    Não
        ↓                    ↓
    [Criar nova pasta]   [Manter arquivo]
        ↓
    [Definir interface pública]
        ↓
    [Mover código para submódulos]
        ↓
    [Atualizar importações]
        ↓
    [Verificar contrato original mantido]
```

---

## 8. Benefícios e Trade-offs

### 8.1 Benefícios Críticos

| Benefício | Descrição | Impacto |
|-----------|-----------|---------|
| **Isolamento Total** | Módulos são independentes | +80% facilidade de manutenção |
| **Testabilidade** | Cada pasta pode ser testada em isolamento | +70% cobertura de testes |
| **Onboarding** | Novos devs entendem o sistema por pastas | -60% tempo de ramp-up |
| **Parallelização** | Equipes podem trabalhar em pastas diferentes | +90% eficiência de times |
| **Refatoração** | Mudanças internas não afetam outros módulos | -75% risco de regressão |
| **Escalabilidade** | Sistema cresce por adição de pastas | Escalabilidade infinita teórica |

### 8.2 Trade-offs e Desafios

| Desafio | Impacto | Mitigação |
|---------|---------|-----------|
| **Overhead de arquivos** | Muitas pastas e arquivos | Automatizar criação de estrutura |
| **Complexidade de navegação** | Hierarquia profunda | IDEs com boa navegação e docs |
| **Dificuldade de visão global** | Perda de contexto macro | Documentação arquitetural top-level |
| **Rigidez inicial** | Decisões precoces impactam estrutura | Refatoração contínua e iterativa |
| **Comunicação entre módulos** | Overhead de contratos | EventBus e injeção de dependência |

### 8.3 Comparativo com Outras Arquiteturas

| Característica | ARCcC | MVC | Clean Architecture | Microservices |
|----------------|-------|-----|-------------------|---------------|
| Isolamento físico | ⭐⭐⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐⭐ |
| Decomposição recursiva | ⭐⭐⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐ |
| Facilidade de teste | ⭐⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐ | ⭐⭐⭐ |
| Onboarding | ⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐ | ⭐⭐ |
| Overhead inicial | ⭐⭐ | ⭐⭐⭐⭐⭐ | ⭐⭐⭐ | ⭐⭐ |
| Escalabilidade | ⭐⭐⭐⭐⭐ | ⭐⭐ | ⭐⭐⭐ | ⭐⭐⭐⭐⭐ |

---

## 9. Guia de Transição para ARCcC

### 9.1 Estratégia de Migração de Projetos Existentes

```
Fase 0: Análise
├── Mapear arquivos por responsabilidade
├── Identificar módulos naturais
└── Listar dependências cruzadas

Fase 1: Estrutura Base
├── Criar pastas principais (fronteira, nucleo, infra)
├── Definir pontos de entrada (index)
└── Mover arquivos sem alterar lógica

Fase 2: Interface e Contratos
├── Extrair interfaces públicas
├── Criar arquivos de tipos compartilhados
└── Refatorar para usar interfaces

Fase 3: Isolamento e Decomposição
├── Identificar submódulos dentro de cada módulo
├── Criar subpastas
└── Mover código para submódulos

Fase 4: Eliminação de Acoplamento
├── Remover importações diretas entre módulos
├── Substituir por injeção de dependência
└── Implementar EventBus para comunicação

Fase 5: Otimização e Ajustes
├── Refinar interfaces
├── Ajustar estrutura conforme necessidade
└── Documentar arquitetura
```

### 9.2 Passo a Passo para Novo Projeto

1. **Crie a estrutura base:**
   ```bash
   mkdir -p {fronteira,nucleo,infraestrutura,util}
   ```

2. **Defina o primeiro módulo de negócio:**
   ```bash
   mkdir -p nucleo/modulo_A/{publico,privado}
   ```

3. **Crie o ponto de entrada:**
   ```bash
   touch nucleo/modulo_A/index.ts
   ```

4. **Implemente a interface pública:**
   ```bash
   touch nucleo/modulo_A/publico/interfaces/IServicoA.ts
   ```

5. **Implemente a lógica privada:**
   ```bash
   touch nucleo/modulo_A/privado/core/ServicoA.ts
   ```

6. **Conecte tudo via injeção de dependência**

7. **Teste o isolamento** (Teste da Caixa Preta)

8. **Repita para os próximos módulos**

### 9.3 Check-list de Conformidade ARCcC

- [ ] Cada pasta tem um `index` como ponto de entrada
- [ ] Nenhum arquivo importa diretamente de pastas irmãs
- [ ] Toda comunicação pública é via interface/contrato
- [ ] Implementações internas não são exportadas
- [ ] Cada pasta pode ser testada em isolamento
- [ ] Sem dependências circulares entre pastas
- [ ] Arquivos com > 500 LOC foram decompostos
- [ ] Pastas têm documentação (README.md)
- [ ] A estrutura segue o padrão hierárquico definido
- [ ] O sistema compila sem warnings de acoplamento

---

## 10. Ferramentas e Automatização

### 10.1 Scripts Recomendados

```bash
# Script para criar novo módulo
./scripts/criar_modulo.sh modulo_Novo

# Script para analisar estrutura
./scripts/analisar_estrutura.sh

# Script para validar conformidade
./scripts/validar_arccc.sh

# Script para gerar documentação
./scripts/gerar_docs_estrutura.sh
```

### 10.2 Integração com IDEs

- **VSCode**: Usar `.vscode/workspace.code-workspace` para organização de pastas
- **IntelliJ**: Configurar módulos como "packages" no projeto
- **Sublime**: Usar "Project Folders" para navegação hierárquica

### 10.3 CI/CD para Conformidade

```yaml
# .github/workflows/arccc_check.yml
name: ARCcC Compliance Check
on: [push]
jobs:
  check-architecture:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v2
      - name: Check for circular dependencies
        run: ./scripts/check_circular.sh
      - name: Verify isolated imports
        run: ./scripts/check_imports.sh
      - name: Check folder structure
        run: ./scripts/check_structure.sh
```

---

## 11. Estudos de Caso e Aplicações

### 11.1 Caso: Startup Fintech com 50+ Desenvolvedores

**Desafio:** Sistema monolítico com forte acoplamento entre módulos de pagamento, risco e cadastro.

**Solução ARCcC:**
- Pagamentos → submódulos por tipo de pagamento (cartão, boleto, pix)
- Risco → submódulos por análise (manual, automática, machine learning)
- Cadastro → submódulos por categoria de cliente (PF, PJ, internacional)

**Resultados:**
- Equipes independentes por módulo
- Deploy contínuo por submódulo
- Redução de 70% em bugs de regressão
- Onboarding de novos devs em 3 semanas (vs 3 meses anterior)

### 11.2 Caso: Engine de Jogos Indie

**Desafio:** Engine complexa com rendering, física, IA e áudio interligados.

**Solução ARCcC:**
- Cada sistema → módulo principal
- Submódulos por sub-sistemas específicos
- Comunicação via EventBus para reduzir acoplamento

**Resultados:**
- Possibilidade de trocar implementação de rendering (OpenGL → Vulkan)
- Testes de unidade isolados por submódulo
- Performance otimizada por submódulo específico

### 11.3 Caso: SaaS de Health Tech

**Desafio:** Sistema com múltiplos clientes e integrações complexas.

**Solução ARCcC:**
- Módulo de integrações com submódulos por parceiro
- Módulo de dados com submódulos por tipo de dado
- Submódulo de compliance com sub-submódulos por regulamentação

**Resultados:**
- Novas integrações implementadas em 2 dias (vs 2 semanas)
- Manutenção simplificada por isolamento
- Compliances diferentes coexistindo sem conflitos

---

## 12. Conclusão e Visão Final

A **ARCcC** representa uma abordagem universal e pragmaticamente orientada para arquitetura de software que coloca a **decomposição física** como ferramenta primária de gestão de complexidade.

Sua força reside em:
1. **Universalidade** - aplica-se a qualquer linguagem/framework
2. **Simplicidade** - baseada em pastas e contratos, não em padrões complexos
3. **Escalabilidade** - cresce organicamente com a complexidade do projeto
4. **Testabilidade** - isolamento natural que facilita testes
5. **Manutenibilidade** - mudanças locais não afetam o todo

A metodologia nos lembra que, no final das contas, software é sobre **organização e abstração** - e a melhor forma de organizar é através do isolamento físico e hierárquico, respeitando o princípio fundamental de que **cada coisa deve estar em seu lugar correto, e cada lugar deve conter apenas uma coisa**.

---

## 13. Referências e Leituras Adicionais

### 13.1 Princípios Relacionados

- **Single Responsibility Principle** (SRP) - Aplicado a nível de pasta
- **Dependency Inversion Principle** (DIP) - Através de contratos
- **Interface Segregation Principle** (ISP) - Interfaces minimalistas por módulo
- **Liskov Substitution Principle** (LSP) - Substituição via contratos
- **Open/Closed Principle** - Módulos fechados para modificação, abertos para extensão

### 13.2 Padrões Complementares

- **Event-Driven Architecture** - Comunicação via eventos
- **Dependency Injection** - Gerenciamento de dependências
- **Factory Pattern** - Criação de objetos complexos
- **Strategy Pattern** - Algoritmos intercambiáveis
- **Mediator Pattern** - Orquestração de comunicação

### 13.3 Ferramentas Recomendadas

- **Linters**: ESLint, Pylint, Checkstyle
- **Analisadores de Dependência**: Madge, Jdepend, NDepend
- **Gerenciadores de Módulo**: npm, yarn, pip, maven
- **Documentadores**: Docusaurus, MkDocs, Sphinx

---

## 14. Diretrizes Obrigatórias para Geração de Código por IA

> **Contexto:** Como grande parte (ou a totalidade) do código escrito sob esta arquitetura é produzido por agentes de IA, esta seção define **comandos obrigatórios e não-negociáveis** que qualquer IA (assistente de código, agente autônomo, LLM integrado ao IDE, etc.) deve seguir ao criar, renomear ou modificar qualquer artefato dentro de um projeto ARCcC. Estas diretrizes têm prioridade sobre preferências de estilo pessoais e devem ser tratadas como regras de compliance, não sugestões.

### 14.1 Regra de Ouro do Idioma

> **TODO código-fonte é escrito em inglês. Sem exceções.**

Isso inclui, obrigatoriamente:

- Nomes de **pastas/diretórios**
- Nomes de **arquivos**
- Nomes de **classes, interfaces, tipos e enums**
- Nomes de **funções, métodos e variáveis**
- Nomes de **constantes**
- Nomes de **branches, commits e tags** de controle de versão
- Chaves de **objetos, DTOs, schemas e payloads** de API
- Nomes de **eventos, tópicos de fila e rotas de endpoint**

O **português (ou qualquer outro idioma natural) é permitido apenas em:**

- Comentários voltados a humanos (quando o time preferir)
- Texto de documentação (`README.md`, `manifest.json` → campo `description`)
- Mensagens de erro/log destinadas ao usuário final (nunca no nome da exceção/classe)
- Conteúdo de dados (ex: valor de um campo `nome_produto` — mas o campo em si deve se chamar `productName`)

**Justificativa:** Times distribuídos, bibliotecas open-source, modelos de IA e ferramentas de análise estática assumem inglês como padrão. Nomes em português quebram convenções de tooling (linters, geradores de docs, autocompletar) e dificultam colaboração internacional.

### 14.2 Glossário de Tradução Conceito → Código

Este documento descreve a arquitetura em português (`fronteira`, `nucleo`, `modulo`, etc.) por clareza didática. **Ao implementar de fato**, a IA deve traduzir esses termos conceituais para os equivalentes em inglês abaixo. Este glossário é a fonte única de verdade para essa tradução — a IA não deve inventar sinônimos alternativos, para manter consistência entre projetos.

| Termo Conceitual (PT-BR, usado neste documento) | Termo Obrigatório no Código (EN) |
|---|---|
| `fronteira` | `boundary` |
| `publica` (dentro de fronteira) | `public-api` |
| `orquestrador` | `orchestrator` |
| `dispatcher` | `dispatcher` |
| `contratos` | `contracts` |
| `nucleo` | `core` |
| `modulo` | `module` |
| `sub_modulo` | `submodule` |
| `sub_sub_modulo` | `subsubmodule` |
| `publico` (dentro de módulo) | `public` |
| `privado` | `private` |
| `interfaces` | `interfaces` |
| `tipos` | `types` |
| `servicos` | `services` |
| `validadores` | `validators` |
| `transformadores` | `transformers` |
| `instrumentos` | `instruments` |
| `fabricas` | `factories` |
| `infraestrutura` | `infrastructure` |
| `persistencia` | `persistence` |
| `comunicacao` | `communication` |
| `logging` | `logging` |
| `monitoramento` | `monitoring` |
| `util` | `utils` |
| `helpers` | `helpers` |
| `constantes` | `constants` |
| `formatadores` | `formatters` |
| `testes` | `tests` |
| `index` (ponto de entrada) | `index` |
| `manifest.json` | `manifest.json` |
| `interface`/`ui` (pilar de UI) | `ui` |
| `ponte` (pilar de interoperabilidade) | `bridge` |
| `nucleo_nativo`/`motor` (pilar de núcleo nativo) | `engine` (ou `core-native`) |
| `vinculos`/`amarracoes` (bindings) | `bindings` |
| `esquema_compartilhado` | `shared-schema` |
| `mcp_visao_pratica` | `mcp-practical-vision/` |
| `telemetria_benchmarking` | `telemetry-benchmarking/` |

#### Glossário de Termos Obrigatórios na Raiz (Extensão da Seção 14.2)

| Termo Conceitual (PT-BR) | Termo Obrigatório no Código e Diretório (EN) | Responsabilidade Principal |
|---|---|---|
| `motor_nativo` | `engine/` | Lógica de domínio pesada, processamento gráfico, estruturas de dados de alta performance. |
| `interface` | `ui/` | Camada de apresentação, widgets, views e captura primária de periféricos. |
| `ponte` | `bridge/` | Interoperabilidade, marshalling de tipos, serialização e contratos de comunicação. |
| `mcp_visao_pratica` | `mcp-practical-vision/` | Servidor MCP local acoplado ao repositório. O braço executor da IA. |
| `telemetria_benchmarking` | `telemetry-benchmarking/` | O Juiz. Consolidador de logs, baselines, testes de regressão e painéis. |

> **Regra prática:** ao ler qualquer exemplo de estrutura de pastas neste documento (Seções 3 e 5), a IA deve mapear cada termo em português para seu equivalente em inglês desta tabela antes de criar o diretório real no projeto. Novos termos que não constam na tabela devem seguir o mesmo espírito de tradução literal e objetiva, e devem ser adicionados a este glossário assim que criados, para evitar divergência entre módulos.

### 14.3 Convenções de Nomenclatura por Tipo de Artefato

| Artefato | Convenção | Exemplo Correto | Exemplo Incorreto |
|---|---|---|---|
| Pasta/diretório | `kebab-case` | `payment-processor/` | `ProcessadorPagamento/`, `processador_pagamento/` |
| Arquivo de classe | `PascalCase` (mesmo nome da classe) | `PaymentProcessor.ts` | `payment_processor.ts`, `processadorPagamento.ts` |
| Classe / Interface / Type / Enum | `PascalCase` | `class PaymentProcessor`, `interface PaymentGateway` | `class processadorPagamento` |
| Função / Método / Variável | `camelCase` | `calculateTotalAmount()`, `userEmail` | `calcular_total()`, `email_usuario` |
| Constante imutável | `UPPER_SNAKE_CASE` | `MAX_RETRY_ATTEMPTS` | `maxRetryAttempts` (para valor fixo global) |
| Arquivo utilitário/função solta | `kebab-case` ou `camelCase` (conforme convenção da linguagem) | `format-currency.ts` | `FormataMoeda.ts` |
| Evento / Tópico de fila | `dot.case` em inglês | `payment.approved` | `pagamento.aprovado` |
| Rota de API | `kebab-case` em inglês | `/api/payment-methods` | `/api/metodos-pagamento` |
| Branch Git | `kebab-case` com prefixo semântico | `feat/payment-retry-logic` | `feature/logica-retentativa-pagamento` |
| Variável de ambiente | `UPPER_SNAKE_CASE` | `DATABASE_CONNECTION_URL` | `URL_CONEXAO_BANCO` |

Cada linguagem mantém sua convenção nativa (ex: Python usa `snake_case` para funções/variáveis em vez de `camelCase`), mas o **idioma continua sendo sempre inglês**, independentemente da convenção de caixa (case) adotada.

### 14.4 Bloco de Instrução Padrão para Prompts de IA

Ao instruir um agente de IA (via system prompt, `.cursorrules`, `CLAUDE.md`, arquivo de configuração de agente, etc.) para trabalhar em um projeto ARCcC, recomenda-se incluir literalmente o bloco abaixo:

```
REGRAS OBRIGATÓRIAS DE NOMENCLATURA (ARCcC):

1. Todo código deve ser escrito em INGLÊS: nomes de pastas, arquivos,
   classes, funções, variáveis, constantes, eventos, rotas e branches.
2. Comentários e documentação podem ser em português, mas o código
   em si (identificadores) nunca deve conter palavras em português.
3. Use o glossário de tradução da Seção 14.2 do documento ARCcC
   para converter termos arquiteturais (ex: "nucleo" -> "core",
   "fronteira" -> "boundary") antes de criar qualquer pasta ou arquivo.
4. Siga as convenções de case da Seção 14.3 (PascalCase para classes,
   camelCase para funções/variáveis, kebab-case para pastas, etc.)
5. Nunca traduza literalmente ao pé da letra de forma estranha
   (ex: NÃO usar "PaymentProcesor" tentando imitar "Processador"
   incorretamente) — use o termo correto e idiomático em inglês
   que um desenvolvedor nativo usaria.
6. Antes de criar uma nova pasta ou módulo, verifique se já existe
   um termo equivalente no glossário. Se não existir, escolha um
   nome em inglês claro e adicione-o ao glossário do documento.
7. Nunca misture idiomas dentro do mesmo identificador
   (ex: NÃO usar "getPagamentoStatus", usar "getPaymentStatus").
```

### 14.5 Checklist de Validação de Nomenclatura (antes de commitar)

- [ ] Nenhuma pasta ou arquivo criado contém palavras em português
- [ ] Nenhuma classe, função, método ou variável contém palavras em português
- [ ] Termos arquiteturais foram traduzidos conforme o Glossário (Seção 14.2)
- [ ] Convenção de case (PascalCase/camelCase/kebab-case/UPPER_SNAKE_CASE) respeitada por tipo de artefato
- [ ] Nenhum identificador mistura português e inglês na mesma palavra/expressão
- [ ] Nomes de eventos e rotas de API estão em inglês e em `dot.case`/`kebab-case`
- [ ] Comentários em português (se existirem) não vazam para nomes de exceções, logs estruturados ou chaves de payload
- [ ] Novos termos sem equivalente prévio foram adicionados ao glossário da Seção 14.2

---

## 15. Arquitetura Multi-Linguagem: Pilares e Ponte

### 15.1 O Problema: Quando um Projeto Usa Mais de uma Linguagem/Runtime

Todas as seções anteriores assumem, implicitamente, um projeto de **linguagem única** (ex: só TypeScript, só Python, só Rust). Isso cobre a maioria dos casos, mas existem projetos onde duas ou mais linguagens/runtimes coexistem e precisam se comunicar — o exemplo canônico deste documento é uma aplicação com **UI em PySide6 (Python)** e **motor de renderização em Rust + wgpu**.

Nesses casos, aplicar a hierarquia da Seção 3 diretamente na raiz do projeto **não funciona**, porque `nucleo/`, `infraestrutura/`, etc. passariam a misturar arquivos Python e Rust dentro das mesmas pastas, quebrando o Pilar 2.1 (Isolamento Absoluto por Jurisdição) — a jurisdição, neste caso, não é só "domínio de negócio", é também "linguagem/runtime".

### 15.2 A Solução Ampliada: Divisão em 5 Grandes Pilares de Raiz

Quando um projeto envolve desenvolvimento assistido por agentes autônomos de IA e requisitos de alta performance, a primeira camada de decomposição física na raiz do projeto (Nível 0) deve ser dividida em **5 Grandes Pilares**. Lógica de negócio especulativa ou ferramentas soltas são terminantemente proibidas na raiz.

```
┌──────────────┐      ┌──────────────┐      ┌──────────────┐
│   1. ENGINE  │◄────►│   3. BRIDGE  │◄────►│    2. UI     │
│ (Rust / C++) │      │ (Contratos)  │      │   (Python)   │
└──────▲───────┘      └──────▲───────┘      └──────▲───────┘
       │                     │                     │
       └──────────────┬──────┴─────────────────────┘
                      │ (Captura e Medição)
                      ▼
┌────────────────────────────────────┐      ┌────────────────────────────────────┐
│      4. MCP-PRACTICAL-VISION       │◄────►│     5. TELEMETRY-BENCHMARKING      │
│  (Orquestrador / O Braço da IA)    │      │  (O Juiz / Laboratório de Dados)   │
└────────────────────────────────────┘      └────────────────────────────────────┘
```

| Pilar de Raiz | Papel Conceitual | Linguagem / Stack Típica | Responsabilidade Primária |
|---|---|---|---|
| **1. `engine/`** | Motor de Alta Performance | Rust, C++, C, Zig | Lógica de domínio pesada, processamento gráfico, física, estruturas de dados de alta performance, renderização e acesso a hardware. |
| **2. `ui/`** | Interface de Usuário | Python (PySide6), TypeScript/Web, Swift, Kotlin | Camada de apresentação, widgets, views, estado de tela e captura primária de periféricos. |
| **3. `bridge/`** | Ponte de Interoperabilidade | FFI, PyO3, C-ABI, Protobuf, Shared Contracts | Marshalling de tipos, serialização, binds nativos e contratos formais entre UI e Engine. |
| **4. `mcp-practical-vision/`** | Braço Executor da IA | TypeScript/Node.js, Python (FastMCP), Rust | Servidor MCP local acoplado ao repositório. Orquestrador agnóstico que descobre e executa simulações práticas sem conhecer lógica de domínio. |
| **5. `telemetry-benchmarking/`** | O Juiz e Laboratório de Evidências | JSON, Python, Rust, TS (Suítes de Benchmark) | Consolidador soberano de baselines imutáveis, métricas físicas de execução, testes de regressão de performance e relatórios de diff. |

> **Regra fundamental dos 5 Pilares:** cada pilar é uma **jurisdição soberana de nível 0**. Nenhum pilar importa diretamente o código-fonte de outro pilar. A comunicação funcional entre `ui/` e `engine/` passa obrigatoriamente pela `bridge/`. As ações do agente de IA sobre os componentes são acionadas através do `mcp-practical-vision/`, e todas as evidências geradas são obrigatoriamente julgadas e homologadas pelo `telemetry-benchmarking/`. Em projetos legados ou de escopo estritamente simples sem agentes autônomos, o trio clássico (`ui/`, `bridge/`, `engine/`) atua como subconjunto mínimo, mas qualquer projeto sob a governança autônoma ARCcC v1.3.0 exige a topologia completa de 5 Pilares.

### 15.3 O ARCcC é Aplicado Dentro de Cada Pilar, de Forma Independente

Este é o ponto central: **a estrutura completa das Seções 2, 3 e 4 (boundary, core, infrastructure, utils, módulos, submódulos, regras de ouro, etc.) é replicada integralmente dentro de cada pilar**, como se cada pilar fosse, ele mesmo, um projeto ARCcC autocontido.

```
projeto-root/
│
├── ui/                              # PILAR 1 — runtime de apresentação Python/Tkinter
│   ├── boundary/
│   │   ├── public-api/
│   │   └── orchestrator/
│   ├── core/
│   │   ├── screens/
│   │   │   ├── dashboard/
│   │   │   └── settings/
│   │   └── widgets/
│   ├── infrastructure/
│   │   └── bridge-client/          # cliente que fala com a bridge (único ponto de saída)
│   └── utils/
│
├── bridge/                          # PILAR 2 — código de interoperabilidade
│   ├── boundary/
│   │   └── contracts/              # contratos/IDL compartilhados (ex: .pyi, .proto, cbindgen headers)
│   ├── core/
│   │   ├── serialization/          # conversão de tipos entre runtimes
│   │   └── bindings/               # PyO3 bindings, FFI exports, etc.
│   └── infrastructure/
│       └── error-mapping/          # tradução de erros nativos <-> erros Python
│
└── engine/                          # PILAR 3 — apenas Rust aqui dentro
    ├── boundary/
    │   └── public-api/             # o que o engine expõe para a bridge consumir
    ├── core/
    │   ├── rendering/
    │   │   ├── pipeline/
    │   │   └── shaders/
    │   ├── physics/
    │   └── scene/
    ├── infrastructure/
    │   └── wgpu-adapter/
    └── utils/
```

Observe que dentro de `ui/`, `bridge/` e `engine/` a nomenclatura segue exatamente o glossário e as convenções já definidas nas Seções 3, 4 e 14 (`boundary`, `core`, `infrastructure`, `utils`, regras de isolamento, ponto único de entrada, etc.) — **nada muda na metodologia em si**, apenas o nível em que ela começa a ser aplicada (dentro do pilar, não na raiz do projeto).

### 15.4 Regras Específicas para Projetos Multi-Pilar

| # | Regra | Descrição |
|---|-------|-----------|
| 1 | **Raiz reservada aos pilares** | A raiz do projeto contém *apenas* as pastas de pilar (`ui/`, `bridge/`, `engine/` ou equivalentes) mais arquivos de build/orquestração do monorepo (ex: `Cargo.toml`, `pyproject.toml`, `Makefile`). Nenhuma lógica de negócio vive na raiz. |
| 2 | **Comunicação exclusiva via Bridge** | `ui/` nunca importa símbolos de `engine/` diretamente (nem via FFI bruto). Toda chamada passa pelo cliente exposto em `ui/infrastructure/bridge-client/`, que fala com `bridge/`. |
| 3 | **Contrato único e versionado** | `bridge/boundary/contracts/` é a fonte única de verdade do "formato de conversa" entre os dois lados. Mudanças aqui exigem atualização coordenada de `ui/` e `engine/`. |
| 4 | **A Bridge não tem lógica de negócio** | A `bridge/` só serializa, converte tipos, mapeia erros e expõe bindings. Regras de negócio pesadas ficam no `engine/`; regras de apresentação ficam na `ui/`. |
| 5 | **Cada pilar pode ter seu próprio ciclo de release** | Como são jurisdições isoladas, `engine/` pode ser versionado, testado e até publicado (ex: como crate/lib nativa) independentemente de `ui/`. |
| 6 | **Testes de contrato na Bridge** | `bridge/` deve conter testes que validam que o formato de dados trafegado entre os dois lados permanece estável (contract testing), evitando que uma mudança silenciosa em um pilar quebre o outro. |

### 15.5 Generalização: N Pilares

O modelo de 3 pilares (UI → Bridge → Engine) é o caso mais comum, mas a mesma lógica se generaliza para **N pilares** sempre que houver mais de um runtime/linguagem no projeto. Exemplos:

- **UI (Web/TS) → Bridge (gRPC) → Backend (Go) → Bridge 2 (FFI) → Módulo Nativo (Rust)** — 4 pilares, com uma bridge entre cada par de runtimes adjacentes.
- **Mobile (Kotlin) → Bridge (JNI) → Core Compartilhado (Rust) → Bridge (WASM bindgen) → Web (TS)** — núcleo compartilhado servindo duas UIs diferentes, cada uma com sua própria bridge.

A regra permanece a mesma independentemente do número de pilares: **cada pilar aplica o ARCcC internamente, de forma isolada, e toda travessia de fronteira de linguagem/runtime passa por uma pasta `bridge/` dedicada e explícita.**

### 15.6 Checklist de Conformidade Multi-Pilar

- [ ] A raiz do projeto contém apenas pastas de pilar + arquivos de build/monorepo
- [ ] Cada pilar tem sua própria estrutura ARCcC completa (`boundary/`, `core/`, `infrastructure/`, `utils/`)
- [ ] Nenhum arquivo de um pilar importa/linka código-fonte de outro pilar diretamente
- [ ] Existe uma pasta `bridge/` explícita para cada par de runtimes que se comunicam
- [ ] `bridge/` contém apenas serialização, bindings e mapeamento de erros — nunca lógica de negócio
- [ ] O contrato de comunicação está centralizado em `bridge/boundary/contracts/` e é versionado
- [ ] Existem testes de contrato validando a estabilidade do formato de dados entre pilares
- [ ] Nomenclatura de todos os pilares segue as regras de idioma e case da Seção 14

---

## 16. ARCcC em Projetos Existentes: Reconstrução Limpa sem Legado

### 16.1 O Problema: Brownfield Não É Greenfield

As seções anteriores descrevem como construir um sistema novo. A maioria dos projetos reais, porém, já existe: tem usuários, comportamento acumulado, atalhos, código morto, estado duplicado, documentação desatualizada e uma arquitetura que nunca foi desenhada — apenas cresceu.

Nesses projetos, a pergunta não é "qual estrutura aplicar?", mas:

> Como chegar à estrutura correta sem manter o legado como parte permanente da solução?

A resposta ingênua é embrulhar o código antigo em uma fachada, criar aliases, manter dois caminhos e prometer limpeza futura. Isso não é transição: é criar uma segunda arquitetura para proteger a primeira. O sistema passa a ter duas fontes de verdade, dois caminhos de execução e nenhuma fronteira confiável.

### 16.2 Princípio Central

> **Reconstrua a fronteira, não embrulhe o legado.**

O objetivo de um retrofit ARCcC não é "fazer o código antigo caber na nova árvore". É identificar a fronteira correta, provar o comportamento atual, construir a nova jurisdição, validar paridade e **deletar o caminho antigo**.

Em termos práticos:

1. O legado é evidência, não fundação.
2. O código antigo pode ser lido, medido e usado como referência de comportamento.
3. O código antigo não é importado, reexportado, embrulhado ou mantido como fallback depois do cutover.
4. A nova arquitetura nasce com contrato e teste; a antiga morre com evidência e remoção.

### 16.3 Regras de Ouro do Retrofit

| # | Regra | Consequência |
|---|---|---|
| 1 | **Inventário antes de edição** | Nenhuma refatoração começa sem mapa de arquivos, responsabilidades, estado e dívida |
| 2 | **Evidência antes de cutover** | Golden, benchmark e testes provam o comportamento que será preservado |
| 3 | **Fronteira antes de camada** | Primeiro definir jurisdições e direção de dependência; depois criar pastas |
| 4 | **Uma fonte de verdade por estado** | Estado duplicado é dívida P0, não detalhe de implementação |
| 5 | **Nenhum alias, shim ou caminho `old/new`** | O sistema tem uma arquitetura por vez; compatibilidade falsa é proibida |
| 6 | **Nenhuma abstração sem substituição real ou teste de fronteira** | Interface com uma implementação e sem substituto é cerimônia |
| 7 | **Nenhum plugin antes do host e dos contratos** | Pluginizar um god object apenas distribui o god object |
| 8 | **Nenhum handle de infraestrutura no contrato** | `wgpu`, `pyo3`, filesystem e widgets não vazam para a API pública |
| 9 | **Remoção no mesmo milestone do cutover** | "Limpar depois" não é plano; é dívida sem dono |
| 10 | **Toda dívida tem ID, prioridade, dono, alvo e critério de saída** | O Registro de Dívida Legada é parte do produto, não um wiki opcional |
| 11 | **Segurança proporcional ao risco** | Conteúdo não é código; plugin nativo exige isolamento e confiança próprios |
| 12 | **Documento tem autoridade explícita** | ADR decide, baseline mede, inventário descreve, dívida prioriza; nenhum doc serve para tudo |

### 16.4 Workflow de Reconstrução

#### Fase 0 — Congelar evidência

Antes de tocar na arquitetura:

- construir e executar o sistema atual;
- capturar golden images de comportamento crítico;
- medir o caminho quente (CPU, GPU, submits, cópias, memória);
- inventariar arquivos, responsabilidades, estado duplicado e código morto;
- abrir o Registro de Dívida Legada;
- registrar decisões e restrições em ADRs.

**Saída:** baseline reproduzível + inventário + dívida + ADRs.
**Gate:** outra pessoa consegue reproduzir o baseline sem conhecimento tribal.

#### Fase 1 — Mapear fronteiras

Identificar:

- pilares de runtime (UI, bridge, engine);
- pontos de entrada e saída;
- donos reais de estado;
- dependências permitidas e proibidas;
- hotspots e god objects;
- o que é comportamento e o que é acidente de implementação.

**Saída:** mapa de jurisdições e grafo de dependências.
**Gate:** toda fronteira tem dono, contrato e direção; nenhuma pasta é "diversos".

#### Fase 2 — Classificar o legado

Classificar cada grupo de arquivos com um dos destinos:

| Classificação | Critério | Evidência obrigatória |
|---|---|---|
| **Keep** | Responsabilidade correta, comportamento testado, sem dependência de legado | teste ou golden que cobre o comportamento |
| **Move** | Mesma responsabilidade, jurisdição nova, comportamento inalterado | teste antes e depois; diff de comportamento zero |
| **Rewrite** | Responsabilidade correta, implementação viola fronteira, performance ou contrato | contrato-alvo + golden de paridade |
| **Extract** | Lógica reutilizável enterrada em um god object ou módulo maior | contrato + testes + consumidores reais |
| **Delete** | Código morto, duplicado, falso ou sem consumidor | busca de consumidores + decisão registrada |
| **Defer** | Fora do escopo deste ciclo, mas com valor futuro | ADR + dono + gatilho de retorno |

**Regra:** `Defer` não é `Delete`; `Keep` não é permanente sem teste; `Rewrite` não é permissão para big bang.

#### Fase 3 — Desenhar a árvore-alvo

Desenhar a árvore antes de mover arquivos:

- pilares e subjurisdições;
- contratos puros;
- API pública;
- infraestrutura;
- testes por jurisdição;
- pontos de extensão.

**Saída:** árvore-alvo + mapa de migração arquivo → destino.
**Gate:** nenhuma pasta nova existe sem contrato, dono e teste associado.

#### Fase 4 — Fatia vertical

Construir **um fluxo completo** na nova arquitetura, não todas as camadas vazias:

- UI → bridge → engine → GPU → resultado observável;
- com testes de contrato e integração;
- com golden parity;
- com erros tipados;
- sem importar o caminho antigo.

**Saída:** fatia funcional ponta a ponta.
**Gate:** a fatia não depende do legado para funcionar.

#### Fase 5 — Paridade e evidência

Comparar comportamento, não apenas compilação:

- golden de pixels/saída;
- benchmark antes/depois;
- semântica de erro;
- ciclo de vida de estado;
- performance dentro do orçamento;
- acessibilidade e regressão de UI, quando aplicável.

**Saída:** relatório de paridade com hashes e medições.
**Gate:** divergência conhecida é decidida em ADR; divergência desconhecida bloqueia o cutover.

#### Fase 6 — Cutover e remoção

- Trocar o ponto de entrada para o novo caminho.
- Remover o caminho antigo no mesmo milestone.
- Deletar aliases, flags, arquivos mortos e dependências órfãs.
- Atualizar inventário, dívida, docs e testes.
- Rodar busca por caminhos antigos e imports proibidos.

**Saída:** uma única arquitetura ativa.
**Gate:** nenhum caminho antigo alcançável; nenhum P0 aberto.

#### Fase 7 — Pluginização

Somente depois da fronteira estabilizada:

- contratos de extensão com versão;
- host dono de GPU e estado;
- manifesto, dependências, conflitos e integridade;
- lifecycle transacional;
- painel CRUD e safe mode;
- confiança proporcional ao tipo de plugin.

**Saída:** host + contratos + UI de gestão.
**Gate:** plugins não recebem handles de infraestrutura; falha de plugin não corrompe o núcleo.

#### Fase 8 — Governança contínua

- conformance matrix com evidência;
- revisão de dívida por milestone;
- ADRs para decisões irreversíveis;
- CI com testes, golden e orçamento de performance;
- documentação com autoridade explícita.

**Saída:** projeto auditável.
**Gate:** nenhuma afirmação "pronto" sem link para evidência.

### 16.5 Anti-Padrões de Retrofit

| Anti-padrão | Por que falha | Correção |
|---|---|---|
| **Fachada sobre god object** | A fachada esconde o acoplamento; o god object continua dono do estado | Extrair responsabilidades e provar contratos antes da fachada |
| **Alias/shim de compatibilidade** | Cria duas arquiteturas e impede saber qual está ativa | Cutover com remoção no mesmo milestone |
| **Flag `use_legacy` permanente** | Vira dívida invisível e dobra a matriz de testes | Flag temporária com data e remoção obrigatória; preferir cutover |
| **Testes depois do cutover** | Não há como provar paridade | Golden e testes antes da troca |
| **Pluginizar antes da fronteira** | Distribui o god object em vários plugins | Fronteira primeiro; host depois |
| **Contrato com tipos de infraestrutura** | Acopla domínio a GPU/FFI e mata testabilidade | Contratos puros + adaptadores |
| **UI como fonte de verdade** | Estado duplicado e corrida de eventos | Engine dono; UI view model |
| **Big bang rewrite** | Diff grande, regressão indefinida | Fatia vertical + paridade por fluxo |
| **Deletar antes da paridade** | Perde a única referência de comportamento | Evidência primeiro; remoção depois |
| **Segurança teatral** | Promete sandbox que não existe | Modelo de confiança explícito e proporcional |
| **Documento decorativo** | Drift e decisões contraditórias | Autoridade explícita e atualização no milestone |
| **Dívida sem saída** | "Depois" nunca chega | ID, dono, alvo, critério e revisão |

### 16.6 Estratégias de Migração

Não existe uma estratégia única; a escolha depende do tamanho, risco e capacidade de paridade.

1. **Fatia vertical (recomendada para sistemas vivos):** construir um fluxo ponta a ponta, provar paridade, cortar e remover. Repetir por fluxo.
2. **Freeze and rebuild (núcleos pequenos):** congelar comportamento, reconstruir o núcleo, rodar paridade e substituir. Funciona quando o núcleo é pequeno e bem delimitado.
3. **Parallel run temporário:** os dois caminhos rodam lado a lado apenas durante a janela de evidência; não é arquitetura permanente.
4. **Branch by abstraction:** só é aceitável se a abstração for real, testada e tiver substituto; nunca como desculpa para shims.
5. **Migração de conteúdo/dados:** separar migração de dados da migração de código; validar schema, hash e rollback.

Em todas, a regra é a mesma: **a janela de coexistência é curta, explícita e termina com remoção.**

### 16.7 Evidência e Gates

Um retrofit sem evidência é uma opinião com git. Gates mínimos:

| Gate | Evidência | Bloqueia |
|---|---|---|
| Baseline reproduzível | build + golden + benchmark + ambiente | qualquer edição estrutural |
| Inventário completo | arquivos, responsabilidades, estado, hotspots | desenho da árvore |
| Dívida registrada | IDs, prioridade, dono, alvo, saída | planejamento de milestone |
| Contratos testados | testes de contrato verdes | integração da fatia |
| Paridade visual/comportamental | golden/hash + diff conhecido | cutover |
| Performance | benchmark dentro do orçamento | release |
| Sem caminho antigo | busca por imports/arquivos/aliases | fechamento do milestone |
| Conformance | matriz com links de evidência | declaração de "pronto" |

**Regra de honestidade:** se a evidência não existe, o status é "não conforme", não "quase pronto".

### 16.8 Registro de Dívida Legada

O registro é um artefato de arquitetura, não um backlog informal. Cada item contém:

```text
ID
prioridade (P0–P3)
descrição
evidência
impacto
dono
milestone-alvo
critério de saída
status
```

Regras:

- P0 bloqueia o próximo milestone.
- Nenhum item é "temporário" sem critério de remoção.
- Dívida resolvida exige evidência e commit.
- Dívida adiada exige ADR, dono e gatilho de retorno.
- O registro é revisado no início e no fim de cada milestone.
- O objetivo do retrofit não é "zerar tudo", é **não deixar dívida estrutural invisível**.

### 16.9 Estudo de Caso: Lumenia Brush Engine

O Lumenia é um estudo de caso real de retrofit ARCcC em um protótipo funcional.

**Contexto:**

- UI em Python/PySide6.
- Engine em Rust + wgpu + PyO3.
- Canvas 1920×1080 fixo.
- `PyRenderer`/`environment/mod.rs` com 1.048 linhas, cerca de metade do Rust.
- Caminho de dab com cópia full-canvas, submit e rebuild de bind group por dab.
- Estado de pincel, canvas e câmera duplicado entre Python e Rust.
- Sem testes, sem CI, sem host de plugins e sem git baseline.
- Borracha que pinta branco, sem erase real.

**Aplicação do método:**

1. **Fase 0:** baseline com golden image e benchmark; inventário; Registro de Dívida Legada; ADRs.
2. **Fronteira:** pilares `ui/`, `bridge/`, `engine/`; UI deixa de importar o módulo nativo; bridge só converte e traduz erros.
3. **Classificação:** dinâmica/texturas viram providers; canvas/câmera viram núcleo; `PyRenderer` é desmontado; blend modes mortos e código especulativo são deletados.
4. **Fatia vertical:** pincel ponta a ponta com contrato, teste e paridade.
5. **Performance:** dabs acumulados na scratch com `LoadOp::Load`, um submit por frame, bind group estável e zero cópia full-canvas por dab.
6. **Cutover:** remoção do caminho antigo, sem aliases.
7. **Pluginização:** host, manifesto, lifecycle e painel CRUD depois da fronteira estável.

**Decisões específicas:**

- v1 aceita built-ins compilados + conteúdo instalável; código nativo/WASM fica adiado.
- Extension points v1: `brush.dynamics`, `brush.tip`, `brush.heightmap`, `brush.preset`.
- O engine é dono do estado; a UI é view model.
- Plugins não recebem handles de GPU.
- O painel de plugins é um dock à direita, com CRUD, preflight, settings por schema, logs, quarentena e safe mode.
- A borracha falsa é removida até existir erase real.

**Status:** M0 em execução. O caso não é apresentado como concluído; os artefatos de baseline, inventário, dívida e decisões são reais e versionáveis. A Seção 16 será atualizada com evidências de M1–M6, não com promessas.

**Lições iniciais:**

- O maior risco não é reescrever o shader; é reescrever a fronteira sem perceber que o estado continua duplicado.
- Performance e arquitetura não são fases separadas: o caminho per-dab é sintoma de uma fronteira errada.
- Pluginizar sem host e sem contrato apenas cria plugins acoplados ao god object.
- Golden e benchmark valem mais que uma descrição detalhada do comportamento "esperado".

### 16.10 Pluginização Depois do Retrofit

Pluginização não é o primeiro passo do retrofit; é a consequência de uma fronteira estável.

Ordem correta:

1. contratos puros;
2. host dono de infraestrutura;
3. extension points com consumidores reais;
4. manifesto e lifecycle;
5. settings e UI de gestão;
6. confiança proporcional ao tipo de plugin;
7. testes de falha, rollback e quarentena.

Em projetos existentes, o erro comum é abrir plugins para compensar a falta de modularidade interna. Isso produz plugins que conhecem detalhes do legado e perpetuam a arquitetura antiga.

**Regra:** o plugin depende do contrato, nunca do legado.

### 16.11 Regras para Geração de Código por IA em Retrofit

1. Ler baseline, inventário, dívida e ADRs antes de propor código.
2. Não editar arquivos sem mapa de responsabilidade e destino.
3. Não inventar API, caminho, função ou comportamento; verificar no código e nos testes.
4. Não criar alias, shim, reexport ou branch `old/new`.
5. Não deletar código sem evidência de ausência de consumidores e paridade.
6. Não declarar "pronto" sem rodar build, testes e gates; citar a saída.
7. Toda mudança de comportamento exige teste; toda mudança de contrato exige ADR.
8. Toda dívida nova entra no registro com ID, dono e saída.
9. Manter o diff no escopo do milestone; não "aproveitar" para refatorar vizinhos.
10. Quando houver ambiguidade de escopo, parar e perguntar; não preencher lacuna com invenção.
11. Respeitar a direção de dependência e a nomenclatura do projeto.
12. Atualizar docs e conformance no mesmo milestone da mudança.

### 16.12 Checklist de Retrofit

- [ ] Baseline reproduzível capturado antes de editar.
- [ ] Inventário de arquivos, responsabilidades, estado e hotspots publicado.
- [ ] Registro de Dívida Legada com P0/P1 e critérios de saída.
- [ ] Fronteiras e direção de dependência definidas.
- [ ] Classificação Keep/Move/Rewrite/Extract/Delete/Defer registrada.
- [ ] Árvore-alvo desenhada sem pastas "diversos".
- [ ] Fatia vertical ponta a ponta com contrato e teste.
- [ ] Golden/paridade visual ou comportamental verde.
- [ ] Benchmark dentro do orçamento.
- [ ] Caminho antigo removido no mesmo milestone.
- [ ] Nenhum alias, shim ou flag `use_legacy`.
- [ ] Busca por imports/caminhos antigos retorna zero.
- [ ] Host de plugins só depois da fronteira estável.
- [ ] Contratos puros, sem infraestrutura vazando.
- [ ] Plugin sem handle de GPU/estado global.
- [ ] Painel CRUD, safe mode, quarentena e logs, quando aplicável.
- [ ] Docs com autoridade explícita e docs antigos marcados como históricos.
- [ ] Conformance matrix com links de evidência.
- [ ] Nenhum P0 sem dono, alvo e bloqueio explícito no fechamento do milestone.
- [ ] Commit/tag de baseline e de cutover registrados.

### 16.13 Relação com as Demais Seções

- **Seções 1–8:** definem os pilares, a estrutura e as regras da arquitetura-alvo.
- **Seção 9:** apresenta a transição geral para ARCcC; a Seção 16 é o recorte para projetos existentes e legados.
- **Seção 10:** automação e ferramentas sustentam os gates de retrofit.
- **Seção 11:** estudos de caso; o Lumenia é o caso real desta seção.
- **Seção 14:** diretrizes para IA; a Seção 16 adiciona as regras específicas de retrofit.
- **Seção 15:** pilares multi-linguagem; a Seção 16 explica como chegar a eles sem embrulhar o legado.

### 16.14 Critério de Sucesso

O retrofit termina quando:

1. existe uma única arquitetura ativa;
2. o comportamento crítico tem paridade provada;
3. o caminho antigo não é alcançável;
4. o estado tem um único dono;
5. os contratos são testáveis sem infraestrutura;
6. os plugins dependem de contratos, não do legado;
7. a dívida estrutural é visível, priorizada e tem saída;
8. um desenvolvedor novo entende onde cada decisão mora.

Se qualquer item acima depende de "depois", o retrofit ainda não terminou.

---

*"A simplicidade é a sofisticação máxima."* - Leonardo da Vinci

*"Software is not about code, it's about organization."* - Uncle Bob Martin

---

## 17. O Ciclo Empírico: Instrumentação Autônoma, Simulação Dinâmica e Governança Baseada em Evidências (Pilares 4 e 5)

### 17.1 O Princípio do Isolamento Empírico e Cegueira Comportamental

Embora as seções anteriores garantam o isolamento estático perfeito através de pastas e contratos, agentes de IA sofrem de **cegueira empírica**. A IA sabe se o código compila, mas não tem sensibilidade em tempo de execução para avaliar se um fluxo prático (ex: o arrastar de um pincel) engasgou, gerou dabs serrilhados ou quebrou regras dinâmicas de concorrência.

Capturas de tela (prints multi-modais) são proibitivas em termos de custo de tokens, lentas e semanticamente ambíguas. Para mitigar isso, todo código sob esta metodologia deve nascer sabendo simular a si mesmo e reportar sua experiência empírica através de evidências estruturadas em texto.

---

### 17.2 Pilar 4: `mcp-practical-vision/` (O Braço Executor)

O quarto pilar abriga um servidor MCP local dinâmico que mora exclusivamente dentro do repositório.

```
mcp-practical-vision/
├── boundary/
│   ├── public-api/                  # Ferramentas universais expostas ao agente de IA
│   └── contracts/                   # Protocolo padronizado de resposta de simulação
├── core/
│   ├── discovery/                   # Leitor de manifest.json e catalogador de capabilities
│   ├── runner/                      # Executor CLI headless em background
│   └── parser/                      # Normalizador de saídas de texto e telemetria
├── infrastructure/
│   └── process-spawner/             # Gestor de processos e subprocessos locais
└── index.ts                         # Ponto único de inicialização do servidor MCP
```

#### 17.2.1 Princípio do Orquestrador Agnóstico e Descoberta por Reflexão

O código contido na raiz de `mcp-practical-vision/` é **100% agnóstico ao domínio de negócio do software**. Ele não possui ferramentas pré-programadas para entender conceitos de pincéis, canvas ou carrinhos de e-commerce. O servidor MCP descobre as capacidades de simulação prática varrendo recursivamente as jurisdições ativas do projeto.

#### 17.2.2 Protocolo de Descoberta via Manifesto Local Evoluído (`manifest.json`)

Para operar sob o protocolo de simulação, o manifesto obrigatório de cada diretório (Seção 3.3) deve obrigatoriamente declarar a chave `simulation-protocol`.

**Especificação técnica do esquema do manifesto:**

```json
{
  "name": "Nome kebab-case do componente",
  "version": "x.y.z",
  "simulation-protocol": {
    "supported-capabilities": ["lista-de-fluxos-simulaveis"],
    "entrypoint": "./caminho/local/para/o/simulador/da/pasta",
    "telemetry-schema": {
      "campoMétrica1": "tipo_dado",
      "campoMétrica2": "tipo_dado"
    }
  }
}
```

O MCP expõe uma ferramenta universal padrão para o agente chamada:

```typescript
mcp_execute_practical_flow(target_path, command, params)
```

Quando invocada pelo agente, o MCP vai até o caminho alvo, lê o manifesto local por reflexão, dispara o script do entrypoint nativamente em background via CLI e retorna a telemetria resultante. O MCP nunca é reescrito quando novas pastas são criadas.

---

### 17.3 Pilar 5: `telemetry-benchmarking/` (O Juiz e Laboratório de Evidências)

O quinto pilar é a **jurisdição soberana da prova**. Ele isola os testes dinâmicos, ferramentas de benchmark brutos e o estado histórico de eficiência do software.

```
telemetry-benchmarking/
├── baselines/
│   ├── performance-baseline.json    # O Juiz Técnico Imutável para a IA
│   └── memory-budget.json           # Orçamento estrito de memória e VRAM
├── comparators/
│   ├── regression-evaluator.ts      # Avaliador de regressão numérica contra baseline
│   └── hash-comparator.ts           # Comparador determinístico de saída estruturada
├── reports/
│   └── runs/                        # Relatórios de execução e diffs gerados
└── index.ts                         # Ponto único de entrada do motor de homologação
```

#### 17.3.1 Regra Estrita da Atravessia de Performance pela Ponte

Toda e qualquer capacidade dinâmica ou algoritmo crítico implementado na Engine deve ser **obrigatoriamente instrumentado com contadores em tempo de execução**.

Essas métricas analíticas não podem ficar aprisionadas no runtime nativo. Elas devem ser expostas através de contratos de tipos explícitos na `bridge/`. O sistema direcionará estes dados para dois destinos síncronos através do processador centralizado do 5º Pilar:

1. **Painel de Performance Físico (Modo Humano):** Um dock, overlay ou console gerado em tempo de execução dentro da `ui/` alimentado pelos dados da ponte, permitindo auditoria visual por desenvolvedores humanos.
2. **Arquivo Único de Baseline (Modo Headless/IA):** Um arquivo imutável mantido em `telemetry-benchmarking/baselines/performance-baseline.json`.

#### 17.3.2 Loop de Decisão Autônoma e Critério Estrito de Avanço

O agente de IA está proibido de declarar uma tarefa como concluída ou avançar para camadas hierárquicas superiores baseado em intuição. O avanço é validado pelo 5º Pilar de forma puramente matemática.

```
[IA escreve lógica privada] 
       ↓
[Pilar 4: Injeta Simulação Headless (Mão)] 
       ↓
[Pilar 5: Captura Payload de Métricas via Bridge] 
       ↓
[Pilar 5: Compara com performance-baseline.json]
       ↓
       ├─► [Métricas Piores / Regressão Detectada] ──► [GATE REJEITADO: IA é bloqueada para refatorar]
       │
       └─► [Métricas Iguais ou Melhores (≤ Baseline)] ► [GATE APROVADO: IA autorizada a commitar]
```

Se o baseline estabelece que o tempo de frame per-dab é de `8ms` e a nova refatoração da IA causou um pico para `11ms` (ou gerou cópias duplicadas na GPU), o 5º pilar rejeita o commit, cospe o relatório de diff no terminal e força a IA a reavaliar a arquitetura física do algoritmo no motor.

---

### 17.4 Extensão das Regras de Ouro (Adição de Leis Obrigatórias)

| # | Regra de Ouro | Descrição Técnica | Consequência da Violação |
|---|---|---|---|
| **6** | **Contrato de Telemetria Prática** | Toda interface pública de um módulo que manipula fluxos quentes deve exportar payloads textuais padronizados (JSON, CSV ou strings vetoriais como hashes SVG) detalhando seu comportamento físico. | Cegueira de fluxo, regressão silenciosa em ambiente de execução. |
| **7** | **Isolamento de Logística de Teste** | O código de automação de testes práticos, sementes de simulação e comparadores vive no Pilar 5 ou nos subdiretórios locais, nunca poluindo as pastas de core e produção de outros pilares. | Vazamento de contexto, poluição de binários em produção. |

---

### 17.5 Anatomia de uma Jurisdição em Estado Prontidão do Zero

Ao iniciar um repositório sob o ecossistema expandido ARCcC v1.3.0, a criação de qualquer módulo deve obedecer à seguinte estrutura atômica interna:

```text
projeto-raiz/
├── engine/
│   └── core/
│       └── rendering/
│           └── brush-pipeline/            # JURISDIÇÃO EM CONSTRUÇÃO
│               ├── index.ts               # Ponto Único de Entrada
│               ├── manifest.json          # Metadados e Protocolo ASIP
│               ├── private/               # Lógica fechada (Caminho Quente)
│               │   └── stroke-core.ts
│               ├── public/                # Contratos puros de execução e telemetria
│               │   └── IStrokeProcessor.ts
│               └── tests/
│                   └── simulation/        # O Simulador Local invocado pelo Pilar 4
│                       └── orchestrator.ts
├── ui/
├── bridge/
├── mcp-practical-vision/
└── telemetry-benchmarking/
    └── baselines/
        └── performance-baseline.json      # O Juiz Técnico Imutável para a IA
```

---

### 17.6 Checklist de Conformidade Empírica Modificado (Milestone 0)

- [ ] O diretório raiz do projeto contém estritamente os 5 pilares universais (`engine`, `ui`, `bridge`, `mcp-practical-vision`, `telemetry-benchmarking`).
- [ ] O `manifest.json` local de qualquer nova pasta expõe esquemas rígidos sob a propriedade `simulation-protocol`.
- [ ] Nenhum algoritmo de renderização ou cálculo dinâmico foi implementado sem conter seu respectivo par de telemetria mapeado na camada `bridge`.
- [ ] O arquivo `performance-baseline.json` está devidamente provisionado e estruturado na raiz do 5º pilar para servir de âncora matemática contra regressões.
- [ ] Todas as saídas geradas para o agente de IA ler os resultados práticos da simulação ocorrem via texto (JSON/Hashes), sem dependência de processamento multimídia.

Este manifesto estabelece as leis universais e agnósticas de automação cirúrgica para o projeto, garantindo que o software cresça com auto-diagnóstico embutido e total blindagem contra degradação de usabilidade e performance.

---

*"A simplicidade é a sofisticação máxima."* - Leonardo da Vinci  
*"Software is not about code, it's about organization."* - Uncle Bob Martin  
*"Sem dados e evidência empírica, qualquer arquitetura não passa de uma opinião com sintaxe."* - Manifesto ARCcC v1.3.0

---

**Versão do Documento:** 1.3.0  
**Data:** 2026-10-23  
**Classificação:** Público - Universal  
**Changelog:** v1.3.0 consolida a infraestrutura cibernética de desenvolvimento assistido por agentes de IA através da introdução dos novos Pilares 4 e 5 (`mcp-practical-vision/` e `telemetry-benchmarking/`), ampliação da Seção 15.2 para 5 Grandes Pilares de Raiz, extensão do glossário na Seção 14.2, adição das Regras de Ouro 6 e 7, e incorporação integral da Seção 17 (O Ciclo Empírico: Instrumentação Autônoma, Simulação Dinâmica e Governança Baseada em Evidências).
