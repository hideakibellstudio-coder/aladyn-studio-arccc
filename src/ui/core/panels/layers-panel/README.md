# `src/ui/core/panels/layers-panel/` — Painel de Camadas (Lumenia V2)

**Responsabilidade:** Painel inferior direito estruturado fielmente ao `LayersPanel` do Lumenia V2:
1. **`LayersHeader`**: `LayersBlendCombo` (`104px`, 14 modos matemáticos de mesclagem + borracha) à esquerda e `LayersOpacitySliderWidget` (barra preenchida proporcionalmente com `"Opacidade: 100%"` centralizado) à direita.
2. **Corpo Bipartido em 2 Colunas**:
   - **Coluna Esquerda**:
     - `LayersSecondaryBar`: Faixa horizontal de botões `24×24px` (`Nova Camada`, `Excluir`, `Mover Cima`, `Mover Baixo`, `Mesclar Abaixo`).
     - `LayerTreeView`: Linhas de `48px` (`LayerItemDelegate`) com barra lateral ativa de `3px`, ícone de visibilidade, seta `↳` de máscara de recorte, miniatura real `38×28px`, nome da camada na linha 1 e 3 ícones clicáveis de status na linha 2 (`Clipping Mask`, `Alpha Lock`, `Bloquear Camada`).
     - `PaperLayerWidget` (`36px` no rodapé): Visibilidade do papel, rótulo `"Papel / Fundo"`, botão circular de cor (`ColorCircleButton`) e indicador circular de textura (`TextureCircleButton`).
   - **Divisor Vertical (`1px`)**.
   - **Coluna Direita (`LayersPrimaryBox`, `36px`)**: Faixa vertical de ações rápidas (`Duplicar Camada`, `Limpar Camada` | separador | `Clipping Mask`, `Alpha Lock`, `Bloquear Camada`).

## Porta de entrada

`import { LayersPanel } from './layers-panel';`
