# Brush Material Polishing

## Escopo e ordem

Esta trilha trata dos materiais nativos Rust, sempre medindo a implementação de produção por BrushEngine e BrushMaterialSession. Smudge e Blur ficam fora das próximas alterações: foram validados na etapa anterior e passam a ser referências funcionais.

Inventário inicial da cobertura nativa antes desta trilha:

| Material | Testes próprios encontrados | Observação inicial |
|---|---:|---|
| Standard | 0 | Pincel-base; cobertura, LUT, ledger e alpha |
| Pencil | 0 | Resposta de grafite, pressão e papel |
| Inker | 0 | Deposição de tinta |
| Eraser | 0 | Remoção de alpha |
| Marker | 1 | Apenas resposta derivada dos sensores |
| Watercolor | 8 | Resposta de sensores, alpha-lock, cobertura, fringe e granulação |
| Oil Impasto | 6 | Depleção e integração raster |
| Swept Oil | 14 | Geometria, continuidade, viscosidade, pickup e ciclo |

### Primeira sessão: Standard / Airbrush

O Standard foi escolhido primeiro por ser o material-base e por concentrar a lei de saturação da cobertura por stroke. A inspeção de código encontrou duas oportunidades concretas e uma falha de saída:

1. A LUT de queda com 512 entradas era recalculada em todos os dabs, embora a sessão persistente normalmente reutilize raio e dureza.
2. A consulta do StrokeInkLedger e a obtenção do tile mutável ocorriam dentro do loop por pixel.
3. Em cobertura menor que meio byte, o alpha podia quantizar para zero mantendo RGB não zero no pixel transparente.

#### Correção de alpha

Foi reproduzida uma deposição com cobertura sub-byte no raster nativo: o pixel saía com alpha zero e RGB do pigmento. A canonicalização agora ocorre depois da escrita e da quantização: quando o byte alpha é zero, os três canais RGB também são zerados.

#### LUT cacheada

StandardMaterial agora armazena a chave (radius.to_bits(), hardness.to_bits()). A LUT é reconstruída somente quando um destes valores muda. Não houve mudança matemática.

Comparação da mediana do baseline nos cinco cenários, antes de cachear LUT e após cache:

| Versão | Mediana |
|---|---:|
| Antes do cache | 3,0693 ms |
| LUT cacheada | 3,0333 ms |

O ganho medido foi pequeno (1,17%) e permanece uma melhoria secundária; a motivação principal é evitar trabalho repetido quando a sessão mantém o mesmo raio e dureza.

#### Cache por tile do ledger e do canvas

O raster agora resolve e mantém uma referência ao plano de ledger e ao tile mutável durante cada segmento de tile. A criação continua lazy: regiões da caixa delimitadora que não recebem pixels não criam plano nem tile. A equação de cobertura é compartilhada pelos modos com e sem ledger:

    headroom = max(ceiling - previousCoverage, 0)
    delta = headroom * flow * falloff * grain
    newCoverage = clamp(previousCoverage + delta, 0, ceiling)

Isso preserva o comportamento anterior do caminho direto sem ledger; ele continua aplicando o flow do preset. O teste direct_fallback_applies_preset_flow_to_a_fresh_pixel impede que os caminhos com e sem ledger divirjam nessa regra.

#### Testes Standard adicionados

- stroke_coverage_approaches_but_never_exceeds_opacity_ceiling
- sub_byte_deposit_does_not_leave_rgb_in_a_transparent_pixel
- end_of_stroke_releases_all_ledger_planes
- zero_flow_is_a_no_op_without_allocating_canvas_tiles
- direct_fallback_applies_preset_flow_to_a_fresh_pixel
- direct_fallback_canonicalizes_rgb_when_alpha_rounds_to_zero

#### Benchmark Release

O benchmark foi ampliado para executar Standard com o StrokeInkLedger real, além de Smudge e Blur. Matriz: 5 cenas, 9 variantes por material, 1 aquecimento e 5 execuções medidas por caso (135 linhas de resultado). As variantes Standard isolam dureza, fluxo, textura cold-press, espaçamento e diâmetro.

Artefatos:

- artifacts/material-raster-standard-baseline/: primeira linha de base, antes da canonicalização de alpha.
- artifacts/material-raster-standard-canonical/: alpha corrigido.
- artifacts/material-raster-standard-lut-cache/: cache da LUT.
- artifacts/material-raster-standard-tile-cache/: cache por tile.
- artifacts/material-raster-standard-tile-cache-repeat/: repetição independente da versão com cache por tile.

Comparação byte a byte entre a versão com LUT cacheada e a versão com cache por tile:

| Material | Buffers idênticos | Diferenças |
|---|---:|---:|
| Standard | 45/45 | 0 |
| Smudge | 45/45 | 0 |
| Blur | 45/45 | 0 |
| Total | 135/135 | 0 |

As duas execuções Release da versão com cache por tile também produziram 135/135 buffers idênticos. Nas duas execuções: falhas de determinismo = 0, RGB residual em pixels transparentes = 0, invariantes de campo uniforme de Smudge/Blur = PASS.

#### Desempenho

Medianas do baseline Standard sobre os cinco cenários:

| Estado | Mediana |
|---|---:|
| LUT cacheada, antes do cache por tile | 3,0333 ms |
| Cache por tile, Release 1 | 1,9700 ms |
| Cache por tile, Release 2 | 2,0231 ms |

A segunda execução independente ficou 2,70% acima da primeira, variação observada entre execuções. Contra a linha de base com LUT cacheada, a segunda execução ficou 33,3% mais rápida. Este ganho se manteve muito acima da oscilação entre as duas execuções do candidato.

Medianas por variante Standard na segunda execução:

| Variante | Mediana |
|---|---:|
| Baseline | 2,0231 ms |
| Soft airbrush | 1,9779 ms |
| Transição de dureza (0,49) | 2,0658 ms |
| Hard tip | 2,0409 ms |
| Flow baixo | 2,0359 ms |
| Flow máximo | 2,0143 ms |
| Cold-press | 2,1906 ms |
| Espaçamento denso | 3,9174 ms |
| Diâmetro grande | 5,0880 ms |

O custo do ledger no cenário medido permaneceu em 2 planos por stroke, isto é, 393.216 bytes (384 KiB), antes de end_stroke. Esse valor deve ser acompanhado nos cenários de canvas e pincel maiores; não foi reduzido por esta otimização.

### Gates após a sessão Standard

- cargo test --features material-profiling: 92/92 (57 unitários + 32 fundação + 3 trajetória).
- cargo test padrão: 91/91 (56 unitários + 32 fundação + 3 trajetória).
- cargo check --lib: aprovado.
- cargo check --example smudge_blur_benchmark --features material-profiling: aprovado.
- rustfmt --check em standard.rs e no exemplo de benchmark: aprovado.
- git diff --check: aprovado.

Avisos não alterados nesta sessão: Cargo identifica serde-wasm-bindgen como dependência não utilizada no manifesto; Git avisa que arquivos modificados com LF serão normalizados para CRLF em uma próxima escrita. Não foi feita formatação global de outros arquivos.

## Próximo candidato: Pencil

A inspeção de fonte identificou um desvio verificável entre a implementação nativa e a referência TypeScript:

- A referência força textureStrength a pelo menos 0.35 para manter o dente do papel.
- O Rust usa o fallback charcoal-tooth quando o ID da textura é none, mas conserva texture_strength = 0; nesse caso o sampler devolve modulação neutra e o dente desaparece.
- As respostas de contato também diferem: a referência usa penetration² * (3 - 2 * penetration) e modulação de flocos na borda; o Rust usa contato linear e adiciona ruído à altura efetiva.

Essas diferenças são hipóteses de comportamento a medir, não instruções para copiar o TypeScript automaticamente. A próxima sessão deve caracterizar pressão, dureza do grafite, força de textura, dente do papel, conservação de traço, alpha e custo por dab com um benchmark próprio antes de escolher a arquitetura.

Depois de Pencil, a ordem inicial é Marker, Watercolor, Inker e Eraser. Oil/Swept Oil ficam em uma trilha posterior de acabamento porque já têm cobertura de teste mais ampla.


## Segunda sessão: Pencil

### Referência e decisões de comportamento

A referência foi consultada somente no código-fonte de `pencil-material.ts`. A comparação identificou três diferenças de modelo avaliadas nesta sessão:

1. O Rust adicionava ruído à altura do papel em toda a área do dab; a referência aplica flocos determinísticos somente na borda externa.
2. O contato da fibra no Rust era linear; a referência usa smoothstep para modelar a transição de penetração do grafite.
3. O Rust repetia consultas ao ledger e ao grid por pixel; a referência resolve o plano do ledger e o buffer do tile uma vez por tile.

Foi preservada uma decisão já presente no worktree antes desta sessão: `textureStrength = 0` significa desativar o dente do papel, mesmo quando o ID `none` seleciona `charcoal-tooth` como fallback. Não foi reintroduzido o piso de 0.35 da referência, porque isso anularia o controle explícito de textura zero.

### Alterações implementadas

- Contato com a fibra usa `penetration² × (3 − 2 × penetration)`, mantendo pressão, dureza do grafite, limite de escuridão, forma da ponta e textura como controles distintos.
- A modulação de flocos usa ruído determinístico com seed 719 somente quando `normDistSq > 0.60`; a região interna do traço continua governada pelo contato com o papel.
- A pressão efetiva usa o valor limitado a [0, 1].
- O buffer mutável do canvas e o plano do ledger são obtidos uma vez por tile, e continuam lazy: a alocação ocorre somente quando há pixel com deposição válida.
- A regra de fusão `max(previousCoverage, targetCoverage)` foi mantida. Dabs sobrepostos no mesmo stroke não escurecem progressivamente; um novo ledger/stroke pode depositar grafite sobre a passagem anterior.
- Ao reutilizar o plano do ledger, RGB **e alpha-base original** são restaurados antes de compor novamente a cobertura de stroke. Uma regressão encontrada na inspeção final foi corrigida: sem restaurar alpha-base, dabs repetidos em canvas transparente ou semitransparente poderiam aumentar alpha dentro do mesmo stroke. O novo teste confirma que um dab e oito dabs sobre a mesma região transparente produzem tiles RGBA idênticos.
- A decisão pré-existente de respeitar força de textura zero foi mantida sem alteração.

### Testes específicos adicionados

1. `harder_graphite_reduces_the_total_darkness_deposit`
2. `higher_pressure_increases_graphite_deposition`
3. `explicit_zero_texture_strength_disables_even_the_fallback_paper_tooth`
4. `overlapping_dabs_in_one_stroke_use_max_coverage_not_additive_deposition`
5. `overlapping_transparent_dabs_do_not_accumulate_alpha_within_one_stroke`
6. `a_new_stroke_can_build_graphite_on_top_of_a_previous_stroke`
7. `ledger_and_direct_fallback_produce_the_same_color_on_transparent_canvas` — compara também os bytes do tile RGBA completo.
8. `alpha_lock_preserves_existing_alpha_and_does_not_paint_transparent_pixels`
9. `tooth_contact_uses_a_monotonic_smoothstep_curve`
10. `crystalline_flakes_only_modulate_the_outer_perimeter`

### Benchmark e evidência final

O benchmark nativo usa o `BrushEngine` de produção, `BrushMaterialSession` persistente e `StrokeInkLedger` para Pencil. Cada execução mede cinco cenas (linha fina, fronteira de duas cores em ambos os sentidos, campo uniforme e borda transparente), nove variantes e cinco medições depois de um aquecimento. Os parâmetros de grafite, pressão e textura são registrados no JSON.

| Variante | Linha de base (ms) | Candidato final (ms, repetição) | Ganho |
|---|---:|---:|---:|
| Base | 1.0449 | 0.8069 | 22.8% |
| Grafite macio | 1.0511 | 0.8194 | 22.0% |
| Grafite duro | 1.0545 | 0.8119 | 23.0% |
| Pressão leve | 0.7430 | 0.5401 | 27.3% |
| Pressão firme | 1.0857 | 0.8144 | 25.0% |
| Dente de papel baixo | 1.0510 | 0.8246 | 21.5% |
| Dente de papel alto | 1.0463 | 0.8068 | 22.9% |
| Espaçamento denso | 1.3205 | 0.9981 | 24.4% |
| Diâmetro grande | 2.2983 | 1.6943 | 26.3% |

Os tempos são medianas de cinco tempos de cena (cada tempo de cena, por sua vez, é a mediana de cinco repetições). A deriva entre as duas execuções finais ficou entre -1.40% e +2.82%. O ganho observado de 21.5% a 27.3% é muito maior que a variação entre execuções.

**Integridade e equivalência:**
- 180/180 resultados determinísticos em cada matriz final.
- 180/180 hashes RGBA iguais entre as duas execuções finais, incluindo a correção de alpha-base.
- 135/135 hashes de Smudge, Blur e Standard iguais entre a linha de base e o candidato final.
- Zero pixels com RGB residual quando alpha é zero.
- Flat-field e integridade de transparência passaram nas duas matrizes finais.
- O Pencil manteve dois planos de ledger na cena de linha fina: 393,216 bytes (384 KiB).
- Na cena de linha fina, a massa de escurecimento passou de 273,031 para 268,412 (aprox. -1.7%); a resposta de pressão e dureza permaneceu monotônica nos testes e na matriz.

Artefatos finais:
- `artifacts/pencil-characterization-baseline/`
- `artifacts/pencil-polished-final-alpha-fix/`
- `artifacts/pencil-polished-final-alpha-fix-repeat/`

### Validação completa final

- `cargo test --features material-profiling`: 67 testes unitários + 32 de fundação + 3 de trajetória = **102/102**.
- `cargo test`: 66 testes unitários + 32 de fundação + 3 de trajetória = **101/101**.
- `cargo check --lib`: passou.
- `cargo check --example smudge_blur_benchmark --features material-profiling`: passou.
- `rustfmt --check --edition 2021` em `pencil.rs` e `smudge_blur_benchmark.rs`: passou.
- `git diff --check`: passou.

Não houve validação visual dentro do aplicativo nem teste físico com caneta/tablet nesta sessão. O benchmark mede rasterização nativa determinística e não substitui avaliação de sensação de traço em dispositivo real.

### Próximo material

A próxima sessão deve ser **Marker**, seguindo a mesma sequência: caracterização dos controles e estados, teste de integridade de alpha e cobertura, benchmark de variantes, depois escolha das otimizações. Watercolor, Inker e Eraser permanecem na sequência posterior.

## Terceira sessão: Marker

### Referência, estado pré-existente e decisões

A referência foi consultada somente no código-fonte `marker-material.ts`. O arquivo Rust já chegou a esta sessão modificado no worktree, com uma estrutura `MarkerResponse` preexistente que:
- aumenta o alcance com solvente usando fator 0.18 por unidade de wetness;
- reduz a dureza efetiva da borda conforme o solvente aumenta.

Essas decisões preexistentes foram preservadas para não reverter trabalho já feito. A referência consultada usa fator de alcance 0.12 e não acopla wetness à dureza; isso permanece como diferença intencional a reavaliar depois de validação visual. A referência também calcula seção L4 para ponta chisel quando o ID é `chisel` **ou** a roundness é inferior a 0.88. O preset Copic nativo usa roundness baixa, apesar de o ID da ponta não ser explicitamente chisel; o código Rust anterior não tratava essa condição geométrica.

### Problema funcional encontrado

O caminho nativo escrevia o alpha composto mesmo com `alpha_lock = true`. Além disso, pixels transparentes dentro de um tile existente recebiam tinta. O teste de regressão reproduziu o erro com um alpha 0 sendo alterado para 1 durante alpha lock.

A correção:
- ignora pixels cujo alpha-base original é zero quando alpha lock está ativo;
- preserva o alpha original de pixels visíveis nos dois caminhos de composição;
- aplica o mesmo contrato com ledger e no fallback sem ledger;
- restaura RGB e alpha-base originais do ledger antes de compor cobertura sobre dabs subsequentes.

### Alterações implementadas

- A distância normalizada agora usa a seção L4 de chisel quando `tipShapeId = chisel` ou `roundness < 0.88`; isso cobre o Copic padrão.
- A forma chisel é calculada diretamente pela distância superelíptica, sem aplicar uma segunda máscara de ponta sobre a mesma geometria.
- O buffer mutável do canvas e o plano do ledger são obtidos uma vez por tile, com alocação lazy após encontrar deposição válida.
- Alpha lock deixa de pintar pixels originalmente transparentes e não altera alpha dos pixels existentes.
- A regra `max(previousCoverage, strength)` continua impedindo acúmulo exponencial dentro do mesmo stroke; um novo stroke continua aplicando glazing sobre a tinta seca.
- O piso de cor do marcador permanece em 70% do canal de origem para evitar que passagens sucessivas transformem o pigmento em lama escura.
- A resposta preexistente de solvente (alcance 0.18 e amolecimento da borda) e a curva de anel capilar existente foram preservadas. Não foi feita uma alteração especulativa nesses parâmetros sem avaliação visual.

### Testes específicos adicionados

1. `chisel_cross_section_retains_more_diagonal_area_than_euclidean_nib`
2. `marker_solvent_changes_spread_and_softens_edge_without_changing_rim_control`
3. `alpha_lock_preserves_existing_alpha_and_does_not_paint_transparent_pixels`
4. `alpha_lock_direct_fallback_preserves_the_existing_alpha`
5. `transparent_overlaps_reuse_the_original_empty_base_alpha`
6. `overlapping_dabs_in_one_stroke_reuse_the_original_coverage`
7. `a_new_stroke_glazes_the_previous_marker_pass`
8. `capillary_rim_darkening_changes_the_perimeter_but_not_the_core`
9. `higher_solvent_wetness_expands_the_deposition_reach`
10. `marker_dye_floor_prevents_repeated_strokes_from_turning_into_mud`

### Benchmark e evidência final

A matriz foi ampliada para cinco materiais. O Marker usa o preset Copic real, `BrushEngine` de produção, sessão persistente e `StrokeInkLedger`. Cada execução tem cinco cenas, nove variantes e cinco medições após um aquecimento. Os parâmetros de solvente, anel, dureza da ponta e opacidade são registrados no JSON.

| Variante | Linha de base (ms) | Candidato repetido (ms) | Ganho |
|---|---:|---:|---:|
| Base | 2.0569 | 1.8242 | 11.3% |
| Solvente seco | 1.8070 | 1.5745 | 12.9% |
| Solvente alto | 2.5191 | 2.3520 | 6.6% |
| Anel desativado | 2.0502 | 1.8095 | 11.7% |
| Anel forte | 2.0589 | 1.8297 | 11.1% |
| Ponta macia | 2.0835 | 1.9491 | 6.5% |
| Opacidade leve | 2.0518 | 1.8000 | 12.3% |
| Espaçamento denso | 4.0810 | 3.5161 | 13.8% |
| Diâmetro grande | 4.0639 | 3.3953 | 16.5% |

Os tempos são medianas de cinco tempos de cena (cada tempo de cena é a mediana de cinco repetições). A deriva entre as duas execuções candidatas ficou entre 0.10% e 1.36%. O ganho observado de 6.5% a 16.5% é superior à deriva entre execuções.

**Integridade e equivalência:**
- 225/225 hashes RGBA iguais entre as duas execuções candidatas.
- 180/180 resultados de Smudge, Blur, Standard e Pencil ficaram idênticos aos hashes da linha de base.
- Zero pixels com RGB residual quando alpha é zero.
- Nenhuma falha de determinismo.
- Flat-field e transparência passaram nas duas matrizes candidatas.
- O Marker usa dois planos de ledger (384 KiB) no preset padrão e três planos (576 KiB) no diâmetro grande.
- A geometria chisel aumentou a área depositada do preset Copic em relação à linha de base elíptica; a mudança foi coberta por teste geométrico e por saída determinística.

Artefatos:
- `artifacts/marker-characterization-baseline/`
- `artifacts/marker-polished-candidate/`
- `artifacts/marker-polished-candidate-repeat/`

### Validação completa final

- `cargo test --features material-profiling`: 76 testes unitários + 32 de fundação + 3 de trajetória = **111/111**.
- `cargo test`: 75 testes unitários + 32 de fundação + 3 de trajetória = **110/110**.
- `cargo check --lib`: passou.
- `cargo check --example smudge_blur_benchmark --features material-profiling`: passou.
- `rustfmt --check --edition 2021` em `marker.rs` e `smudge_blur_benchmark.rs`: passou.
- `git diff --check`: passou.

Não houve validação visual dentro do aplicativo nem teste físico com caneta/tablet nesta sessão. Em particular, o equilíbrio visual do anel capilar, a expansão por solvente e a sensação da ponta chisel ainda precisam de validação manual no app.

### Próximo material

A próxima sessão deve ser **Inker**, seguindo a mesma sequência de caracterização, testes, benchmark, alterações e repetição independente. Eraser permanece depois de Inker.

## Quarta sessão: Watercolor

### Referência e decisões preexistentes

A referência foi consultada somente no código-fonte watercolor-material.ts. O arquivo Rust já chegou a esta sessão modificado no worktree. Foram preservados o modelo preexistente de resposta dos sensores e o contrato de intensidade de textura, sem substituir esses valores por fórmulas da referência sem validação visual.

O Rust mantém a resposta:
- alcance 1 + water * 0.08 + bleed * 0.16;
- densidade de pigmento 1 - water * 0.35;
- início do falloff 0.85 - bleed * 0.20;
- intensidade de textura limitada a [0, 1], sem impor o mínimo 0.4 da referência.

A referência TypeScript combina água e bleed no fator de alcance, mantém o corpo do wash até 70% do raio e usa uma curva de granulação que deposita mais pigmento nos vales do papel. Essas diferenças no alcance, no perfil do wash e na resposta à textura ficam registradas para uma sessão posterior de calibração visual. Não foram alteradas por intuição nesta etapa.

### Defeito funcional encontrado e corrigido

Os testes reproduziram uma violação de alpha-lock: um pixel originalmente transparente recebeu alpha 3 com alpha-lock ativo. O mesmo erro ocorria tanto com StrokeInkLedger quanto no fallback direto.

A correção:
- ignora pixels cujo alpha-base original é zero quando alpha-lock está ativo;
- preserva o alpha original nos pixels visíveis;
- aplica o mesmo contrato nos caminhos com ledger e sem ledger;
- restaura RGBA-base do ledger antes de compor dabs subsequentes do mesmo traço.

### Alterações implementadas

- O buffer mutável do canvas e o plano do ledger agora são adquiridos de forma lazy uma vez por tile, evitando lookups repetidos por pixel.
- A cobertura por pixel continua usando max(previousCoverage, strength): dabs sobrepostos no mesmo traço não acumulam pigmento indefinidamente; um novo traço continua glazeando a camada anterior.
- A granulação passou a enriquecer os vales do papel e reduzir o depósito nos picos, com amplitude de 0.45 em torno do valor neutro. Quando granulação ou textura estão desligadas, o sampler de papel não é chamado.
- Os controles preexistentes de alcance, densidade, falloff e fringe foram mantidos, aguardando validação de aparência no aplicativo.

### Testes específicos adicionados

1. watercolor_water_and_bleed_have_separate_monotonic_effects
2. alpha_lock_preserves_existing_alpha_and_skips_transparent_pixels_with_ledger
3. alpha_lock_direct_fallback_preserves_existing_alpha_and_transparency
4. overlapping_dabs_in_one_stroke_reuse_original_coverage
5. a_new_stroke_glazes_the_previous_watercolor_pass
6. fringe_control_changes_the_perimeter_without_changing_the_wash_core
7. granulation_control_changes_paper_deposition
8. paper_granulation_enriches_crevices_and_reduces_raised_peaks

### Benchmark e evidência final

A matriz passou a cobrir seis materiais, cinco cenas e 280 linhas de resultado. Watercolor usa o preset nativo watercolor-wash, o BrushEngine de produção, sessão persistente e StrokeInkLedger. Foram medidos 11 estados: baseline, água baixa/alta, bleed desligado/alto, fringe desligado/alto, granulação desligada/alta, espaçamento denso e diâmetro grande. Cada resultado tem um aquecimento e cinco medições.

Os tempos abaixo são a média das medianas de cinco cenas; cada mediana de cena é calculada sobre cinco medições.

| Variante | Baseline (ms) | Candidato repetido (ms) | Ganho |
|---|---:|---:|---:|
| Base | 5.0028 | 3.4958 | 30.1% |
| Água baixa | 4.5986 | 3.2054 | 30.3% |
| Água alta | 5.2388 | 3.6471 | 30.4% |
| Bleed desligado | 4.5509 | 3.1834 | 30.0% |
| Bleed alto | 5.9029 | 4.1344 | 30.0% |
| Fringe desligado | 4.9803 | 3.5215 | 29.3% |
| Fringe alto | 5.0286 | 3.4775 | 30.8% |
| Granulação desligada | 5.0602 | 2.8173 | 44.3% |
| Granulação alta | 4.9989 | 3.5327 | 29.3% |
| Espaçamento denso | 9.7137 | 6.8133 | 29.9% |
| Diâmetro grande | 9.3102 | 6.4575 | 30.6% |

**Integridade, determinismo e equivalência:**
- As duas execuções candidatas finais produziram 280/280 hashes RGBA idênticos: 55/55 Watercolor e 225/225 dos outros cinco materiais.
- Antes da mudança de granulação, a otimização de cache manteve 280/280 hashes iguais à baseline. Após a correção física, somente 50 resultados Watercolor com granulação ativa mudaram em relação ao candidato de cache; os cinco resultados granulation-disabled e os 225 resultados dos outros materiais permaneceram idênticos.
- Deriva de tempo entre as duas execuções finais: de -1.25% a +1.51%.
- Nenhuma falha de determinismo, transparência ou flat-field; zero pixels com RGB residual quando alpha é zero.
- O preset padrão usa dois planos de ledger (384 KiB) e quatro tiles de canvas (256 KiB) na cena de linha fina.

Artefatos:
- artifacts/watercolor-characterization-baseline/
- artifacts/watercolor-polished-candidate/
- artifacts/watercolor-polished-candidate-repeat/
- artifacts/watercolor-granulation-candidate/
- artifacts/watercolor-granulation-candidate-repeat/

### Validação completa final

- cargo test --features material-profiling: 83 testes unitários + 32 de fundação + 3 de trajetória = **118/118**.
- cargo test: 82 testes unitários + 32 de fundação + 3 de trajetória = **117/117**.
- cargo check --lib: passou.
- cargo check --example smudge_blur_benchmark --features material-profiling: passou.
- rustfmt --check --edition 2021 em watercolor.rs e smudge_blur_benchmark.rs: passou.
- git diff --check: passou.
- O build ainda alerta para serde-wasm-bindgen declarado mas não usado no Cargo.toml; essa dependência preexistente não foi modificada.

Não houve validação visual no aplicativo nem teste físico com caneta/tablet nesta sessão. Em especial, o perfil do wash, a expansão por água/bleed e o equilíbrio do fringe ainda precisam ser comparados visualmente com uma pincelada real antes de ajustar as diferenças preservadas da referência.

### Próximo material

A próxima sessão deve ser **Inker**. Eraser permanece depois de Inker.

## Quinta sessao: Inker

### Referencia e estado inicial

A referencia foi consultada somente no codigo-fonte inker-material.ts. A implementacao Rust ja correspondia de perto ao comportamento da referencia: nucleo opaco, transicao subpixel de um pixel com curva suave, geometria circular ou orientada, composicao Porter-Duff over e cobertura de borda maxima para dabs da mesma cor.

O preset nativo G-Pen (g-pen-ink) foi caracterizado com diametro 12 px, hardness 0.98, spacing 0.05, roundness 1.0, opacity e flow 1.0, pressao controlando tamanho, pressao de opacidade desativada, min opacity ratio 1.0, ponta round e wet mix zero. Nao alterei essas leis fisicas nem a composicao: nao havia evidencia que justificasse mudar o comportamento visual.

### Propriedades verificadas

Foram adicionados seis testes:

1. subpixel_boundary_uses_fractional_alpha_around_a_solid_ink_core
2. alpha_lock_preserves_every_existing_alpha_and_skips_transparent_pixels
3. identical_overlapping_dabs_keep_the_first_coverage_profile
4. a_new_ink_color_uses_porter_duff_over_compositing
5. rectangular_selection_excludes_ink_outside_the_selected_region
6. wet_mix_samples_the_pre_stroke_base_grid

A cena com transparencia confirma 166 pixels de alpha parcial no contorno do preset padrao, com alpha minimo nao nulo igual a 1. O nucleo permanece opaco. O alpha-lock preserva o alpha existente e nao modifica RGBA de pixels originalmente transparentes. Dabs identicos sobrepostos mantem a primeira cobertura; uma nova cor e composta pela regra Porter-Duff; selecao retangular e wet-mix leem as fontes esperadas.

### Alteracao implementada

O caminho Rust obtinha o buffer mutavel do tile dentro do loop de pixels. A referencia TypeScript mantem o buffer em cache por tile. O Inker agora guarda uma referencia ao buffer durante o raster daquele tile e so cria o tile quando encontra o primeiro pixel elegivel para receber tinta.

A alteracao e lazy e local ao tile. Nao muda geometria, curva de borda, alpha, cobertura, selecao, wet-mix ou composicao.

### Benchmark e evidencia

O benchmark passou a incluir sete materiais, cinco cenas e 340 resultados. O Inker usa o preset G-Pen e o BrushEngine de producao. Foram medidas 12 variantes, com um aquecimento e cinco repeticoes por cena. O PointerSample recebe pressao real de cada variante; os flags de pressao sobre tamanho e opacidade tambem sao registrados no JSON, juntamente com hardness, roundness, opacidade, wet-mix, min opacity ratio e tip shape.

Os tempos abaixo sao a mediana dos tres processos candidatos independentes, usando em cada processo a media das medianas das cinco cenas (cada cena usa cinco medicoes). O ganho compara essa mediana com a mesma agregacao da linha de base.

| Variante | Baseline (ms) | Candidato mediano (ms) | Ganho |
|---|---:|---:|---:|
| Base | 0.9778 | 0.4645 | 52.5% |
| Pressao baixa | 0.1629 | 0.1189 | 27.0% |
| Pressao media | 0.3580 | 0.2165 | 39.5% |
| Pressao sem alterar tamanho | 0.9613 | 0.4694 | 51.2% |
| Pressao de opacidade baixa | 1.5535 | 0.9853 | 36.6% |
| Pressao de opacidade total | 0.9744 | 0.4672 | 52.1% |
| Ponta chisel | 1.0957 | 0.6577 | 40.0% |
| Chisel macio | 1.4342 | 1.1177 | 22.1% |
| Roundness oval | 0.7916 | 0.4286 | 45.9% |
| Wet mix | 0.9893 | 0.4918 | 50.3% |
| Espacamento denso | 1.1612 | 0.5542 | 52.3% |
| Diametro grande | 1.6117 | 0.6458 | 59.9% |

A variacao temporal entre os tres processos candidatos ficou entre 1.03% e 4.96% nas variantes, exceto diametro grande, com 11.0%. Mesmo nessa variante, o ganho mediano de 59.9% permanece muito acima da variacao observada. Essa linha continua sendo a mais sensivel a ruido de medicao e merece nova amostragem se for usada para uma decisao fina de limite de desempenho.

**Integridade e equivalencia:**
- Cada uma das tres execucoes candidatas manteve 340/340 hashes RGBA iguais a linha de base.
- Os tres processos candidatos tambem produziram 340/340 hashes iguais entre si.
- Os 60 resultados do Inker e os 280 resultados dos outros seis materiais permaneceram byte a byte identicos.
- Nenhuma falha de determinismo ou transparencia; zero pixels com RGB residual quando alpha e zero.
- Os 166 pixels de alpha parcial na cena transparente permaneceram identicos em todas as execucoes.

Artefatos:
- artifacts/inker-characterization-baseline/
- artifacts/inker-polished-candidate/
- artifacts/inker-polished-candidate-repeat/
- artifacts/inker-polished-candidate-third-run/
- artifacts/inker-polished-candidate-final/

### Validacao completa final

- cargo test --features material-profiling: 89 testes unitarios + 32 de fundacao + 3 de trajetoria = **124/124**.
- cargo test: 88 testes unitarios + 32 de fundacao + 3 de trajetoria = **123/123**.
- cargo check --lib: passou.
- cargo check --example smudge_blur_benchmark --features material-profiling: passou.
- rustfmt --check --edition 2021 em inker.rs e smudge_blur_benchmark.rs: passou.
- git diff --check: passou.
- O build continua alertando para serde-wasm-bindgen declarado mas nao usado no Cargo.toml; essa dependencia preexistente nao foi modificada.

Nao houve validacao visual no aplicativo nem teste fisico com caneta/tablet nesta sessao. A geometria de ponta, a largura percebida do traço sob pressao e a sensacao do G-Pen precisam de confirmacao manual no aplicativo e em dispositivo real.

### Proximo material

A proxima sessao deve ser **Eraser**, seguindo a mesma sequencia de caracterizacao, testes, benchmark e repeticao independente.

## Sexta sessão: Eraser

### Referência e estado inicial

A referência consultada foi somente o código-fonte src/engine/core/brush/materials/eraser-material.ts. Ela mantém o buffer mutável em cache durante o raster de cada tile, cria esse buffer de forma lazy no primeiro pixel elegível e chama pruneEmptyTiles() ao fim do traço.

O arquivo Rust crates/aladyn-engine/src/brush/materials/eraser.rs nao apresentava diff local na auditoria inicial. Nesta sessao foram aplicadas correcoes de paridade com a referencia TypeScript, nove testes de comportamento e o cache do buffer mutavel por tile. As alteracoes permanecem locais, sem commit.

O estado encontrado está alinhado à referência nos pontos abaixo:

- O buffer mutável do tile é obtido uma vez por tile e só quando um pixel realmente recebe apagamento.
- A transformação da ponta elíptica usa a mesma direção de rotação da referência.
- A normalização da ponta usa o raio real, inclusive abaixo de 0,5 px.
- O limite mínimo de apagamento é 0.002.
- O material modifica somente alpha; os canais RGB brutos permanecem preservados enquanto o tile continua alocado.

A diferença aparente no ciclo de vida da poda já estava resolvida arquiteturalmente: no Rust, Eraser usa a sessão direct_clone e a camada é podada em boundary::end_stroke antes da confirmação. Não foi adicionada poda duplicada ao material.

### Contrato de alpha e ciclo de vida

A caracterização separa o resultado do material da liberação de memória:

1. Antes da poda, o Eraser só pode reduzir alpha. Não pode alterar RGB nem aumentar alpha.
2. Depois da poda, todos os valores de alpha precisam permanecer idênticos. RGB visível também precisa permanecer idêntico.
3. RGB residual pode ser canonicalizado quando um tile inteiro, já transparente, é desalocado. Isso não representa alteração visual nem violação do contrato do material.

O primeiro ensaio do harness revelou que exigir igualdade de RGB bruto depois da poda seria um invariante incorreto: desalocar um tile transparente remove também os bytes RGB de seus pixels. O benchmark passou a verificar separadamente o material e o ciclo de vida da memória.

Na matriz de caracterização, as 77 combinações passaram no contrato alpha-only. A poda registrou zero pixels com alpha divergente e zero pixels com RGB visível alterado. Seis tiles foram removidos; 864 pixels transparentes tiveram RGB residual canonicalizado durante essa execução.

### Testes específicos

Os nove testes de Eraser presentes no worktree passaram:

1. erase_only_reduces_alpha_and_preserves_rgb_even_at_zero_alpha
2. unallocated_tiles_and_transparent_pixels_are_no_ops
3. alpha_lock_returns_without_mutating_pixels_or_damage
4. rectangular_selection_limits_alpha_removal_to_selected_pixels
5. sub_threshold_erase_strength_does_not_modify_alpha
6. circular_geometry_does_not_rotate_an_asymmetric_tip_mask
7. elliptical_tip_coordinates_follow_reference_rotation_direction
8. subpixel_tip_coordinates_are_normalized_by_the_actual_radius
9. repeated_partial_erases_accumulate_subtractive_alpha

Eles cobrem preservação de RGB, transparência, tiles não alocados, alpha-lock, seleção, limiar, orientação da ponta, dabs subpixel e acúmulo multiplicativo de apagamentos parciais.

### Benchmark A/B do cache por tile

Foi criado um harness isolado com o BrushEngine para gerar dabs e o ciclo de vida IBrushMaterialEngine para rasterização. O controle sem cache é uma cópia de benchmark do Eraser atual, com a única diferença intencional de voltar a chamar get_or_create_mutable_tile dentro do loop por pixel. Geometria, máscara, textura, cobertura, parâmetros, contexto e entradas permanecem iguais.

Matriz:

- Canvas de 256 × 192 px.
- Sete cenas: linha fina, fronteira de duas cores em ambas as direções, campo plano, borda transparente, rampa de alpha parcial e ilha esparsa.
- Onze variantes: baseline, pressão leve, pressão sem alterar tamanho, pressão de opacidade fixa, hardness suave/dura, opacidade leve, ponta oval rotacionada, textura cold-press, espaçamento denso e diâmetro grande.
- Um aquecimento e cinco medições por combinação.
- Três pares de processos independentes, cada par com cache e controle sem cache.

Os tempos representam a soma das medianas das 77 combinações de cada processo. A redução compara o controle sem cache ao acesso em cache:

| Processo | Sem cache (ms) | Com cache (ms) | Redução |
|---|---:|---:|---:|
| 1 | 68.6297 | 29.0383 | 57.69% |
| 2 | 68.5958 | 28.4083 | 58.59% |
| 3 | 69.4933 | 28.4778 | 59.02% |
| **Média** | **68.9063** | **28.6415** | **58.43%** |

A média das medianas por combinação foi de 0.89489 ms sem cache e 0.37197 ms com cache. O ganho mediano por par de cena/variante foi 55.66%; os 231 pares favoreceram a versão em cache.

**Integridade e determinismo:**

- 77/77 hashes de origem, pré-poda e pós-poda coincidiram em cada par de processos.
- No conjunto das três repetições: 231/231 comparações exatas em cada uma das três fases.
- Zero falhas do contrato alpha-only, zero divergências de alpha na poda e zero alterações de RGB visível.
- A canonicalização de RGB transparente ocorreu somente em tiles inteiramente transparentes liberados pela poda.
- A redução agregada permaneceu entre 57.69% e 59.02% nos três pares independentes.

### Matriz integrada com os demais materiais

O benchmark integrado foi atualizado para a versao 1.7.0 e executou 405 resultados: oito materiais, cinco cenas, um aquecimento e cinco amostras medidas por combinacao. Tres processos cacheados produziram os mesmos 405/405 hashes. Os 340 resultados dos sete materiais ja polidos permaneceram identicos a linha de base.

No Eraser, 39 dos 65 resultados tiveram hash diferente da linha de base devido as correcoes do limiar e das coordenadas locais da ponta. A comparacao pixel a pixel confirmou 11.165 pixels alterados, todos exclusivamente no canal alpha; nenhum canal RGB mudou. Os invariantes Flat-field e Transparent RGB passaram em todas as execucoes.

Nas duas variantes com mascara ink-splatter, o custo de amostragem da mascara dominou e o cache nao trouxe ganho mensuravel (aproximadamente 1,6% a 1,7% de regressao). As outras variantes mostraram ganhos de acesso por tile; por isso, o resultado nao e apresentado como aceleracao uniforme para toda geometria.

Artefatos da matriz integrada:
- crates/aladyn-engine/artifacts/eraser-characterization-baseline/
- crates/aladyn-engine/artifacts/eraser-polished-candidate-1/
- crates/aladyn-engine/artifacts/eraser-polished-cache-2/
- crates/aladyn-engine/artifacts/eraser-polished-cache-3/
- crates/aladyn-engine/artifacts/eraser-parity-no-cache-1/
- crates/aladyn-engine/artifacts/eraser-parity-no-cache-2/
- crates/aladyn-engine/artifacts/eraser-specialized-candidate-v2/

### Artefatos

A matriz anterior, já existente no workspace, foi preservada. A nova caracterização e a comparação controlada estão em:

- crates/aladyn-engine/artifacts/eraser-characterization-baseline/
- crates/aladyn-engine/artifacts/eraser-alpha-characterization-baseline-r1/
- crates/aladyn-engine/artifacts/eraser-cache-ab-cached-run1/
- crates/aladyn-engine/artifacts/eraser-cache-ab-cached-run2/
- crates/aladyn-engine/artifacts/eraser-cache-ab-cached-run3/
- crates/aladyn-engine/artifacts/eraser-cache-ab-uncached-run1/
- crates/aladyn-engine/artifacts/eraser-cache-ab-uncached-run2/
- crates/aladyn-engine/artifacts/eraser-cache-ab-uncached-run3/
- crates/aladyn-engine/artifacts/eraser-cache-ab-summary.json
- crates/aladyn-engine/artifacts/eraser-cache-ab-paired-results.csv

O harness e o controle estão em crates/aladyn-engine/examples/eraser_benchmark.rs e crates/aladyn-engine/examples/eraser_support/eraser_uncached_control.rs.

### Validação completa

- cargo test: 97 testes unitários + 32 de fundação + 3 de trajetória = **132/132**.
- cargo test --features material-profiling: 98 testes unitários + 32 de fundação + 3 de trajetória = **133/133**.
- cargo check --release --example eraser_benchmark --features material-profiling: passou.
- rustfmt --check em eraser.rs, eraser_benchmark.rs e eraser_uncached_control.rs: passou.
- git diff --check: passou.
- O aviso preexistente sobre serde-wasm-bindgen declarado mas não utilizado no Cargo.toml permanece; não foi modificado.

Validação visual: após a sessão de motor, o usuário testou o Eraser dentro do aplicativo e confirmou que o resultado está ótimo. O gate visual no app está aprovado. Não foi registrada nesta sessão uma avaliação específica adicional com hardware de tablet/caneta.

### Próxima etapa

O Eraser está aprovado nos gates de motor, integridade, determinismo, desempenho e aparência dentro do aplicativo. O próximo material desta trilha é Oil Impasto / Swept Oil, cuja rota de produção já utiliza o renderer contínuo.
## Sétima sessão: Oil Impasto / Swept Oil

### Arquitetura real e referência

A referência TypeScript é src/engine/core/brush/materials/oil-material.ts. No Rust, há dois caminhos distintos:

- crates/aladyn-engine/src/brush/materials/oil.rs: rasterizador por dab (OilImpastoMaterial), usado pelo caminho de material/fallback e já continha a implementação local de depleção de tinta.
- crates/aladyn-engine/src/brush/materials/swept_oil.rs: renderer de superfície contínua (OilSweptStrokeRenderer), selecionado no traço normal de OilImpasto.

A rota real foi confirmada em crates/aladyn-engine/src/boundary/mod.rs: rasterize_active_stroke_dabs escolhe o renderer swept para EngineType::OilImpasto que não seja borracha. O boundary chama begin/extend durante o gesto e finish_last no fechamento; o resultado é então incorporado ao ciclo de commit, undo e redo.

Por isso, a auditoria não trata oil.rs como se fosse o caminho primário da UI. A tradução Rust da referência TypeScript também não é uma paridade pixel a pixel: o renderer swept é uma arquitetura de continuidade entre poses, com superfície, transporte de tinta e estado próprios.

### Estado prévio preservado

As alterações locais de depleção já estavam presentes em oil.rs antes desta sessão. Elas incluem paint_load_factor, depleção por distância estabilizada aplicada ao volume e à opacidade, descarte de depósitos abaixo do limiar e seis testes específicos. Esse trabalho foi mantido; não foi refeito nem substituído.

Os benchmarks artifacts/oil-continuity-benchmark/ e artifacts/oil-swept-renderer-benchmark/ também já existiam e foram preservados como linha de base. A matriz swept anterior tinha 12 variantes, mas misturava taxa de entrada com perfis dinâmicos de pressão e inclinação. Foi acrescentado um controle independente para separar esses efeitos.

### Defeitos reproduzidos e correções

**1. Alpha-lock alterava pixels parcialmente transparentes.**

O teste existente verificava pixels totalmente opacos e totalmente transparentes, mas não o intervalo intermediário. Ao acrescentar um pixel de alpha 128, o renderer o devolvia com alpha 231 mesmo com alpha-lock ativo. O teste falhou antes da correção e passou depois.

As duas escritas do canal alpha no renderer swept agora respeitam ctx.alpha_lock. A composição RGB continua acontecendo, de modo que o pixel pode receber cor sem modificar seu alpha original. A nova verificação confirma alpha 128 preservado e RGB alterado.

**2. A máscara parcial da ponta não modulava o volume do impasto.**

Primeiro foi verificado que regiões com tipFactor zero já eram descartadas antes de atualizar o ledger; não havia volume invisível nessas regiões. A lacuna estava nas bordas parcialmente cobertas. Um teste com ink-splatter encontrou um pixel cujo tipFactor era 0,418, mas cuja altura no ledger continuava igual à altura sem máscara: razão observada 1,000.

A correção calcula a máscara de superfície a partir do falloff geométrico e do tipFactor, aplicando-a à altura e ao termo de sulcos. O fator de ponta também modula as inclinações do domo e da tampa terminal. O alpha final já considerava tipFactor; essa parte foi preservada.

Foram adicionados dois testes: um garante que regiões excluídas não deixam volume no ledger; o outro verifica quantitativamente que uma cobertura parcial de ponta também reduz o volume na mesma proporção. Os dois reproduziam a divergência antes da correção e passam agora.

### Caracterização e benchmark

O harness crates/aladyn-engine/examples/oil_swept_renderer_benchmark.rs foi ampliado para 15 variantes:

- As 12 variantes anteriores continuam presentes, incluindo dabs, poses swept, viscosidade, textura, tamanhos e perfis dinâmicos de pressão/inclinação.
- Três novos controles usam 30, 60 e 120 Hz com pressão e inclinação fixas.
- As três trajetórias são reta, curva suave e curvas fechadas.
- Cada combinação usa um aquecimento não medido e cinco repetições medidas; as saídas exigem determinismo entre repetições.
- A saída agora inclui imagens individuais por taxa, mapas de calor de diferença, bounding boxes, coordenadas de pixels divergentes e contadores em faixas de magnitude.

A execução final foi repetida em três processos independentes: r2, r2-repeat e r3-post-tip-mask. Os 45 hashes RGB coincidiram entre os três processos (45/45). Isso também confirma que a correção da máscara parcial é neutra para a ponta redonda padrão: todos os hashes do benchmark padrão permaneceram idênticos.

No caminho reto de 36 px, a comparação histórica entre o dab stamp e o swept a 8 px registrou:

| Caminho | Poses/dabs | Mediana de processamento |
|---|---:|---:|
| Dab stamp 8% | 235 | 9,547 ms |
| Swept 8 px | 85 | 4,756 ms |

Nesse cenário, o renderer contínuo usou 64% menos poses e teve aproximadamente 50,2% menos tempo de processamento. A variação RMS da altura no centro caiu de 0,0807 para 0,0061; o desvio padrão da altura caiu de 0,0463 para 0,0132. O swept produz uma superfície contínua diferente do conjunto de stamps, portanto esse resultado é uma comparação de continuidade e custo, não uma exigência de identidade de pixels.

O controle de taxa com pressão/inclinação fixas isolou a amostragem geométrica:

| Trajetória | Média absoluta de canal (30 vs. 120 Hz) | P99 | Máximo |
|---|---:|---:|---:|
| Reta | 0,000000 | 0 | 0 |
| Curva suave | 0,017106 | 1 | 106 |
| Curvas fechadas | 0,188096 | 3 | 128 |

Na reta, as três taxas renderizaram a mesma imagem. Nas curvas, as diferenças ficaram concentradas no contorno e em poucos pixels; os percentis permanecem baixos. Os picos máximos isolados não devem ser interpretados como erro amplo de cobertura.

Quando pressão e inclinação variam junto com a taxa, a comparação 30 vs. 120 Hz produz média absoluta de canal 0,084362 na reta, 0,055677 na curva suave e 0,132615 nas curvas fechadas; P99 de 2, 1 e 2, respectivamente. Esse conjunto mede em conjunto a resposta aos sensores e a amostragem, não apenas a geometria.

### Artefatos e fontes

Os dados históricos foram mantidos. Os novos artefatos estão em:

- artifacts/oil-swept-renderer-characterization-r1/ — diagnóstico detalhado das 12 variantes originais.
- artifacts/oil-swept-renderer-characterization-r2/ — 15 variantes e controles de sensor fixo.
- artifacts/oil-swept-renderer-characterization-r2-repeat/ — repetição independente.
- artifacts/oil-swept-renderer-characterization-r3-post-tip-mask/ — execução após a correção de relevo e máscara da ponta.

Os benchmarks preexistentes artifacts/oil-continuity-benchmark/ e artifacts/oil-swept-renderer-benchmark/ permanecem preservados. O harness está em crates/aladyn-engine/examples/oil_swept_renderer_benchmark.rs.

### Testes e validação completa

O módulo swept agora inclui 16 testes próprios, cobrindo continuidade em reta e curvas, independência da subdivisão colinear, paridade de poses, wet pickup da camada pré-traço, espaçamento, fase dos filamentos, textura, viscosidade, alpha-lock/seleção, caps de início/fim, limpeza de estado e os dois novos contratos da máscara da ponta.

A validação final após as correções passou:

- cargo test: 99 testes unitários + 32 foundation + 3 de caminho = **134/134**.
- cargo test --features material-profiling: 100 testes unitários + 32 foundation + 3 de caminho = **135/135**.
- cargo check --release --example oil_swept_renderer_benchmark: passou.
- rustfmt --check nos arquivos Oil e no harness: passou.
- git diff --check: passou.
- O aviso do manifesto sobre serde-wasm-bindgen não utilizado permanece preexistente e não foi alterado nesta sessão.

### Gate visual no aplicativo e próxima etapa

A validação do motor, dos contratos de alpha-lock e da máscara do impasto está concluída. O gate visual de Oil dentro do aplicativo ainda depende de teste do usuário; não foi marcada como aprovada nesta sessão. A aparência real do volume, da textura de cerdas e da continuidade precisa ser confirmada no app antes de encerrar o material.
