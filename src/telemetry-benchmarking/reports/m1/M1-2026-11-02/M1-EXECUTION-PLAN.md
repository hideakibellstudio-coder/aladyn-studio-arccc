# M1 — Plano de execução e critérios de saída

**Data:** 2026-11-02  
**Referência imutável:** `reports/baselines/M0-2026-11-02/`  
**HEAD de entrada:** `3cfe1d39f46de33276f5693e95f785d46dc213fc`

## Regras de execução

1. M0 não será modificado. Todos os resultados, scripts, logs e checksums novos ficam nesta pasta M1.
2. O estado inicial do workspace, o diff pré-existente dos arquivos-alvo, os SHA-256 e as cópias dos quatro artefatos WASM foram preservados antes das alterações.
3. As modificações serão cirúrgicas. Os 12 arquivos rastreados já modificados na entrada do M0 e as mudanças do repositório pai não serão descartados, resetados, adicionados ao stage ou commitados.
4. Nenhuma decisão de runtime autoritativo ou cutover será tomada neste ciclo.
5. Nenhum desvio de paridade será declarado aceitável sem uma política explícita e evidência de causa.

## Escopo M1.1 — Integridade da telemetria

- Fazer a serialização Rust produzir exatamente o contrato público TypeScript em camelCase.
- Validar os dados recebidos da WASM na Bridge; payload incompatível deve falhar explicitamente, sem propagar `undefined`.
- Substituir tempos constantes/sentinelas por medição monotônica do processamento de stroke e da composição.
- Medir no relógio do runtime: `performance.now()` no WASM e `Instant` no host nativo.
- Preservar resolução submilissegundo no registro Rust; comparar com a precisão do fallback TypeScript.
- Adicionar testes Rust de serialização e testes de integração Bridge sobre o artefato WASM gerado.

### Critérios de aceite

- Os nove campos obrigatórios são emitidos em camelCase, com tipos e valores finitos.
- Não aparecem chaves snake_case no JSON público da telemetria.
- Não há tempos artificiais fixos de `0,05 ms` no caminho de stroke/composição.
- Um stroke com dabs reporta processamento maior que zero; uma composição medida reporta duração real não negativa.
- `npm run engine:test`, `npm run test`, `npm run lint` e build WASM são executados e registrados; falhas preexistentes são diferenciadas das regressões.

## Escopo M1.2 — Diagnóstico causal da paridade de pixels

- Preservar os buffers dourados do M0 como referência.
- Verificar as conversões sRGB/linear de TypeScript contra as funções expostas pela WASM em toda a tabela discreta, além de pontos de fronteira.
- Correlacionar os resultados da sonda com a região de divergência do M0 (RGB, sem diferença alfa, limitada à região do traço).
- Inspecionar apenas os caminhos matemáticos apoiados pelos resultados da sonda: precisão float32/float64, arredondamento, composição e cobertura.
- Só alterar rasterização/composição quando um teste mínimo reproduzir a divergência e identificar a operação responsável.

### Critérios de aceite

- Hipótese confirmada ou descartada por teste reproduzível, não por aparência.
- Cada correção potencial tem caso mínimo e teste de regressão.
- O benchmark integral é repetido; o resultado permanece comparado ao M0, sem sobrescrever os goldens congelados.
- Paridade exata e tolerância perceptual permanecem resultados distintos; nenhuma tolerância é introduzida tacitamente.

## Fora do escopo deste ciclo

- Escolher TS, WASM ou Tauri como runtime único.
- Reorganização ampla de módulos, monólitos, imports ou UI.
- Migração de estado do Engine para Tauri.
- Testes de tablet físico ou aprovação de input Win32.
- Aceitar o ganho de wall time do M0 como evidência suficiente de superioridade do WASM.

## Artefatos

- `M1-PRECHANGE-CHECKSUMS.csv`: hashes dos arquivos-alvo antes da alteração.
- `M1-initial-workspace-status.txt`: estado inicial do workspace.
- `M1-prechange-target-diff.patch`: diff dos arquivos-alvo que já estavam modificados.
- `prechange-wasm/`: cópias exatas dos bindings e binário WASM de entrada.
- Relatórios, scripts e logs adicionais serão gravados nesta pasta.
