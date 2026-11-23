# Aladyn Studio — Motor Nativo Desktop Transcrito em Rust / C++ (Tauri v2)

Todo o motor matemático de pintura **ARCcC (5 Pilares)** foi transcrito para código de máquina nativo em **Rust** dentro de `src-tauri/src/engine/`.

A interface visual rica e responsiva (HTML5 / CSS / Tailwind / React) permanece **100% idêntica e intacta**, enquanto o núcleo de processamento gráfico, cálculo de pinceladas e comunicação com a mesa digitalizadora roda nativamente no Windows.

---

## 🏛️ Módulos do Motor Transcritos em `src-tauri/src/engine/`

| Arquivo Rust | Pilar ARCcC | Função no PC / Desktop |
|---|---|---|
| `sparse_grid.rs` | **Pilar 1 (Nível 5)** | Grade esparsa de blocos 128x128 px (64 KiB) com *Copy-on-Write* (`Arc<[u8; 65536]>`) e alocação O(área pintada). |
| `color_engine.rs` | **Pilar 1 (Nível 3)** | Espaço de cor Linear Light (gamma 1.0) via tabelas LUT de 12 bits para evitar bordas pretas ao mesclar cores. |
| `math_engine.rs` | **Pilar 1 (Nível 1)** | Splines Catmull-Rom, matrizes afins de rotação/zoom/pan/espelho e 4 modos de simetria (Vertical, Horizontal, Quad, Radial-6). |
| `texture_engine.rs` | **Pilar 1 (Nível 2)** | Texturas procedurais e dente de papel (Cold Press Watercolor, Tela de Linho, Carvão e Retícula de Mangá). |
| `selection_engine.rs` | **Pilar 1 (Nível 6)** | Máscara de seleção com inversão, expansão/contração e teste de contenção de pixel. |
| `stroke_engine.rs` | **Pilar 1 (Nível 4)** | Estabilizador inercial lazy-rope e emissor determinístico de amostras equidistantes para a caneta. |
| `brush_engine.rs` | **Pilar 1 (Nível 8)** | Rasterizador de dabs com hardness hermite, sub-pixel distance field, wet mix e Flood Fill (Balde de Tinta). |
| `layer_engine.rs` | **Pilar 1 (Nível 9)** | 14 modos de mesclagem (incluindo Rec. 601 Vector Luminosity), clipping masks, Paper Layer 0 e mescla sparse. |
| `history_engine.rs` | **Pilar 1 (Nível 10)** | Pilha atômica de Undo/Redo com isolamento de snapshots por Copy-on-Write. |
| `tablet_win32.rs` | **Hardware Host** | Leitura direta da API Win32 Pointer para mesas digitalizadoras (Huion Kamvas 13, Wacom, etc.). |
| `document_engine.rs` | **Document Core** | Orquestrador nativo unificado que executa pinceladas, gerencia camadas e renderiza o buffer final. |

---

## 🚀 Como Executar e Compilar no seu PC (Windows)

Você tem um arquivo pronto na raiz chamado **`INICIAR.bat`**. Basta dar duplo clique nele no Windows para abrir o menu interativo:
- **Opção 1**: Executar em modo Web leve
- **Opção 2**: Executar em modo Desktop Nativo (Tauri v2 + Rust)
- **Opção 3**: Gerar o executável final standalone `.exe`

### Manualmente pelo Terminal:

1. **Modo Desenvolvimento Desktop Nativo**:
   ```bash
   npm run desktop:dev
   ```

2. **Gerar o `.exe` Standalone Portátil de Produção**:
   ```bash
   npm run desktop:build
   ```
   O arquivo final `.exe` será gerado em:
   `src-tauri/target/release/aladyn-studio-desktop.exe`

---

## ✍️ Calibração da Huion Kamvas 13 no Windows

1. No aplicativo da Huion, confirme que **"Habilitar Windows Ink"** está ativo.
2. A caneta responderá com os **8192 níveis reais de pressão**, traço contínuo de alta precisão e sem travamento de gestos.
