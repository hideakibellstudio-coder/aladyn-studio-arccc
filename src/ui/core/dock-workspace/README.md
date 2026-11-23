# `src/ui/core/dock-workspace/` — Sistema de Docas e Gavetas (Lumenia V2)

**Responsabilidade:** Implementa o `AdvancedDockSystem` do Lumenia V2:
- **`SidebarWidget` (`54px`)**: Barras laterais esquerda e direita com botões de ícone `44×44px` (`SidebarButton`, `rounded-[8px]`) e suporte a Drag & Drop entre barras.
- **`DrawerContentContainer` (`284px`)**: Gavetas laterais que acumulam painéis de cima para baixo dentro de molduras `PanelCardBox`.
- **`DrawerHeader` (`34px`)**: Exibe o nome do painel único em maiúsculas ou `"PAINÉIS EMPILHADOS"` quando múltiplos painéis estão abertos, com botão de Pin simétrico no canto superior direito.
- **Pin & `PillHandle` (`36×8px`)**: Quando fixada (Pin), a barra de `54px` recolhe suavemente e a gaveta ocupa seu espaço (`offset 0px`), exibindo no canto superior a pílula horizontal de `36×8px` que reabre a barra ao receber hover do mouse.
- **Auto-recolhimento**: Clicar fora da gaveta não pinada a recolhe automaticamente.

## Porta de entrada

`import { DockWorkspaceSystem } from './dock-workspace';`
