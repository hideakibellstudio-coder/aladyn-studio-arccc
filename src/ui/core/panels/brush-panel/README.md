# `src/ui/core/panels/brush-panel/` — Painel de Pincel & Ferramentas (Lumenia V2)

**Responsabilidade:** Painel inferior esquerdo estruturado em 2 colunas no padrão Lumenia V2 (`BrushSettingsPanel`):
1. **Coluna Esquerda (`ToolSelectionColumn`, `34px`)**: Coluna vertical de botões `28×28px` para as 6 ferramentas (`brush`, `eraser`, `fill`, `eyedropper`, `selection`, `pan`).
2. **Divisor Vertical (`1px`)**.
3. **Coluna Direita**:
   - **Linha 1**: Seletor dropdown de presets (`BrushDropdown`) + botão de engrenagem (`btn_adv`, `26×26px`) para expandir o Estúdio de Pincel.
   - **Linha 2**: `StrokePreview` ao vivo (`48px` de altura) renderizando a curva senoidal em S sobre fundo xadrez com o tamanho, opacidade, dureza, espaçamento e cor ativos.
   - **Linha 3**: `QuickSlidersSection` (`PARÂMETROS RÁPIDOS`) com `CompactSlider` (`Tam:`, `Opac:`, `Stab:`) e botões laterais quadrados `-` e `+`.
   - **Estúdio de Pincel Expansível**: Controles avançados de `Dur:`, `Fluxo:`, `Espac:`, `Óleo:`, `Textura de Papel` e dinâmica de pressão.

## Porta de entrada

`import { BrushPanel } from './brush-panel';`
