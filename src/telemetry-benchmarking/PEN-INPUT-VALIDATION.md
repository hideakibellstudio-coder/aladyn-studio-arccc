# Aladyn — validação de entrada de caneta

## Autoridade e fluxo observado

O inventário de dispositivos é consultado pelo host Windows através de `GetPointerDevices` e `GetPointerDeviceProperties`. Isso identifica dispositivos que o Windows enumera como caneta e as propriedades HID que eles anunciam. A enumeração não significa que a ponta esteja em contato com a superfície.

O fluxo de desenho continua único:

```text
Windows / Windows Ink
  -> WebView2 PointerEvent
  -> getCoalescedEvents()
  -> CanvasViewport: PointerSample normalizado
  -> StudioBridge.pointerDown / pointerMove
  -> NativeStudioBridgeAdapter
  -> Tauri IPC protocol v2
  -> NativeEngineSession (Rust)
```

A instrumentação é observacional e ocorre depois que o lote correspondente é entregue à `StudioBridge`. Ela lê os mesmos objetos `PointerSample`; não aplica nova normalização, não filtra amostras e não instala outro capturador `WM_POINTER`.

As atualizações da interface usam um controlador isolado, com publicação limitada a 10 Hz e assinatura somente enquanto a aba **Developer Inspector → Caneta** está aberta. O canvas não depende de atualizações de estado do componente raiz para exibir as estatísticas.

## Iniciar uma medição

1. Conecte a mesa e abra um documento no Aladyn.
2. Abra **Developer Inspector → Caneta** e aguarde o inventário Win32.
3. Clique em **Iniciar captura**.
4. Faça um conjunto de traços com a caneta. Mouse e toque são ignorados pelo gravador.
5. Clique em **Finalizar** antes de exportar.
6. Use **Exportar relatório JSON** para preservar as estatísticas, a janela bruta recente e o inventário Win32 consultado.

Comece com medições separadas para:
- Pressão: um traço contínuo variando gradualmente de leve para forte e retornando.
- Tilt: traços com inclinação mantida em orientações diferentes.
- Continuidade: traço longo em velocidade relativamente constante.
- Resposta rápida: traço curto e rápido, sem misturar essa execução com os anteriores.

Registre as condições da execução ao comparar relatórios: modelo físico e conexão, versão do driver, configurações relevantes do driver/Windows Ink, versão do Aladyn e tipo de traço. Dispositivos virtuais e de sistema podem aparecer no inventário; não trate cada linha como uma mesa física independente.

## Conteúdo e semântica do relatório

O arquivo usa o schema `aladyn.pen-input-diagnostics/v1` e contém:

- `exportedAt`: horário de exportação em ISO 8601.
- `capacity`: capacidade configurada do buffer circular (4.096 amostras no aplicativo).
- `summary.sampleCount`: número total de amostras válidas registradas na captura.
- `summary.retainedSampleCount`: número de amostras preservadas no buffer.
- `summary.droppedSamples`: amostras antigas sobrescritas quando o buffer atingiu a capacidade; não significa que o motor as perdeu.
- `summary.eventCount`: lotes de eventos Pointer entregues pelo CanvasViewport ao gravador.
- `summary.coalescedSamples`: amostras adicionais em lotes com coalescing, além da primeira amostra do lote.
- `summary.invalidSamples` e `summary.nonMonotonicTimestamps`: valores inválidos e regressões observadas na sequência temporal.
- `summary.pressureMin/Max/Mean/StdDev`: estatísticas sobre toda a captura, usando pressão normalizada pelo CanvasViewport.
- `summary.pressureP05Retained/P95Retained`: percentis da janela recente preservada, não de toda a captura.
- `summary.tiltX/YMin/Max`: extremos de tilt observados em toda a captura.
- `summary.medianSampleIntervalMs/P95SampleIntervalMs`: intervalos calculados na janela recente preservada.
- `summary.maxSampleIntervalMs`: maior intervalo não negativo observado em toda a captura.
- `samples`: registros de pressão, tilt e timestamp da janela recente, em ordem cronológica.
- `windowsPenInventory` / `windowsPenInventoryQueryError`: resultado da consulta nativa associada à exportação.

Os timestamps são os de `PointerEvent.timeStamp`, no relógio relativo do WebView. Eles não medem ida e volta do IPC, tempo até ACK do Rust, latência de rasterização ou latência percebida na tela. A faixa lógica de pressão HID não é uma contagem garantida de níveis físicos; e a pressão de PointerEvent já passou pela normalização do viewport.

## Limites e critérios de aceitação

Os testes automatizados cobrem o cálculo estatístico, limites do buffer, snapshots imutáveis, filtros de tipo de ponteiro, contagem de amostras coalescidas e publicação limitada aos assinantes. Eles não simulam nem comprovam resposta de hardware real.

Não existem ainda limites de aprovação para linearidade da pressão, ruído, tilt, taxa de amostragem ou continuidade. Definir esses limites antes de coletar linhas de base repetidas seria arbitrário. A próxima etapa é comparar relatórios de traços físicos repetidos no mesmo dispositivo/driver e então decidir quais métricas e tolerâncias representam um benchmark útil.
