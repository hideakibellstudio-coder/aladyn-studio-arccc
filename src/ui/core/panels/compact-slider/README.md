# `src/ui/core/panels/compact-slider/` — Slider Compacto Preenchido (Lumenia V2)

**Responsabilidade:** Componente atômico de controle deslizante preenchido proporcionalmente com botões laterais quadrados de passo (`-` e `+`) e texto centralizado (`Prefixo ValorUnidade`), alinhado ao `CompactSlider` e `LayersOpacitySliderWidget` do Design System Lumenia V2.

## Porta de entrada

`import { CompactSlider } from '../compact-slider';`

## Regras ARCcC

- **Puro de UI (View):** Não armazena estado de domínio; exibe `value` e emite `onChange(nextValue)`.
- **Acessibilidade:** Preserva `<input type="range" aria-label={...} />` para leitores de tela e navegação por teclado, além de botões explícitos de incremento/decremento.
