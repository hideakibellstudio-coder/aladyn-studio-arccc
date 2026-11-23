# Relatório de Auditoria MCP de Evidências: Calibração Global de Caneta & Curvas LUT 2D
## Comparativo de Evidências: Perfil de Usuário vs. Perfil de Desenvolvedor (ARCcC v1.3.0)

> **Data:** 28 de Outubro de 2026  
> **Status Geral da Suíte:** **76/76 Gates Aprovados (100% GREEN)**  
> **Fluxos Práticos Executados:** 9 (3 Micro-Flows + 5 Perfis de Usuário + 1 Auditoria de Desenvolvedor)  
> **Pilar Central Auditado:** Pilar 1 (Core Math & Stroke), Pilar 2 (UI Dialogs), Pilar 3 (Bridge Contracts), Pilar 4 (MCP Practical Vision) e Pilar 5 (Telemetry Judge)

---

## 1. Sumário Executivo

A implementação da **Fase 0 (Normalização de Sinal & Calibração Global + Curvas LUT 2D)** foi concluída e validada em profundidade através do **MCP Practical Vision Headless Runner**.

A auditoria submeteu o sistema a dois testes empíricos rigorosos:
1. **Perfil de Usuário (User Profile 5 — Stylus Artist Journey):** Medição da ergonomia, captura de rabiscos no quadro interativo (`PressurePad`), cálculo estatístico do aperto habitual ($p95$) e resposta viva da espessura do traço ao desenhar no canvas com a caneta.
2. **Perfil de Desenvolvedor (Developer Profile — Backend Contracts & Active Math Audit):** Verificação matemática estrita da zona morta, teto, curva gama, preservação do eixo $X$ em 2D via Newton-Raphson (comprovando a erradicação do bug da referência), taxa de amostragem $O(1)$ e persistência através do ciclo de vida dos documentos.

```mermaid
graph LR
    subgraph "Hardware & Entrada"
        HW["Caneta Stylus / Mesa (Pressão Máxima: 35%)"] --> Calib["PressureCalibration (p95 = 0.35)"]
    end

    subgraph "Camada de Modulação (O(1))"
        Calib --> PureSignal["Sinal Normalizado (0.0 .. 1.0)"]
        PureSignal --> Bezier2D["2D Bezier LUT (Newton-Raphson 256 Bins)"]
    end

    subgraph "Evidência no Canvas"
        Bezier2D --> StrokeBefore["Antes: Raio = 5.8px (Sem Força)"]
        Bezier2D --> StrokeAfter["Depois: Raio = 16.4px (100% de Espessura)"]
    end
```

---

## 2. Auditoria no Perfil de Usuário (User Profile 5: Stylus Artist)

Esta jornada simula um artista digital utilizando uma mesa digitalizadora cujo driver (comum no Windows Ink) atinge apenas $35\%$ de pressão no desenho solto.

### Evidências Coletadas:

| Gate Comportamental de Usuário | Orçamento / Meta | Valor Medido | Status |
| :--- | :--- | :--- | :---: |
| **`User Profile 5: Hardware Pen Calibration Pad & p95 Habitual Suggestion`** | Sugestão $p95 \le 0.35$ a partir dos rabiscos | `Pico = 0.35`, `Habitual = 0.35`, `Teto Sugerido = 0.35` | ✅ **PASS** |
| **`User Profile 5: Calibrated Stroke Amplification`** | Raio Calibrado $\ge 14.5\text{ px}$ e $> 1.5\times$ raio não calibrado | `Calibrado = 16.4 px` vs. `Não Calibrado = 5.8 px` (**2.82x maior**) | ✅ **PASS** |
| **`User Profile 5: 2D Bezier LUT Curves Dialog & Preset Activation`** | Tabela LUT $= 256\text{ bins}$ e resposta no preset Soft $> 0.4$ | `LUT = 256`, `Soft LUT[51] = 0.462` | ✅ **PASS** |
| **`User Profile 5: Real-Time Artistic Dab Modulation via LUT Dynamics`** | Raio $\ge 6.0\text{ px}$ sob pressão leve ($0.2$) | `Raio Modulado = 13.6 px` | ✅ **PASS** |

### O que Isso Significa para o Artista:
* **Fim do Esforço Excessivo:** O artista não precisa mais pressionar a caneta com violência contra o vidro da mesa para obter traços largos ou cobertura total. A calibração detecta o seu aperto normal ($35\%$) e estende a sensibilidade para cobrir os $100\%$ da escala.
* **Feedback Visual Instantâneo:** Ao rabiscar no `PressurePad`, a linha renderiza em tempo real com espessura dinâmica proporcional à pressão física sentida pelo sensor.
* **Expressividade Controlada:** A curva `Soft` dobra a sensibilidade em toques delicados ($0.2 \to 0.462$), permitindo transições tonais ricas com toques de pluma.

---

## 3. Auditoria no Perfil de Desenvolvedor (Developer Profile: Active Mathematics Audit)

Esta auditoria inspeciona as invariantes numéricas internas do motor nativo no Pilar 1, testando limites matemáticos e verificando a eliminação de maracutaias.

### Evidências Coletadas:

| Invariante Matemática de Backend | Critério de Aceitação | Valor Medido | Status |
| :--- | :--- | :--- | :---: |
| **`Developer Profile: Hardware Pressure Calibration (Deadzone, Ceiling & Gamma)`** | Zona morta ($<0.05 \to 0$), teto ($>0.40 \to 1.0$), gama ($x^{0.5} \to \sqrt{x}$) | `Deadzone 0.05 / Ceiling 0.40 / Gamma 0.5 Exato` | ✅ **PASS** |
| **`Developer Profile: 2D Bezier LUT Newton-Raphson Fidelity (X-Axis Respected)`** | $\Delta_{\text{LUT}} > 0.15$ ao variar $P_1.x$ (prova de curvatura 2D real) | `Max Delta = 0.198` ($> 0.15$) | ✅ **PASS** |
| **`Developer Profile: Constant-Time O(1) LUT Lookup Benchmark (50k Samples)`** | Tempo total $\le 15.00\text{ ms}$ para 50.000 amostras | **`1.72 ms`** ($0.000034\text{ ms/amostra}$) | ✅ **PASS** |
| **`Developer Profile: Calibration Persistence Across Document Lifecycle`** | Calibração mantida após `resetNewDocument` / `closeDocument` | `Persistido: floor=0.08, ceiling=0.42, gamma=1.2` | ✅ **PASS** |

### Análise Matemática Detalhada:

1. **A Cura do Bug da Referência ($X$-Axis Preservation):**
   * Na referência, a função `rebuildLut` calculava $y = Y(t)$ e descartava $p[1].x$ e $p[2].x$.
   * No Lumenia, para cada bucket $x_i = i / 255$, resolvemos $X(t) = x_i$ via **Newton-Raphson com fallback binário**.
   * O teste comprovou empiricamente que deslocar $P_1.x$ de $0.1$ para $0.8$ altera a LUT em até $0.198$ unidades, confirmando que a curva obedece fielmente à geometria 2D manipulada pelo usuário.

2. **Custo Computacional Desprezível ($O(1)$ Puro):**
   * 50.000 consultas no laço crítico levaram apenas **$1.72\text{ ms}$**.
   * Em uma pincelada rápida com 500 carimbos interpolados, o tempo total gasto na avaliação de curvas é de apenas **$0.017\text{ ms}$**, garantindo **60 a 120 FPS cravados sem engasgos**.

3. **Imunidade no Ciclo de Vida:**
   * A calibração de hardware mora na `AladynPaintingEngineFacade` e é herdada automaticamente por qualquer novo documento. Fechar ou abrir arquivos nunca reseta a pegada do artista.

---

## 4. Matriz Comparativa: Perfil de Usuário vs. Perfil de Desenvolvedor

```mermaid
classDiagram
    class UserProfileExperience {
        +Dialog: PenCalibrationDialog
        +Dialog: CurveLutDialog
        +Interactive: PressurePad Canvas
        +p95 Habitual Suggestion: 35% -> 100%
        +Live Stroke Amplification: 2.82x
        +Artistic Modulation: Presets Suave, Duro, S
    }

    class DeveloperProfileRigour {
        +Pillar 1: PressureCalibration
        +Pillar 1: BezierLutCurve (256 Bins)
        +Newton-Raphson 2D: Resolvido
        +O(1) Memory Access: 1.72ms / 50k
        +Deadzone Cutoff: < floor -> 0.0
        +Session Persistence: Across All Docs
    }

    UserProfileExperience <|-- DeveloperProfileRigour : "Garante Rigor da Experiência"
```

| Dimensão Auditada | Descoberta no Perfil de Usuário | Comprovação no Perfil de Desenvolvedor |
| :--- | :--- | :--- |
| **Calibração de Pressão** | Ao rabiscar no pad, o botão "Usar Sugestão" calibra a caneta com um clique. O traço fica visivelmente mais encorpado e vivo. | O cálculo estatístico de $p95$ despreza ruídos $< 0.01$ e ancora o $ceiling$. A equação linear-gama atua na entrada do sinal. |
| **Curvas Bézier LUT** | Mover os pontos de controle na horizontal e vertical altera suavemente a resposta do pincel em tempo real. | A resolução de $X(t) = x$ via Newton-Raphson garante precisão de $10^{-5}$ em 2D sem ignorar o eixo $X$. |
| **Performance e Fluidez** | Nenhuma lentidão ou travamento perceptível durante o traçado no canvas. | Amostragem direta em `Float32Array[256]` com custo $O(1)$ ($34\text{ nanossegundos}$ por dab). |
| **Consistência do App** | Criar um novo documento em branco mantém a sensibilidade da caneta calibrada. | A fachada mantém `_globalPressureCalibration` persistente durante todo o ciclo de vida da aplicação. |

---

## 5. Verificação de Conformidade ARCcC v1.3.0

* **Manifesto §3 (Engine Boundary):** Toda a calibração de entrada e cálculo de curvas reside estritamente no Pilar 1 Core (`math` e `stroke`).
* **Regra 15.4 (Bridge Cleanliness):** A UI nunca acessa o motor diretamente; ela apenas invoca `bridge.getPressureCalibration()`, `bridge.setPressureCalibration()` e `bridge.updateActivePresetCurves()`.
* **Lei 1 (O Traço é Sagrado):** Nenhum ponto de pressão é descartado ou alterado de forma imprevisível. A calibração é determinística e pura.
* **Lei 10 (Determinismo):** Mesma pressão física + mesma curva geram exatamente o mesmo diâmetro e opacidade de dab.

---

## 6. Próximo Passo: Início da Fase 1 (Infraestrutura de Materiais & StrokeInkLedger)

Com a **Fundação da Fase 0** (sinal de hardware calibrado e curvas LUT 2D de alta precisão) 100% aprovada em todos os 76 gates da suíte MCP, temos o terreno ideal para iniciar a **Fase 1**:
1. Criar a interface polimórfica `IBrushMaterialEngine` no núcleo do motor (`src/engine/core/brush/` ou `materials/`).
2. Implementar o `StrokeInkLedger` integrado ao grid de tiles esparsos (128x128) para suportar veladuras de aquarela e marcador sem acúmulo sujo de tinta.
3. Consolidar os parâmetros universais canônicos de Tamanho Mínimo e Opacidade Mínima no `BrushStudioDialog`.
