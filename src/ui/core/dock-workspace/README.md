# `src/ui/core/dock-workspace/` — Sistema de Docas e Gavetas

**Responsabilidade:** apresentar e interagir com as docas laterais do workspace. A atribuição dos painéis, sua visibilidade e os estados de abertura/fixação são coordenados por um reducer puro; a execução e os dados do documento continuam fora deste pacote.

## Composição

- **Barras laterais:** faixas de 54 px com botões de 44×44 px, atalhos de abertura e transferência de painéis por arrastar e soltar.
- **Gavetas:** largura de 284 px, painéis empilhados em cartões e cabeçalho com controle de fixação.
- **Pin e pílula:** a gaveta fixada recolhe a barra lateral; a pílula no topo permite revelá-la novamente.
- **Transições:** entrada, saída e reposicionamento da gaveta animados com Motion; a visibilidade inicial das duas gavetas é fechada.
- **Acessibilidade:** botões de painel expõem `aria-pressed` e as gavetas são regiões nomeadas.

## Arquivos

| Arquivo | Responsabilidade |
|---|---|
| `index.tsx` | `DockWorkspaceSystem`: barras, gavetas, pin, pílulas, arraste, fechamento externo e renderização dos painéis |
| `dock-state.ts` | Estado imutável e reducer para atribuição, visibilidade, abertura, fixação e ordenação dos painéis |
| `dock-state.test.ts` | Testes de contrato do reducer: alternância, transferência, pin, recolhimento e ordenação |
| `manifest.json` | Identidade ARCcC e exports públicos do componente |

## Fronteiras

- O reducer controla somente o estado de apresentação das docas. Não mantém estado de documento, camadas, pincéis ou pixels.
- Os painéis recebem snapshots e o `StudioBridge`; mutações de documento seguem pelo bridge até a sessão Rust.
- Não há persistência local paralela. A persistência de preferências de layout exige contrato de settings nativo Tauri.
