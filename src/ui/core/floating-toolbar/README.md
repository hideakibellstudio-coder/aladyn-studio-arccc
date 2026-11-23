# `src/ui/core/floating-toolbar/` — Canvas Viewport Floating Toolbar

**Responsabilidade:** Barra de ferramentas flutuante sobre o canvas viewport (`CanvasFloatingToolbar`), portada da arquitetura de referência Lumenia V2 (`FloatingToolbar`).

## Responsabilidades
- Posicionada dinamicamente sobre o canvas viewport respeitando os offsets das docas/gavetas abertas e da barra de status.
- Acesso rápido à seleção de ferramentas ativas (`brush`, `eraser`, `fill`, `eyedropper`, `selection`, `pan`).
- Ações rápidas de produtividade: Desfazer (`Undo`), Refazer (`Redo`), Espelhar Vista Horizontal (`Flip Horizontal`) e Enquadrar Tela (`Reset/Fit View`).
- Alça de arrasto (`GripHorizontal`) para movimentação livre no espaço de trabalho.
