# `src/ui/boundary/` — Orquestrador da Casca de Interface (Lumenia V2)

**Responsabilidade:** Camada mais externa do Pilar 2 (`ui/boundary/index.tsx`), coordenando:
- **Estado Inicial Vazio (`!snapshot.hasOpenDocument`)**: Mensagem centralizada `"Nenhum Documento Aberto — Pressione Ctrl+N ou Arquivo > Novo Documento"` acompanhada de atalhos diretos para criar documento, abrir arquivo (`.lumen` / `.PNG`) ou carregar a ilustração demonstrativa.
- **Ciclo de Vida Completo de Documento**: `NewDocumentDialog` em 2 colunas (`PresetGallery` + propriedades + estimador de RAM), abertura unificada (`.lumen` e `.PNG`), `ExportDocumentDialog` e `closeDocument()`.
- **Modos de Workspace (`dock` padrão e `floating`)**: Integração com `DockWorkspaceSystem` (`SidebarWidget` de `54px`, `DrawerContentContainer` de `284px`, `PillHandle` de `36×8px`, Pin simétrico e Drag & Drop entre barras) e `FloatingPanelFrame`.
- **Os 4 Painéis Canônicos Alinhados ao Lumenia V2**: `ColorPanel`, `BrushPanel`, `NavigatorPanel` e `LayersPanel`.
