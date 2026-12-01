# `src/ui/core/floating-toolbar/` — Canvas Floating Toolbar

**Responsabilidade:** superfície contextual de comandos do canvas. Operações de documento são encaminhadas pelo `StudioBridge` até a sessão Rust nativa; transformações de câmera são estado de apresentação da UI e nunca alteram pixels do documento.

## Barra principal

- Sete ferramentas: Pincel, Borracha, Preenchimento, Conta-gotas, Seleção, Mão e Rotação.
- Atalhos: B, E, G, I, M, H e R. Espaço + arrasto ativa temporariamente a Mão sem trocar a ferramenta selecionada.
- Desfazer/refazer com habilitação derivada do histórico aceito pelo motor.
- Amostras visuais das cores primária e secundária, com troca pela ponte nativa.
- Ações assíncronas da ponte são observadas; falhas deixam de ser silenciosas e geram aviso dispensável na barra.

## Painel contextual avançado

- **Simetria:** desligada, vertical, horizontal, quadrante e radial de seis eixos, por `setSymmetryMode`.
- **Seleção:** selecionar tudo, inverter, limpar e expandir/contrair com deslocamento ajustável entre 1 e 64 px; dimensões e estado invertido são apresentados quando aplicável.
- **Preenchimento:** tolerância inteira de 0 a 255. O valor é mantido como configuração da interface e enviado no comando `floodFill`; a execução continua sendo responsabilidade Rust.
- **Câmera:** zoom de 1,2× por passo com âncora no centro, rotação em passos de 15°, espelhamento horizontal, reset e enquadramento.
- A ferramenta Rotação aceita arrasto angular em torno do centro; em um raio inferior a 48 px usa deslocamento horizontal para evitar instabilidade geométrica no pivô.

## Ergonomia e acessibilidade

- A barra e o painel avançado são limitados à área útil entre as gavetas, usando a largura real medida da barra.
- O painel avançado usa uma coluna abaixo de 520 px de largura útil e duas colunas a partir desse limite; a altura máxima acompanha o espaço efetivo acima ou abaixo da barra.
- O painel escolhe abrir acima ou abaixo conforme o espaço vertical disponível e calcula seu próprio centro horizontal para não ficar escondido atrás das gavetas.
- Alça com pointer capture, duplo clique ou Home para centralizar e setas para ajuste fino (8 px; Shift = 32 px).
- Estados acessíveis `aria-pressed`, `aria-expanded`, `aria-controls`, nomes e foco visível.
- Painel avançado fecha ao clicar fora ou pressionar Escape.
- Textos de ferramentas e comandos estão nos três idiomas suportados pelo aplicativo.

## Fronteiras arquiteturais

- A barra não implementa algoritmos de pintura, seleção ou preenchimento. Ela apresenta controles e encaminha operações; o estado aceito e a execução de documento pertencem à sessão Rust.
- Zoom, pan, rotação e espelhamento são transformações da câmera, não operações destrutivas nem entradas no histórico do documento.
- Preferências permanentes de posição, visibilidade ou personalização ainda não são persistidas. Um futuro editor de comandos deve usar contrato/settings nativo Tauri, sem persistência paralela em `localStorage`.
