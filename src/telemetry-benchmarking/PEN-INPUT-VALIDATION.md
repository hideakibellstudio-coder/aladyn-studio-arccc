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
  -> NativeStudioBridgeAdapter (lotes de até 512 amostras)
  -> NativeEngineSessionClient (FIFO + sequência)
  -> Tauri IPC protocol v2
  -> NativeEngineSession (Rust + ACK da mesma sequência)
```

A instrumentação de amostras é observacional e ocorre depois que o lote correspondente é entregue à `StudioBridge`. Ela lê os mesmos objetos `PointerSample`; não aplica nova normalização, não filtra amostras e não instala outro capturador `WM_POINTER`.

A entrega nativa é observada na fronteira já existente do `NativeEngineSessionClient`: o mesmo quadro que contém `pointer_down` ou `pointer_move_batch` emite um evento local de submissão e outro de resultado. A correlação usa `sessionId + sequence`; nenhum novo comando IPC, mensagem por amostra ou campo no protocolo v2 é adicionado. O evento de confirmação só é emitido depois que a resposta com sequência compatível é validada e o quadro é adotado pelo cliente.

O gravador só aceita submissões enquanto a captura está ativa. Se a captura for finalizada com requisições em voo, mantém esses registros pendentes até a confirmação ou até a resposta se tornar incerta. As atualizações da interface usam um controlador isolado, com publicação limitada a 10 Hz e snapshots apresentados quando a aba **Developer Inspector → Caneta** está assinada. O canvas não depende de atualizações de estado do componente raiz para exibir as estatísticas.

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

O arquivo atual usa o schema `aladyn.pen-input-diagnostics/v2` (relatórios v1 anteriores continuam sendo capturas de amostras válidas, mas não contêm evidência de ACK) e contém:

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
- `summary.delivery.pointerSamplesSubmitted`: amostras contidas em quadros de ponteiro efetivamente submetidos ao transporte Tauri durante a captura.
- `summary.delivery.pointerSamplesAcknowledged`: amostras contidas em quadros que receberam resposta válida com a mesma sessão e sequência.
- `summary.delivery.pointerSamplesInFlight`: amostras submetidas cujo resultado ainda não tinha sido observado na exportação.
- `summary.delivery.pointerSamplesUnconfirmed`: amostras de quadros submetidos sem resposta válida. O host pode tê-las processado antes de uma resposta perdida; isso não é prova de perda de amostras.
- `summary.delivery.pointerRequestsSubmitted/Acknowledged/Unconfirmed/InFlight`: contagem de quadros de ponteiro em cada estado.
- `summary.delivery.lastAcknowledgedSequence`: última sequência cuja resposta foi validada pelo cliente.
- `summary.delivery.medianAckRoundTripMs/P95AckRoundTripMs`: percentis dos tempos das confirmações retidas; os registros de ACK são limitados ao tamanho do buffer.
- `summary.delivery.maxAckRoundTripMs`: maior tempo de submissão até validação e adoção da resposta observado em toda a captura.
- `deliveryEvents`: registros retidos por requisição, com sessão, sequência, contagem de amostras, timestamps da primeira/última amostra, horário monotônico de submissão, resultado, revisões e tempo de resposta.
- `windowsPenInventory` / `windowsPenInventoryQueryError`: resultado da consulta nativa associada à exportação.

Os timestamps dentro de `samples` são os de `PointerEvent.timeStamp`, no relógio relativo do WebView. `roundTripMs` é medido do início da chamada de transporte até a resposta ser decodificada, validada e adotada pelo cliente; inclui IPC, processamento no host, retorno e trabalho de decodificação/adoção. Não é RTT puro do IPC, latência de rasterização, apresentação do frame ou resposta percebida na tela.

Um ACK com sequência correspondente confirma que o host retornou com sucesso o quadro após executar suas operações. Um resultado `unconfirmed` representa compromisso incerto, não falha comprovada do host: o Rust pode ter processado a requisição antes de a resposta se perder. Se a exportação ocorrer enquanto houver quadros em voo, o relatório preserva esse estado. A faixa lógica de pressão HID não é uma contagem garantida de níveis físicos; e a pressão de PointerEvent já passou pela normalização do viewport.

## Limites e critérios de aceitação

Os testes automatizados cobrem o cálculo estatístico, limites do buffer, snapshots imutáveis, filtros de tipo de ponteiro, contagem de amostras coalescidas, batching de até 512 amostras, correlação entre sessão/sequência, confirmação e compromisso incerto, e publicação limitada aos assinantes. Eles não simulam nem comprovam resposta de hardware real.

A nova telemetria demonstra os quadros de ponteiro submetidos e os que receberam ACK do host, mas não registra ainda um contador independente dentro do motor para cada amostra aplicada, nem mede apresentação do frame na tela. Também não identifica o dispositivo físico de origem em cada PointerEvent.

Não existem ainda limites de aprovação para linearidade da pressão, ruído, tilt, taxa de amostragem ou continuidade. Definir esses limites antes de coletar linhas de base repetidas seria arbitrário. A próxima etapa é comparar relatórios v2 de traços físicos repetidos no mesmo dispositivo/driver e só então decidir quais métricas e tolerâncias representam um benchmark útil.
