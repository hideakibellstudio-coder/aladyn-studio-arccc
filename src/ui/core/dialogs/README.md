# `src/ui/core/dialogs/` — Diálogos Modais do Estúdio (Lumenia V2)

**Responsabilidade:** Diálogos sem moldura nativa (`BaseFramelessDialog`) alinhados ao Design System Lumenia V2:
- **`NewDocumentDialog` (2 Colunas)**:
  - **Coluna Esquerda (`PresetGallery`)**: Cartões visuais interativos (`PresetCard`) com ícone, título, badge de DPI e dimensões.
  - **Coluna Direita**: Nome do documento, grupo `Dimensões do Canvas` (Largura, botão de inversão de orientação `⤨`, Altura, DPI, Espaço de Cor e Perfil ICC) e grupo `Papel de Fundo (Layer 0)` (Cor do Papel, Textura da Superfície e Intensidade).
  - **Rodapé**: Estimador dinâmico de Megapixels e uso de RAM (`estimateRamUsageMb`).
- **`ExportDocumentDialog`**: Exportação unificada para `.lumen` e `.PNG` (com fundo transparente opcional, escopo de camadas e escala).
- **`DockLayoutManagerDialog`**: Organização dos painéis entre as gavetas Esquerda e Direita.

## Porta de entrada

`import { NewDocumentDialog, ExportDocumentDialog, DockLayoutManagerDialog } from './dialogs';`
