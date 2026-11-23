# UI Core: Desktop Menu Bar (`src/ui/core/top-bar`)

## Responsibility
Implements the 8-menu Desktop Dropdown Command Bar (`Arquivo`, `Edição`, `Imagem`, `Camada`, `Seleção`, `Simetria`, `Janela`, `Configurações`) without any left brand label and without redundant Undo/Redo buttons next to the `Modo Dev` toggle.

## Key Capabilities
- **Menu Arquivo**: `Novo Documento...` (opens `NewDocumentDialog`), unified `Abrir Projeto ou Imagem (.lumen / .PNG)...`, `Salvar Como / Exportar...` (opens `ExportDocumentDialog`), demo starter illustration, and true `Fechar Documento`.
- **Menu Janela**: Switches between `Painéis Flutuantes (floating)` and `Modo Dock (dock)`, opens `Gerenciar Disposição dos Painéis no Dock...`, controls fullscreen and individual panel visibility.
