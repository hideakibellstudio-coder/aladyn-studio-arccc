# Pillar 2: UI (`src/ui`)

## 1. Single Responsibility
Desktop-first painting studio shell (`AladynStudioApp`) with an 8-Menu Dropdown Bar (no left brand label), 4 crisp Floating Panels (`Color Wheel` top-left, `Brush & Tools` bottom-left, `Navigator` top-right, `Layers` bottom-right), a bottom **Artist Status Bar**, and a Real-Time Developer Mode Inspector.

## 2. Core UI Jurisdictions
- **`core/top-bar` (8-Menu Dropdown Bar)**:
  1. `Arquivo` (`File`): New blank/HD/square/demo documents, Open `.lumen`, Save `.lumen`, Export `.PNG`.
  2. `Edição` (`Edit`): Undo, Redo, Clear Pixels, Fill with Primary Color, Invert Layer Colors, Swap Colors, Cancel Active Stroke (`Esc`).
  3. `Imagem` (`Image`): Canvas resolution resize (`1024×768`, `1280×720`, `1024×1024`, `768×1024`), Pixel transformations (`Rotate 180°`, `Flip X`, `Flip Y`), Viewport transformations (`Rotate View ±15°`, `Flip View`, `Reset View`), and Paper Layer 0 visibility.
  4. `Camada` (`Layer`): New, Duplicate, Merge Down, Flatten Image, Move Up/Down, Visibility, Lock, Alpha Lock, Clipping Mask, Delete.
  5. `Seleção` (`Selection`): Select All, Select Center Frame, Deselect, Invert, Expand (`+8 px`), Contract (`-8 px`), Rect Selection Tool.
  6. `Simetria` (`Symmetry`): Off, Vertical, Horizontal, Quad (`4x`), Radial Mandala (`6-Axis`).
  7. `Janela` (`Window`): Fullscreen toggle, individual visibility toggles for all 4 Floating Panels, Toggle All Panels (`Tab`), Reset Default Panel Positions.
  8. `Configurações` (`Settings`): ICC Color Profiles (`sRGB IEC61966-2.1`, `Display P3`, `Adobe RGB 1998`), Compositing Math Space (`Linear Light` vs `sRGB`), Themes (`Graphite`, `Obsidian`, `Daylight`), Languages (`pt-BR`, `en-US`, `es-ES`), and Developer Mode diagnostics.
- **`core/panels/color-panel` (Studio Color Wheel)**:
  - Interactive `<canvas>` Color Wheel featuring a continuous outer Hue Ring ($0^\circ..360^\circ$) and an inscribed Saturation-Value square, primary/secondary swatches, editable `#RRGGBB` Hex input, quick swatches, and an expandable precision RGB/HSV slider drawer.
- **`core/status-bar` (Artist Status Bar)**:
  - Bottom bar displaying strictly artist-pertinent metrics: live document cursor coordinates (`X, Y px`), canvas dimensions, zoom/rotation/mirror state, active tool & brush preset details, active layer & blend mode, active symmetry/selection status, and active ICC profile.
