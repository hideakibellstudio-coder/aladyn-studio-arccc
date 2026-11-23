# `src/ui/core/panels/navigator-panel/` — Painel do Navegador (Lumenia V2)

**Responsabilidade:** Painel superior direito no padrão Lumenia V2 (`NavigatorPanel` + `NavigatorPreview` + `NavigatorControls`):
1. **`NavigatorPreview` (`132px`)**: Miniatura ao vivo da composição sobre o papel do documento + retângulo da área visível (`Viewport Rectangle` colorido pelo acento) e retículo central tracejado, com suporte a arraste para pan e roda do mouse para zoom.
2. **Cartão de Zoom (`zoom_box`)**: Rótulo `Zoom` + porcentagem tabular + botões `[-]`, slider horizontal, `[+]` e `[Enquadrar Tela]`.
3. **Cartão de Ângulo (`angle_box`)**: Rótulo `Rotação` + graus tabulares + botão `[Espelhar H]`, slider de rotação (`-180°` a `+180°`) e `[Resetar 0°]`.

## Porta de entrada

`import { NavigatorPanel } from './navigator-panel';`
