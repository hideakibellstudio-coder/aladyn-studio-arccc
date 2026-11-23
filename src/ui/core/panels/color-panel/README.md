# `src/ui/core/panels/color-panel/` — Painel da Roda de Cores (Lumenia V2)

**Responsabilidade:** Painel superior esquerdo para escolha cromática no padrão Lumenia V2 (`ColorWheelWidget`):
1. **Cabeçalho Hex (`HexWidget`)**: Campo editável `#RRGGBB` + botão de cópia rápida para a área de transferência + indicador de segurança de gamut ICC.
2. **Roda de Cores (`WheelArea`)**: Anel externo de Matiz (Hue) + quadrado inscrito de Saturação/Valor (SV) com marcadores de duplo anel de alto contraste.
3. **Seção Inferior Bipartida**: Grade `5×2` de amostras rápidas à esquerda (`18×18px`), divisor vertical de `1px` ao centro e `OverlappingColorSwitcher` (`34×34px` Primária/Secundária sobrepostas + botão de troca) à direita.
4. **Gaveta de Precisão (`CompactSlider`)**: Sliders compactos preenchidos com botões de passo `-`/`+` para `H`, `S`, `V`, `R`, `G` e `B`.

## Porta de entrada

`import { ColorPanel } from './color-panel';`
