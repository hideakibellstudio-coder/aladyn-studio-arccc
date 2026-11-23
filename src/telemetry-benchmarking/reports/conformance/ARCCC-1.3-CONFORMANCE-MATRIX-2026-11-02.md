# ARCcC v1.3.0 — Matriz de Conformidade do Aladyn Studio

**Auditoria:** 2026-11-02  
**Documento normativo:** `public/assets/aistudio/ARCcC_-_Atomic_Recursive_Componentization_by_Contract_v1.3.0_57ba5981.md`  
**Versão do documento normativo:** 1.3.0 (2026-10-23)  
**Workspace auditado:** `aladyn-studio-—-arccc-digital-painting-engine`  
**Tipo:** auditoria estática + execução de gates disponíveis. Não é certificação de produto nem validação de hardware.

---

## 1. Resultado executivo

**Resultado consolidado após M0:** 4 critérios conformes, 10 parciais, 16 não conformes e 2 não verificados. A mudança reflete evidências golden, relatórios e baseline reproduzível adicionadas em M0; não significa que os mecanismos automáticos P5 ou o runtime desktop estejam homologados.

| Status | Significado | Critérios |
|---|---|---:|
| **C — Conforme verificado** | A evidência disponível satisfaz o critério no escopo testado | 4 |
| **P — Parcial** | Há implementação, mas falta isolamento, cobertura ou evidência | 10 |
| **NC — Não conforme** | A implementação observada contradiz o requisito ou o gate falha | 16 |
| **NV — Não verificado** | Não houve evidência suficiente para concluir | 2 |
| **Total** | 32 critérios auditados | **32** |

**Veredicto:** o projeto possui um núcleo de pintura e uma suíte comportamental relevantes, mas **não está homologado segundo a ARCcC v1.3.0**. Os bloqueios principais são: propriedade duplicada do engine, fronteiras violadas, type-check reprovado e Pilares 4/5 ainda incompletos em relação ao protocolo de reflexão e homologação.

### Correção importante sobre os benchmarks do Pilar 4

A execução de `npm run mcp:audit` passou em 84/84 gates, mas isso **não comprova desempenho do Rust/WASM**. O runner não inicializa WASM. Uma sonda Node isolada, criando um novo `EngineBridgeClient` sem inicialização prévia, retornou:

- `isWasmAccelerated: false`
- `engineMode: typescript-fallback`

Portanto, os números do runner nessa execução representam o caminho de fallback TypeScript. Eles continuam úteis como evidência comportamental desse caminho, mas não podem ser usados como benchmark do Rust/WASM nem do host Tauri.

---

## 2. Evidência de execução

| Comando / verificação | Resultado observado | Interpretação |
|---|---|---|
| `npm run lint` | **Falhou**, exit code 1 | TypeScript não está íntegro; há erros de export, nulabilidade, contratos e tipos dos testes |
| `npm run test` | **43/43 passaram** | Suíte Node/TypeScript aprovada nesta execução |
| `npm run engine:test` | **19/19 passaram** | Testes de fundação Rust aprovados |
| `cargo check --manifest-path src-tauri/Cargo.toml` | **Passou**, exit code 0 | O host Tauri compila; isso não prova integração funcional com a UI |
| `npm run build` | **Passou** | Build Vite concluído; chunk JavaScript principal de 645,35 KB gerou alerta acima de 500 KB |
| `npm run mcp:audit` | **9 fluxos / 84 gates passaram** | Runner passou no caminho TypeScript fallback; não é evidência WASM/Tauri |
| Sonda `EngineBridgeClient.isWasmAccelerated` em processo Node isolado | **false** | Confirma o fallback TypeScript no runner sem inicialização WASM |
| `npm run desktop:build` | **Não executado** | Empacotamento final do aplicativo não foi homologado |
| Teste em mesa digitalizadora física | **Não executado** | Pressão, inclinação, identificação e latência de hardware permanecem sem comprovação |

### Diagnósticos representativos do type-check

O comando `tsc --noEmit` reportou, entre outros:

- Importação de `getWasmMemory` sem export correspondente no módulo gerado.
- Valores `Rect | null | undefined` enviados a contratos que aceitam `Rect | null`.
- Divergências entre os tipos dos testes e `OilImpastoParams`, `DabInstance`, `SelectionMask` e `PixelFormat`.
- Comparação de ferramenta com literal que não pertence à união de tipos do viewport.
- Assinaturas de funções chamadas com quantidade/tipo de argumentos incompatíveis.

A lista integral deve ser obtida novamente ao iniciar a correção, pois os diagnósticos podem mudar com os arquivos de trabalho.

---

## 3. Matriz por jurisdição e requisito

### 3.1 Estrutura, isolamento e decomposição — ARCcC §§2, 3 e 4

| ID | Requisito | Status | Evidência observada | Lacuna / critério de saída |
|---|---|---|---|---|
| ARC-01 | Cinco pilares soberanos e topologia física clara (§15.2) | **P** | Os diretórios `src/engine`, `src/ui`, `src/bridge`, `src/mcp-practical-vision` e `src/telemetry-benchmarking` têm manifestos de pilar. | Os pilares estão agrupados em `src/`, junto de `App.tsx`, `main.tsx`, CSS e artefatos WASM; engine Rust e host vivem em `crates/` e `src-tauri/`. Documentar a topologia real e justificar cada fronteira de runtime antes de declarar conformidade. |
| ARC-02 | Isolamento de jurisdição; sem importações proibidas entre pilares (§4.1 regras 1–3; §15.4) | **NC** | `src/ui/core/canvas-viewport/webgl-viewport-renderer.ts:11` importa de `src/engine`. `src/bridge/index.ts:15,19` reexporta implementações do engine. `src/bridge/boundary/contracts/index.ts:16,42` importa tipos/valores do engine. | UI deve depender da API da Bridge; contratos da Bridge não devem depender de implementação concreta do engine. Criar verificação automatizada de grafo de dependências com allowlist explícita e teste negativo para import proibido. |
| ARC-03 | Ponto único de entrada por jurisdição (§2.3; §3.3) | **P** | Existem entradas como `src/engine/index.ts:1–4`, `src/bridge/index.ts:1–19` e `src/ui/index.ts`. | Nem todas as pastas que aparentam ser subjurisdições têm entrada pública ou fronteira explícita. Para cada módulo real, documentar o entrypoint público e impedir imports de arquivos internos por consumidores externos. |
| ARC-04 | Manifesto, README, entrada e testes proporcionais por módulo (§3.3; §17.2.2) | **P** | Manifestos e READMEs existem nos cinco pilares e em vários módulos do engine. Uma varredura simples encontrou 48 de 50 diretórios de `src/` sem pelo menos um dos artefatos verificados. | A contagem inclui pastas-container e artefatos gerados, portanto não é por si só uma reprovação de cada pasta. Classificar primeiro quais diretórios são jurisdições; depois garantir manifesto, entrypoint, README e localização de testes para cada jurisdição. Exemplo de lacuna: `src/bridge/tauri/` não possui manifesto/README/testes próprios. |
| ARC-05 | Decomposição recursiva antes de acumular responsabilidades (§3.2; §4.1 regra 4) | **NC** | `src/engine/boundary/index.ts` tem 1.471 linhas e concentra lifecycle de documento, stroke, flood fill, composição, histórico e IO. `src/engine/core/layer/index.ts` tem 1.390 linhas. Também: `src/bridge/core/bindings/index.ts` 1.330 linhas; `src/mcp-practical-vision/index.ts` 1.111 linhas. | Fazer inventário de responsabilidades por arquivo/classe e decompor por responsabilidade comprovada, mantendo contratos e testes de paridade. Não dividir apenas por contagem de linhas. |
| ARC-06 | Isolamento da logística de teste e simulação (§4.1 regra 7; §17.4) | **P** | Há testes centralizados em `src/engine/*.test.ts` e `src/bridge/*.test.ts`; os cenários práticos estão no Pilar 4. | Não foi encontrada estrutura local `tests/simulation/` nos módulos inspecionados, e a cobertura fica concentrada em poucos arquivos grandes. Classificar testes por jurisdição e mover sementes/fixtures/comparadores para os locais previstos, sem duplicar lógica de produção. |
| ARC-07 | Identificadores de código em inglês e convenções de case (§14.1–14.5) | **NV** | Nos arquivos de entrada e módulos centrais amostrados, os identificadores são predominantemente em inglês; comentários e texto de UI em português são permitidos. | Não foi executada auditoria lexical completa nem existe gate de lint que prove a regra em todos os arquivos, rotas, payloads, branches e nomes. Criar verificador automatizado e aplicar ao repositório inteiro. |
| ARC-08 | Telemetria textual padronizada em fluxos quentes (§4.1 regra 6; §17.3.1) | **P** | `src/engine/infrastructure/index.ts` define `EngineTelemetrySnapshot`; o estado público da Bridge inclui telemetria; o Rust expõe snapshot JSON em `crates/aladyn-engine/src/lib.rs`. | A telemetria existe, mas não foi provado que toda interface pública de todo módulo quente exponha esquema versionado e comparável. Definir schema por capability, validar payloads e testar cobertura de instrumentação. |

### 3.2 Engine, Bridge, UI e host — ARCcC §§15 e 16

| ID | Requisito | Status | Evidência observada | Lacuna / critério de saída |
|---|---|---|---|---|
| ARC-09 | Uma fonte de verdade para o estado e engine (§15.4; §16.3 regras 4 e 5) | **NC** | M2.2 corrigiu a corrida de bootstrap e confirmou, via IPC real no WebView empacotado, que o singleton de produção agora seleciona `rust-wasm`. | A instância Rust separada em `AppState` continua viva. Ainda não há uma única autoridade por documento/sessão; o ADR e o cutover dependem de remover o owner concorrente e provar ciclo de vida completo. |
| ARC-10 | Bridge com contratos puros, sem lógica de negócio ou dependência de implementação (§15.4 regras 2–4) | **NC** | `src/bridge/index.ts:15,19` reexporta classes concretas do engine; `src/bridge/boundary/contracts/index.ts:16,42` importa diretamente do engine; `src/bridge/core/bindings/index.ts:8,26` usa classes do engine. | Separar schema compartilhado e DTOs da implementação. A Bridge deve adaptar runtime e tipos, sem ser o canal de reexportação de lógica do engine. Criar testes de contrato que rodem sem instanciar a engine. |
| ARC-11 | UI não importa Engine diretamente; toda travessia ocorre pela Bridge (§15.4 regra 2) | **NC** | `src/ui/core/canvas-viewport/webgl-viewport-renderer.ts:11` importa `Point2D` e `Rect` de `../../../engine`. | Mover tipos de viewport necessários para o contrato compartilhado/Bridge e bloquear import UI → Engine via lint de arquitetura. |
| ARC-12 | UI desktop e host compartilham uma única instância/estado real do engine (§16.4 fases 4–6) | **NC** | M2.1 (`reports/m2/M2.1-2026-11-03/M2.1-RESULTS.md`): duas sessões WebView2 empacotadas; IPC Tauri real conseguiu executar 120 amostras no `AppState` e devolver 3.145.728 bytes RGBA com hash/SHA-256 idênticos ao WASM e ao singleton TS. Contudo, o singleton de produção é `typescript-fallback`, criado antes de `getWasmMemory()` ficar disponível; o host continua com owner Rust separado. Os comandos M2.1 eram probes temporárias e os handlers de CanvasViewport não foram redirecionados. | Corrigir a ordem do bootstrap e decidir o único owner. Depois integrar o caminho escolhido com batches ordenados por frame, lifecycle completo de documento e dirty-region transport. Demonstrar E2E com os handlers reais da UI, um único owner mutável, cancelamento, Undo/Redo, guardar/fechar/reabrir e hash idêntico. Não promover até essa prova. |
| ARC-13 | Integração real com hardware de caneta, pressão e inclinação | **NC** | `src-tauri/src/tablet_win32.rs:17–30` retorna objetos `NativeTabletInfo` e valores fixos de 8192 níveis; a referência a WM_POINTER está no comentário, sem chamada Win32 demonstrada no módulo. | Substituir dados fixos por descoberta/captura real da API Win32 Pointer. Testar pressão, tilt, azimuth, identificação de dispositivo, disconnect/reconnect e latência em hardware físico. |
| ARC-14 | Pilar 4 descobre módulos por reflexão de manifestos (§17.2.1–17.2.2) | **NC** | `src/mcp-practical-vision/index.ts:58–60` devolve `ARCCC_MODULE_CATALOG`; o catálogo estático é definido em `src/bridge/core/bindings/index.ts:39`. | Implementar descoberta recursiva dos manifestos e validação do schema. O orquestrador não deve depender de uma lista compilada manualmente no Bridge. |
| ARC-15 | Schema de simulação conforme protocolo normativo (§17.2.2) | **NC** | Manifestos, por exemplo `src/engine/manifest.json:6–10`, usam `entryPoint`, `simulatable` e `capabilities`. | A especificação define `supported-capabilities`, `entrypoint` e `telemetry-schema`. Versionar um schema único, validar todos os manifestos e rejeitar divergências na CI. |
| ARC-16 | Pilar 4 expõe executor MCP genérico e agnóstico ao domínio (§17.2) | **NC** | `src/mcp-practical-vision/runner.ts` executa uma lista fixa de nove comandos; `src/mcp-practical-vision/index.ts:66–1200` contém fluxos e gates específicos do Aladyn. `package.json:18` expõe apenas `tsx src/mcp-practical-vision/runner.ts`. Não há dependência MCP no manifesto de pacotes observado. | Implementar o servidor/contrato MCP e o executor genérico por target, command e params. Separar protocolo universal de simuladores específicos do domínio. |
| ARC-17 | Baseline reproduzível com ambiente e orçamento conhecidos (§16.4 fase 0; §17.3) | **P** | `src/telemetry-benchmarking/baselines/performance-baseline.json` contém limites de stroke, dab, composição e viewport; `memory-budget.json` contém limites de memória e histórico. | Os arquivos são principalmente limites, não um registro completo de medições com hardware, SO, runtime, commit, amostras, distribuição e proveniência. Registrar execução reproduzível e estatísticas (mediana/p95) antes de usar os limites como juiz. |
| ARC-18 | Comparação contra golden/hash imutável (§16.7; §17.3) | **P** | M0 criou goldens RGBA/PNG versionados para TS e WASM e `pixel-parity-report.json`, com SHA-256 e comparação pixel a pixel. A comparação atual é manual/externa ao judge; a Bridge WASM ainda entrega hash/telemetria quebrados. | Integrar golden/comparator ao P5, validar por capability e bloquear divergência desconhecida. Aprovar tolerância explícita ou paridade exata com ADR e regressões automatizadas. |
| ARC-19 | Orçamento de memória efetivamente aplicado pelo juiz (§17.3) | **NC** | `src/telemetry-benchmarking/index.ts:26` exporta `MEMORY_BUDGET`, mas a avaliação em torno da linha 60 usa limite fixo de 3072 KiB; não aplica `maxAllocatedKiBForSingleStroke: 1024` de `memory-budget.json`. | Fazer o juiz consumir o orçamento carregado, avaliar todos os campos aplicáveis e testar que alterar o arquivo altera o gate. |
| ARC-20 | Relatórios de execução persistidos em P5 (§17.3) | **P** | M0 persiste manualmente logs integrais de gates, JSON de benchmark TS/WASM, golden RGBA/PNG, hashes e relatório de paridade em `reports/baselines/M0-2026-11-02/`. O runner de produção ainda só imprime resultados no terminal. | Implementar persistência automática por execução em `reports/runs/`, com ambiente, commit, runtime, workload, amostras brutas, hashes, verdict e diff; manter histórico imutável. |
| ARC-21 | Congelamento de baseline antes de retrofit (§16.4 fase 0; §16.7) | **P** | M0 congelou commit/branch, status do workspace e pai, patch binário, 196 hashes, ambiente, gates, dez amostras TS/WASM e goldens. A árvore já estava modificada antes de M0; Tauri nativo, pacote desktop e hardware físico não foram medidos. | Completar baseline de Tauri/hardware e repetir medições em execução controlada de pacote desktop; manter cada snapshot imutável e com proveniência. O baseline M0 não deve ser reescrito. |
| ARC-22 | Inventário, registro de dívida e ADRs com critério de saída (§16.4 fases 0–3; §16.8) | **NC** | Não foram localizados no workspace registros formais de dívida técnica, mapa arquivo → responsabilidade/destino, ADRs ou matriz de autoridade documental. | Criar inventário Keep/Move/Rewrite/Extract/Delete/Defer e registro P0–P3 com ID, evidência, dono, milestone e critério de saída. Registrar decisões irreversíveis em ADR. |
| ARC-23 | Cutover com uma arquitetura ativa e remoção do caminho antigo (§16.3–16.7) | **NC** | O caminho TypeScript permanece como fallback completo; WASM é usado quando inicializado; o host Tauri cria instância Rust independente. | Após benchmarking comparável e ADR, concluir uma fatia vertical, provar paridade e remover caminhos/aliases/fallbacks não escolhidos no mesmo milestone. |
| ARC-24 | CI executa gates e impede declaração de pronto sem evidência (§10.3; §16.7) | **NC** | Não foi encontrado diretório `.github/` nem workflow de CI no workspace. Há scripts locais no `package.json`. | Adicionar pipeline que execute type-check, testes TS, testes Rust, build, schema de manifestos, regras de dependência, golden e benchmarks por orçamento. Publicar links/artifacts de cada gate. |
| ARC-25 | Documentação operacional corresponde ao código ativo (§4.4.10–11; §16.3 regra 12) | **NC** | `DESKTOP_BUILD_GUIDE.md:3,9` aponta o engine para `src-tauri/src/engine/`, diretório não encontrado; o engine está em `crates/aladyn-engine/`. O README ainda é o template genérico do AI Studio. | Atualizar README e guia desktop com árvore real, caminho efetivo de execução, requisitos e comandos testados. Não declarar 8192 níveis reais antes do teste físico. |
| ARC-26 | Gate de integridade TypeScript aprovado | **NC** | `npm run lint` executa `tsc --noEmit` e terminou com exit code 1, com diagnósticos em bindings, engine, testes e viewport. | Corrigir todos os diagnósticos e exigir exit code 0 antes de integração/cutover. Não excluir testes do type-check para esconder incompatibilidades de contrato. |

### 3.3 Gates de execução disponíveis

| ID | Gate | Status | Evidência | Critério para manter aprovado |
|---|---|---|---|---|
| ARC-27 | Suíte Node/TypeScript | **C** | `npm run test`: 43 testes, 43 passaram, 0 falharam. | Manter reproduzível e executar em cada alteração de contrato/engine. |
| ARC-28 | Testes do crate Rust | **C** | `npm run engine:test`: 19 testes de fundação, 19 passaram, 0 falharam. | Manter e ampliar com testes de contrato e fluxo ponta a ponta. |
| ARC-29 | Verificação de compilação do host Tauri | **C** | `cargo check --manifest-path src-tauri/Cargo.toml`: exit code 0. | É somente gate de compilação; não substituir por alegação de integração funcional ou pacote pronto. |
| ARC-30 | Build web de produção | **C** | `npm run build`: build concluído; chunk JS 645,35 KB gerou aviso de tamanho. | Manter o build verde; investigar divisão de bundle após benchmark/profiling, sem otimização por intuição. |
| ARC-31 | Segurança do host e IO local | **P** | `src-tauri/src/main.rs:82–89` usa `fs::write(&path, ...)` e `fs::read(&path)` com caminho recebido como argumento. `src-tauri/tauri.conf.json:27–28` tem `csp: null`. | Definir modelo de confiança, restringir caminhos/escopos, usar fluxo explícito de diálogo/autorização e revisar CSP/capabilities. Adicionar testes negativos para caminhos não autorizados. |
| ARC-32 | Pacote desktop e hardware real | **NV** | `cargo check` passou, mas `npm run desktop:build` e testes físicos da mesa não foram executados nesta auditoria. | Produzir instalável/EXE em Windows, abrir a aplicação, desenhar/cancelar/undo/redo/salvar e validar pressão/tilt com hardware identificado. Arquivar logs e evidência. |

---

## 4. Grafo de dependências observado

Este é um resumo dos imports identificados nos arquivos de produção; imports feitos exclusivamente por testes foram separados conceitualmente.

| Origem | Dependência observada | Leitura arquitetural |
|---|---|---|
| UI | Bridge | Direção esperada, desde que apenas a API pública seja consumida |
| UI | Engine | Violação: renderer importa tipos diretamente do Engine |
| UI | MCP Practical Vision | Acoplamento da infraestrutura da UI ao executor de simulação |
| UI | Telemetry Benchmarking | Acoplamento da UI ao juiz/laboratório |
| Bridge | Engine | Bridge conhece e reexporta implementação concreta; precisa ser reduzido a contrato/adaptador |
| MCP Practical Vision | Bridge e Telemetry Benchmarking | O executor conhece clientes e juiz concretos; a relação precisa ser contratual |
| Telemetry Benchmarking | Bridge | Importa tipo de telemetria da Bridge; definir schema de evidência independente e versionado |

A meta não é zerar todos os imports entre diretórios por regra mecânica. A meta é ter direção de dependência explícita, API pública estável e nenhuma importação de implementação privada através de uma fronteira.

---

## 5. Prioridades e critérios de saída

### M0 — Congelar evidência antes de mexer na arquitetura

**Prioridade: P0.**

1. Identificar exatamente qual working tree/estado será preservado; salvar diff e lista de arquivos modificados sem descartar alterações existentes.
2. Registrar commit base, branch, versão de Node/Bun, Rust/Cargo, WASM toolchain, Windows, CPU, GPU e driver.
3. Capturar golden images/hashes de fluxos críticos: stroke, cancelamento, WYSIWYG, layers/blend, undo/redo, IO.
4. Executar benchmarks repetidos em cada runtime candidato e armazenar amostras brutas, mediana e p95.
5. Registrar explicitamente se cada medição usou TypeScript fallback, Rust/WASM ou Tauri nativo.

**Gate M0:** outra execução no mesmo ambiente reproduz os resultados e os hashes esperados; o estado de código auditado é identificável e recuperável.

### M1 — Resolver identidade e propriedade do engine

**Prioridade: P0.**

1. Executar o mesmo conjunto de fluxos no TypeScript fallback, Rust/WASM e Tauri nativo, com workload, documento, hardware e ambiente equivalentes.
2. Medir latência, alocação, cópia/marshalling, custo IPC, memória, comportamento de cancelamento e hash final.
3. Comparar resultados; registrar ADR com evidência. Não escolher runtime por preferência ou intuição.
4. Definir uma autoridade de estado por sessão/documento e remover o caminho concorrente no cutover.
5. Adicionar teste que confirme o runtime efetivamente ativo. O runner deve falhar explicitamente quando executar um runtime diferente do solicitado.

**Gate M1:** uma fatia real UI → Bridge → Engine → resultado observável usa uma única instância lógica, preserva paridade e identifica o runtime no relatório.

### M2 — Restaurar integridade estática e contratos

**Prioridade: P0/P1.**

1. Corrigir `npm run lint` até exit code 0.
2. Separar tipos compartilhados da implementação do Engine.
3. Impedir UI → Engine direto e retirar P4/P5 da infraestrutura visual da UI.
4. Adicionar testes de contrato e teste automatizado de dependências proibidas.

**Gate M2:** type-check, testes de contrato e verificação de arquitetura passam sem exceção não documentada.

### M3 — Decompor módulos grandes por responsabilidade

**Prioridade: P1.**

Começar pelo engine boundary e layer engine, depois bindings da Bridge, UI dialogs e executor P4. Fazer mapa de responsabilidade e consumidores antes da extração; preservar golden/hash e testes de paridade.

**Gate M3:** cada módulo tem uma frase de responsabilidade, contrato menor que a implementação, testes isolados e consumidores que não conhecem seus detalhes privados.

### M4 — Completar os Pilares 4 e 5

**Prioridade: P1.**

1. Implementar o schema normativo de manifestos.
2. Fazer descoberta recursiva real e execução genérica de capabilities.
3. Separar servidor/protocolo MCP de simuladores específicos do Aladyn.
4. Aplicar os valores de memory-budget no juiz.
5. Comparar hashes com golden imutável.
6. Persistir relatórios com ambiente, commit, runtime, dados brutos, estatísticas, verdict e diffs.

**Gate M4:** adicionar um novo módulo simulável não exige editar um catálogo central; a execução produz relatório persistido e o juiz bloqueia regressões conhecidas.

### M5 — Homologar desktop, hardware, segurança e CI

**Prioridade: P1/P2.**

1. Compilar/empacotar o desktop e executar smoke tests reais.
2. Validar hardware de caneta em Windows físico.
3. Restringir IO e revisar CSP/capabilities.
4. Criar CI para todos os gates anteriores.
5. Atualizar README, guia desktop, matriz e registro de dívida no mesmo milestone.

**Gate M5:** o pacote desktop é reproduzível; hardware e IO têm evidência; CI bloqueia regressões; documentação aponta para os caminhos realmente ativos.

---

## 6. Regras de homologação daqui em diante

Uma tarefa não deve ser declarada pronta só porque o código existe ou um teste isolado passou.

A aprovação exige, conforme o risco:

- responsabilidade e jurisdição identificadas;
- contrato público explícito;
- teste isolado e teste de integração;
- type-check e build;
- golden/paridade comportamental quando houver mudança visual ou de estado;
- benchmark reproduzível quando houver alegação de desempenho;
- relatório persistido com runtime e ambiente;
- documentação e matriz atualizadas;
- caminho antigo removido quando houver cutover.

**Regra de decisão:** benchmark → evidência → arquitetura. Sem evidência, a decisão fica aberta; não se presume ganho nem conformidade.

---

## 7. Limites desta auditoria

- A inspeção cobriu árvore, manifestos, arquivos de entrada, módulos centrais e fluxos de integração representativos; não foi uma revisão linha a linha de todos os arquivos.
- O build Vite, testes Node, testes Rust e cargo check foram executados; o empacotamento final Tauri não foi.
- O runner P4 foi executado, mas a sonda isolada mostrou que ele usa TypeScript fallback sem inicialização WASM.
- Não houve teste em hardware físico de mesa digitalizadora.
- Não houve medição estatística repetida e comparável entre WASM, TypeScript e Tauri.
- Os números e line references são um snapshot em 2026-11-02 e devem ser atualizados após mudanças.
- O Git root é o diretório pai `Z:/DEV REPOS/+ Lumenia Remake`, não apenas este workspace. Antes da auditoria, o workspace já tinha arquivos modificados e o repositório pai também mostrava exclusões em outro diretório. Nenhum arquivo-fonte foi editado para produzir esta matriz; a matriz é um novo artefato de auditoria.

---

## 8. Registro de atualização

| Data | Alteração |
|---|---|
| 2026-11-02 | Primeira matriz baseada em inspeção estática, execução de testes e benchmarks locais. |


---

## 6. Atualização de evidências após M1 — 2026-11-02

A atualização M1 não reduz artificialmente o total de critérios parciais/não conformes. Ela registra o que foi demonstrado no laboratório controlado e preserva as lacunas sistêmicas que continuam abertas.

| Critério | Status mantido | Evidência nova de M1 | Lacuna remanescente |
|---|---|---|---|
| ARC-08 — Telemetria padronizada | **P** | Snapshot Rust/WASM agora serializa os nove campos camelCase públicos; Bridge valida tipos, finitude, contadores e hash; tempos medidos com relógio monotônico. Testes Rust/Bridge cobrem o contrato. | Falta schema versionado e cobertura contratual de telemetria para todas as capabilities/módulos exigidos pela norma. |
| ARC-17 — Baseline reproduzível | **P** | M1 registra ambiente, runtime, workload, 2 warmups, 10 amostras, mediana/p95, hash e buffers RGBA/PNG para TS e WASM. | Tauri nativo, GPU/WebView, IPC, cold startup e budget automático ainda não foram medidos/integrados. |
| ARC-18 — Golden/hash | **P** | M1 obteve paridade byte a byte em 1.024×768: 786.432 pixels, zero bytes/pixels divergentes, delta máximo 0, inclusive na camada isolada. Hash RGBA TS e WASM idêntico. | Comparator continua executado no laboratório M1; falta incorporá-lo ao P5/judge como gate automático por capability e persistir seu verdict. |
| ARC-20 — Persistência de relatórios P5 | **P** | M1 persiste logs de gates, benchmark JSON, goldens RGBA/PNG, checksums e relatórios de paridade na pasta versionável de evidências. | A persistência ainda é manual/laboratorial; o runner de produção não cria automaticamente um diretório imutável por execução. |
| ARC-21 — Congelamento de baseline | **P** | M0 permanece imutável (37/37 SHA-256 conferidos). M1 preservou status/diff/checksums pré-alteração e registrou nova evidência de execução. | Ainda faltam baseline comparável de Tauri empacotado e validação física de tablet. |
| ARC-26 — Type-check | **NC** | M1 removeu os erros de declaração de `getWasmMemory` e dois erros de nulabilidade `Rect` na fronteira. | `npm run lint` ainda falha com 29 diagnósticos: 28 em fixtures/tipos legados de `src/engine/engine-arccc.test.ts` e um literal `select` incompatível em `src/ui/core/canvas-viewport/index.tsx:508`. |
| ARC-27 — Testes Node/TS | **C** | `npm run test`: 43/43 passaram após as regressões de LUT e contrato Bridge. | Manter gate contínuo e expandir cobertura de cenários. |
| ARC-28 — Testes Rust | **C** | `npm run engine:test`: 21/21 passaram (2 testes novos de telemetria + 19 de fundação). | Manter gate contínuo e ampliar testes de integração da fachada. |
| ARC-29 — Compilação Tauri | **C** | `cargo check --manifest-path src-tauri/Cargo.toml`: exit code 0 após as alterações. | Compilação não substitui teste funcional da UI/host nem pacote desktop. |
| ARC-30 — Build web | **C** | `npm run build`: exit code 0; bundle JS 646,37 kB (alerta de tamanho acima de 500 kB). | Preservar build verde; investigar divisão somente com profiling/benchmark. |

**Contagem consolidada mantida:** 4 C, 10 P, 16 NC, 2 NV (32 critérios). A correção de pixel parity em um workload não equivale à homologação ARCcC integral nem prova o runtime desktop. A escolha de ownership/cutover permanece suspensa até a prova de estado único em uma fatia vertical Tauri.

---

## 7. Evidências M2 — autoridade única do Engine no Tauri — 2026-11-02

M2 executou npm run desktop:build com exit code 0 e iniciou o executável gerado. O host registou AppState ready, RunEvent::Ready e criação/foco da janela main; o log termina com eventos de fecho normais e sem panic. Isto é evidência de build, empacotamento e smoke de arranque, não prova de interação funcional UI↔Engine.

A auditoria estática reproduzível (reports/m2/M2-2026-11-02/M2-static-authority-audit.mjs e JSON) confirmou 14/14 verificações. Foi confirmada a construção de uma instância Engine local pela UI e outra no AppState do host, com estados iniciais diferentes. O viewport e os controlos UI chamam o cliente local; os comandos nativos de stroke/Undo/Redo permanecem sem chamadas na UI. O adaptador TauriDesktopBridge não tem consumidor em src/ui. O host também não expõe operações de lifecycle de documento e leitura de pixels necessárias para a UI operar integralmente sobre AppState.

**ARC-12 permanece NC, sem promoção de status.** Não foi executada uma fatia vertical com stroke, cancelamento, Undo/Redo, guardar/reabrir e igualdade de hash entre UI e host. A porta de debugging WebView2 não ficou disponível nesta sessão e não foi possível inspecionar o estado JavaScript interno.

A conclusão de M2 é que a integração não pode ser fechada ligando apenas os comandos nativos existentes. É necessário decidir, através de um spike comparável e antes de ADR/cutover, se a única autoridade será WASM no WebView com Tauri como serviço de plataforma, ou Rust no host com uma Bridge assíncrona e contrato completo de estado/documento/pixels. A decisão deve ser baseada em medições de fluxo integral e paridade, não em cargo check ou no facto de o instalador compilar.

Artefactos e limites completos: reports/m2/M2-2026-11-02/M2-RESULTS.md.

---

## 8. Evidências M2.1 — runtimes, WebView e IPC Tauri — 2026-11-03

M2.1 acrescenta evidência para ARC-09, ARC-12, ARC-17, ARC-18, ARC-20, ARC-21 e ARC-26, sem promover nenhum status.

| Critério | Status mantido | Evidência M2.1 | Lacuna remanescente |
|---|---|---|---|
| ARC-09 — Fonte única de verdade | **NC** | O WebView real observou três owners/caminhos: singleton UI em TypeScript fallback, bridge WASM criada depois do bootstrap e Engine Rust no AppState. A mesma imagem RGBA foi obtida nos três. | A igualdade de pixels não elimina ownership separado. Os handlers reais da UI ainda não usam o owner host; o singleton e o host continuam instâncias distintas. |
| ARC-12 — UI e host partilham uma única instância | **NC** | Duas sessões desktop provaram invoke real para o AppState, stroke em batch e readback binário de 3 MiB, com zero bytes divergentes em relação a WASM. | A sonda usou comandos temporários; CanvasViewport não foi redirecionado. Falta lifecycle IPC/UI completo e owner único mutável. |
| ARC-17 — Baseline reproduzível | **P** | Duas sessões WebView2 empacotadas, cada uma com 2 warmups + 10 medições, mediana/p95 e amostras persistidas; medidos A0 TS, A1 WASM, batch nativo, chunks e readback. | Ordem A0→A1→B foi fixa; burst sem timings físicos; sem stylus físico, scheduler real de frames ou upload GPU/dirty-region. Falta integrar ao P5 e aumentar sessões/randomização. |
| ARC-18 — Golden/hash imutável | **P** | A0 TS, A1 WASM e B Rust host produziram 3.145.728 bytes RGBA iguais; zero bytes/pixels divergentes; SHA-256 e9079d4312a5cf7df965070cd7e8b3e799dc2e1dc0d17f7ada2ef49ef9fe62dc; hash 04875c77. Cancel/Undo/Redo/export/close/reopen também passaram nos harnesses diretos das fachadas. | Comparador e gates continuam no laboratório M2.1; lifecycle não foi executado integralmente por IPC com handlers reais UI. Integrar goldens ao judge. |
| ARC-20 — Persistência P5 | **P** | JSON de duas sessões, séries brutas, RGBA, .lumen, logs, script comparador, agregação e manifestos SHA-256 persistidos em reports/m2/M2.1-2026-11-03/. | Persistência é gerada por harness temporário; o runner P5 de produção ainda não cria automaticamente estes pacotes. |
| ARC-21 — Congelamento de baseline | **P** | M2.1 salvou snapshots prévios, diffs, status e hashes; M0/M1/M2 continuam congelados e M2.1 tem duas sessões com artefactos verificáveis. | Falta baseline em hardware de caneta e benchmark integrado com GPU/dirty regions e produção UI após correção de bootstrap. |
| ARC-26 — Type-check | **NC** | Após excluir apenas as cópias arquivadas prechange-files/** do tsconfig, npm run lint voltou ao baseline conhecido de 29 diagnósticos; não surgiram erros novos da sonda. | Os 29 diagnósticos reais permanecem. A exclusão impede que snapshots de evidência com imports relativos incompletos entrem no programa TypeScript; não exclui código/testes ativos nem resolve os erros. |

**Descoberta nova de inicialização:** o singleton de produção é criado como typescript-fallback enquanto getWasmMemory() ainda é null; 63,8–67,3 ms depois, o módulo WASM está disponível e uma bridge nova passa a selecionar rust-wasm. A ordem de importação faz com que o singleton não beneficie da inicialização tardia. Este comportamento deve ser corrigido e testado num milestone próprio, antes de comparar A0/A1 como alternativas finais.

**Custo do IPC:** nas duas sessões, batch integral teve mediana combinada 17,55 ms (p95 21,64 ms); uma chamada por amostra teve 167,40 ms (p95 242,34 ms). Chunks de 2/4/8/16 tiveram medianas combinadas 123,60/61,75/40,75/30,05 ms. Leitura integral de pixels (3 MiB) teve medianas por sessão 28,9–29,0 ms. Estes resultados sustentam batching assíncrono e transporte incremental como requisitos de B, mas ainda não provam a cadência/latência com stylus real.

**Contagem consolidada mantida:** 4 C, 10 P, 16 NC, 2 NV (32 critérios). Nenhum critério de ownership/cutover foi promovido.

---

## 9. Evidências M2.2 — ordem do bootstrap WASM — 2026-11-03

M2.2 altera apenas a ordem de carregamento da UI. O entrypoint espera a tentativa de initWasm() terminar antes de importar App.tsx; se a inicialização falhar, o módulo UI continua a carregar e o EngineBridgeClient pode selecionar o fallback TypeScript.

| Critério | Status mantido | Evidência M2.2 | Lacuna remanescente |
|---|---|---|---|
| ARC-09 — Fonte única de verdade | **NC** | O singleton UI agora seleciona rust-wasm no WebView empacotado; a prova veio de uma chamada IPC real, após o singleton ter sido construído. | AppState ainda mantém uma instância Rust independente. A correção do bootstrap não remove o owner concorrente. |
| ARC-12 — UI e host partilham uma única instância | **NC** | A UI deixou de ficar inadvertidamente em TS fallback; a bridge de produção usa WASM. | O host continua com Engine Rust separado, e os handlers reais de CanvasViewport ainda chamam o singleton WebView. Falta decidir e implementar um único owner. |
| ARC-27 — Testes Node/TS | **C** | npm run test: 46/46 passaram, incluindo três novos testes de ordem/fallback do bootstrap. | Manter cobertura e acrescentar teste de integração de runtime na CI. |
| ARC-30 — Build web | **C** | npm run build: exit code 0; o import dinâmico separa o chunk index (237,41 kB) do chunk App (410,19 kB). | Preservar e medir regressões futuras; não confundir divisão automática do grafo com decisão de otimização de bundle. |
| ARC-32 — Pacote desktop | **C — build verificado** | npm run desktop:build: exit code 0 após remoção do comando temporário de diagnóstico; o WebView empacotado foi usado para verificar que o singleton seleciona WASM. | A conformidade funcional global do desktop continua condicionada ao owner único, ciclo de vida completo, hardware de caneta e IPC/dirty-region integrado. |

**Prova de runtime:** reports/m2/M2.2-2026-11-03/webview-bootstrap-runtime.json contém runtimeSelectedByProductionStudioBridgeSingleton: rust-wasm, registado pelo host depois de a bridge real de produção ter sido construída.

**Integridade:** main.rs e bridge-client/index.ts foram restaurados aos snapshots pré-M2.2 depois da prova IPC; o comando de diagnóstico não permanece no código de produção. Os únicos novos ficheiros funcionais são src/wasm-bootstrap.ts e src/bridge/wasm-bootstrap.test.ts, além da alteração intencional em src/main.tsx.

**Contagem consolidada mantida:** 4 C, 10 P, 16 NC, 2 NV (32 critérios). ARC-09 e ARC-12 permanecem NC; não houve ADR nem cutover de runtime.

---

## 9. Evidências M2.3 — frame batching e dirty-region — 2026-11-03

M2.3 comparou Rust/WASM no WebView com Rust no host Tauri em duas sessões empacotadas WebView2, com ordem invertida entre sessões, 2 warmups e 10 medições por runtime/sessão, 120 amostras a alvo de 8 ms e batches drenados por requestAnimationFrame. A instrumentação inicial detetou e corrigiu uma retransmissão indevida de dano integral no primeiro frame nativo; os dois relatórios preliminares são preservados e excluídos do agregado final. Após correção, o primeiro frame nativo transmitiu 131.072 bytes (128 KiB) em ambas as sessões.

O agregado final contém 20 medições por runtime: 2.400 amostras processadas por runtime, zero perdas, sequência preservada, backlog máximo 2 no host, IPC por frame com p50 3,10 ms/p95 5,19 ms e espera de fila p95 16,10 ms. O wall-time mediano foi 1.091,45 ms para WASM e 1.068,20 ms para host (2,13% inferior no host); o p95 foi 1.110,52 ms e 1.106,98 ms, respetivamente. O ganho agregado é pequeno e não determina o runtime definitivo.

WASM e host obtiveram paridade RGBA exata nos dois runs: zero bytes/pixels divergentes, SHA-256 e9079d4312a5cf7df965070cd7e8b3e799dc2e1dc0d17f7ada2ef49ef9fe62dc. Cancelamento, Undo, Redo, exportar .lumen, gravar, fechar, ler, reimportar e comparar hash foram aprovados em ambos os owners isolados.

**ARC-09 permanece NC. ARC-12 permanece NC.** M2.3 prova que o host Rust com frame batching/dirty-region é um candidato tecnicamente viável; não prova um owner único em produção. A sonda usou producer sintético, canvas WebGL isolado e dois owners independentes; os handlers reais do CanvasViewport não foram redirecionados e não houve stylus físico. Não se declara ADR nem cutover. A próxima prova deve integrar um único owner mutável aos handlers reais de input e viewport, com lifecycle completo e medição de frame-feedback.

Os artefactos, limitações e interpretação encontram-se em reports/m2/M2.3-2026-11-03/M2.3-RESULTS.md e M2.3-AGGREGATE.json.

---

## 10. Evidências M2.4 — handlers do CanvasViewport e feedback WebGL2 — 2026-11-03

M2.4 integrou a normalização e o encaminhamento de input no `CanvasViewport` real. O filtro espacial de 0,25 px foi removido: todas as amostras coalesced são encaminhadas, incluindo movimentos subpixel e alterações de pressão sem mudança de coordenada. O evento principal é acrescentado quando contém informação diferente da última amostra coalesced. `lostpointercapture` agora utiliza o mesmo caminho de cancelamento do stroke. A pressão-base do mouse foi preservada em 0,75; toque e caneta mantêm os fallbacks anteriores. Foi corrigido também o literal do ramo de ferramenta para `selection`, conforme o tipo público.

A prova de integração executou o bundle Vite de produção em Chrome 156, servido localmente. O teste encontrou o CanvasViewport React e a Bridge reais, selecionou `rust-wasm` e encaminhou eventos sintetizados através dos handlers de produção. Foram aprovadas **14/14 verificações**: pointerdown/move/up; três amostras coalesced mais o evento principal; deltas X/Y subpixel de aproximadamente 0,105882 px; amostra de pressão alterada na mesma posição; pressão e tilt; pixels alterados; uma chamada `texSubImage2D` durante o stroke; Undo/Redo; export, close/reopen; pointercancel e lostpointercapture. Não houve erros de página. O buffer RGBA de 3.145.728 bytes restaurou o SHA-256 committed após Redo e após reabertura.

| Critério | Status mantido | Evidência M2.4 | Lacuna remanescente |
|---|---|---|---|
| ARC-09 — Fonte única de verdade | **NC** | O bundle de produção usa Rust/WASM como runtime do singleton da UI e o ciclo da sessão browser utiliza uma única Bridge/Engine. | A aplicação Tauri ainda mantém uma instância Rust independente em AppState. A prova Chrome não hospeda o processo Tauri e não demonstra uma única autoridade para a sessão desktop. |
| ARC-12 — UI e host partilham uma única instância | **NC** | Handlers reais do CanvasViewport, Bridge WASM real e renderer WebGL2 real processaram o ciclo de stroke e documento. | A sessão foi browser Chrome isolado, não WebView2 empacotado. O caminho Tauri host não recebeu os handlers UI; falta Bridge host assíncrona e um único owner na sessão desktop. |
| ARC-13 — Hardware físico de caneta | **NC** | Pressão, tilt e movimento subpixel foram encaminhados por PointerEvents sintetizados. | Não houve caneta física; pressão real, azimuth, identificação de dispositivo e latência de hardware continuam sem prova. |
| ARC-26 — Type-check | **NC** | O diagnóstico no CanvasViewport sobre `select` desapareceu após a correção para `selection`. | `npm run lint` continua com 28 diagnósticos, todos em fixtures/tipos legados de `src/engine/engine-arccc.test.ts`. |
| ARC-27 — Testes Node/TS | **C** | `npm test`: 51/51 passaram, incluindo 5 testes novos de pointer input. | Manter gate contínuo e acrescentar execução destes testes à CI. |
| ARC-30 — Build web | **C** | `npm run build`: PASS, 1.723 módulos; bundle App 410,59 kB. | Preservar build verde e investigar tamanho somente com profiling e orçamento explícito. |
| ARC-32 — Pacote desktop | **C — build verificado** | `npm run desktop:build`: PASS; executável release, MSI e NSIS gerados. | O teste automatizado M2.4 não foi executado no WebView2 empacotado; a integração de input no desktop e a validação com caneta física continuam pendentes. |

**Limite de instrumentação WebView2:** `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS` não foi refletido nos argumentos do processo WebView2. Por isso a integração automatizada utilizou o bundle de produção em Chrome, não o WebView2 empacotado. A compilação e o empacotamento Tauri passaram independentemente dessa limitação.

**Integridade:** snapshot pré-alteração de 11 arquivos. Nove permaneceram byte a byte iguais; somente `src/ui/core/canvas-viewport/index.tsx` e `package.json` têm alterações intencionais. Nenhum código Rust do Engine ou `src-tauri/src/main.rs` foi alterado nesta etapa. HEAD permanece `3cfe1d39f46de33276f5693e95f785d46dc213fc`; sem staging, commit, reset ou push.

**Contagem consolidada não promovida:** 4 C, 10 P, 16 NC, 2 NV (32 critérios). ARC-09/12 permanecem NC. M2.4 não regista ADR nem cutover de runtime.

Artefactos completos: `reports/m2/M2.4-2026-11-03/M2.4-RESULTS.md`, `M2.4-CHROMIUM-PRODUCTION-UI-RESULT.json`, `M2.4-BUILD-ARTIFACTS.json` e `M2.4-FINAL-CHECKSUMS.csv`.


---

## 11. Evidências M2.4b — Native Engine Session protocol v1 — 2026-11-03

M2.4b adicionou uma sessão nativa única a `AppState`, serializada por `Mutex<NativeEngineSession>`. Os antigos comandos de mutação independentes (`native_begin_stroke`, `native_continue_stroke`, `native_end_stroke`, `native_undo`, `native_redo`) foram retirados do handler. O caminho candidato é agora `native_session_bootstrap`, `native_session_frame` e `native_session_export_lumen`; mutações passam por uma sequência de frame validada, e export é uma leitura ordenada no mesmo owner/Mutex.

O protocolo v1 utiliza magic `A4FR`, cabeçalho binário fixo de 64 bytes, sessionId, sequência monotónica, stateRevision, renderRevision, documentGeneration, snapshot JSON e payload RGBA8 opcional. Os pedidos têm no máximo 64 operações e 512 amostras por frame. O decoder valida versão, flags, comprimento dos payloads, dimensões, retângulos e concordância do snapshot. O cliente mantém fila FIFO, não repete mutações automaticamente após falha ambígua e exige `resynchronize()` com full RGBA snapshot do mesmo owner.

| Evidência | Resultado |
|---|---:|
| Testes Rust da sessão/lifecycle | 7/7 |
| Testes Rust de dirty-region copy | 3/3 |
| Teste Rust full-buffer copy | 1/1 |
| Testes TS protocol/client | 14/14 |
| Suíte Node/TypeScript | 65/65 |
| `cargo check` | PASS |
| Vite production build | PASS, 1.725 módulos |
| Tauri release + MSI + NSIS | PASS |
| Startup smoke / WebView2 | PASS — janela responsiva e evento Ready |
| Type-check | 28 diagnósticos legados em `src/engine/engine-arccc.test.ts` |
| `git diff --check` | PASS |

O lifecycle host criou documento, executou stroke, exportou `.lumen`, fechou e reimportou o pacote; o hash RGBA committed antes/depois foi idêntico. A prova de dirty region usa documento 512x512 para que o alinhamento de 128x128 do compositor produza uma atualização menor que o canvas inteiro.

**Inventário da migração:** a inspeção direta de `EngineBridgeClient` encontrou 70 métodos públicos. O protocolo atual cobre o fluxo crítico de stroke/cancel/undo/redo, lifecycle, import/export, preset básico, cores principais, papel e simetria. Não cobre ainda todas as mutações de layers/groups, seleção, operações de imagem, dinâmica/calibração de brush, color space/ICC, thumbnails, eyedropper, active-stroke catch-up/telemetry e subscriptions de estado/damage. Transformações de coordenadas do viewport permanecem responsabilidade local da UI.

| Critério | Status mantido | Evidência M2.4b | Lacuna |
|---|---|---|---|
| ARC-09 — fonte única de verdade | **NC** | Existe um `NativeEngineSession` único no AppState Tauri e a mutação host tem sequência/revisão. | UI ainda usa `studioBridgeInstance`/WASM. A sessão desktop continua sem cutover; dois owners independentes permanecem no processo da aplicação. |
| ARC-12 — UI e host partilham uma instância | **NC** | Comandos Tauri e binary `Response` compilam; WebView2 inicia e recebe Setup/Ready. | Não foi executado ainda um round-trip real `invoke(native_session_bootstrap/frame/export)` pelo WebView2, nem os handlers CanvasViewport foram migrados. |
| ARC-27 — testes Node/TS | **C** | 65/65 passaram, incluindo protocol/client, fila FIFO e resync. | Manter o gate na CI. |
| ARC-30 — build web | **C** | Vite build PASS, 1.725 módulos. | Manter build reproduzível. |
| ARC-32 — desktop | **C — build/startup** | EXE, MSI, NSIS e smoke WebView2 passaram. | Round-trip dos novos comandos IPC e input físico continuam pendentes. |
| ARC-13 — hardware físico | **NC** | Não houve teste com stylus nesta etapa. | Pressão/tilt/azimuth e latência de dispositivo real pendentes. |

O build de release gerou:
- EXE: SHA-256 `AC0259F3E7AA8B9D47EEA36E4A45AA24EA6CA584BF3A720976FA6AE966AC6EFB`.
- MSI: SHA-256 `72FAF4868AB7450E55607B9E356F95A71AA6A465820FB17FCF397FD857316A96`.
- NSIS: SHA-256 `7538E0E7CC4B8CA49E18B5F0EE450503B47E6ABA7B38306749D6161F72983F9C`.

**Contagem de conformidade não promovida:** a soma consolidada anterior permanece 4 C, 10 P, 16 NC e 2 NV. ARC-09/12 permanecem NC. M2.4b não regista ADR nem runtime cutover.

Artefactos completos: `reports/m2/M2.4b-2026-11-03/M2.4b-RESULTS.md`, `M2.4b-AGGREGATE.json`, `M2.4b-BUILD-ARTIFACTS.json`, `M2.4b-SMOKE-RESULT.json`, `M2.4b-FINAL-CHECKSUMS.csv`.
