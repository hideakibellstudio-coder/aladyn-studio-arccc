/**
 * ARCcC Pillar 2 - UI Utils: Internationalization (i18n)
 * Multi-language support from day one: Portuguese (pt-BR), English (en-US), Spanish (es-ES).
 */

export type LocaleId = 'pt-BR' | 'en-US' | 'es-ES';

export interface TranslationDictionary {
  readonly appTitle: string;
  readonly menus: {
    readonly file: string;
    readonly edit: string;
    readonly image: string;
    readonly layer: string;
    readonly selection: string;
    readonly symmetry: string;
    readonly window: string;
    readonly settings: string;

    // File items
    readonly newDocumentDialog: string;
    readonly openUnifiedFile: string;
    readonly saveExportDialog: string;
    readonly closeDocument: string;
    readonly newBlank1024: string;
    readonly newStarterIllustration: string;
    readonly newFullHd: string;
    readonly newSquare: string;
    readonly openLumen: string;
    readonly saveLumen: string;
    readonly exportPng: string;

    // Edit items
    readonly undo: string;
    readonly redo: string;
    readonly clearLayer: string;
    readonly fillWithPrimary: string;
    readonly invertColors: string;
    readonly cancelStroke: string;

    // Image items
    readonly canvasSizeSection: string;
    readonly size1024x768: string;
    readonly size1280x720: string;
    readonly size1024x1024: string;
    readonly size768x1024: string;
    readonly canvasTransformSection: string;
    readonly rotate180Pixels: string;
    readonly flipHorizontalPixels: string;
    readonly flipVerticalPixels: string;
    readonly viewTransformSection: string;
    readonly rotateViewLeft15: string;
    readonly rotateViewRight15: string;
    readonly flipViewHorizontal: string;
    readonly resetView100: string;
    readonly togglePaperVisibility: string;

    // Layer items
    readonly newLayer: string;
    readonly duplicateLayer: string;
    readonly mergeDown: string;
    readonly flattenImage: string;
    readonly moveLayerUp: string;
    readonly moveLayerDown: string;
    readonly toggleLayerVisibility: string;
    readonly toggleLayerLock: string;
    readonly toggleAlphaLock: string;
    readonly toggleClippingMask: string;
    readonly deleteLayer: string;

    // Selection items
    readonly selectAll: string;
    readonly selectCenter: string;
    readonly deselect: string;
    readonly invertSelection: string;
    readonly expandSelection8: string;
    readonly contractSelection8: string;
    readonly rectSelectionTool: string;

    // Window items
    readonly workspaceModeSection: string;
    readonly workspaceModeFloating: string;
    readonly workspaceModeDock: string;
    readonly manageDockLayout: string;
    readonly toggleFullscreen: string;
    readonly toggleColorPanel: string;
    readonly toggleBrushPanel: string;
    readonly toggleNavigatorPanel: string;
    readonly toggleLayersPanel: string;
    readonly toggleAllPanels: string;
    readonly resetPanelsLayout: string;

    // Settings items
    readonly compositingSection: string;
    readonly iccProfileSection: string;
    readonly themeSection: string;
    readonly languageSection: string;
    readonly devSection: string;
    readonly toggleDevInspector: string;
    readonly toggleTileGridOverlay: string;
    readonly toggleWireframeOverlay: string;
  };
  readonly topBar: {
    readonly newCanvas: string;
    readonly exportPng: string;
    readonly saveLumen: string;
    readonly openLumen: string;
    readonly undo: string;
    readonly redo: string;
    readonly clearLayer: string;
    readonly symmetry: string;
    readonly symNone: string;
    readonly symVertical: string;
    readonly symHorizontal: string;
    readonly symQuad: string;
    readonly symRadial: string;
    readonly colorSpaceLinear: string;
    readonly colorSpaceSrgb: string;
    readonly themeDark: string;
    readonly themeGraphite: string;
    readonly themeLight: string;
    readonly devMode: string;
    readonly devModeActive: string;
  };
  readonly panels: {
    readonly colorTitle: string;
    readonly colorAdvBtn: string;
    readonly primaryColor: string;
    readonly secondaryColor: string;
    readonly swapColors: string;
    readonly swatches: string;
    readonly colorHistory: string;
    readonly iccProfile: string;
    readonly gamutWarning: string;
    readonly gamutSafe: string;
    readonly compositingSpace: string;

    readonly brushTitle: string;
    readonly brushAdvBtn: string;
    readonly toolsLabel: string;
    readonly toolBrush: string;
    readonly toolEraser: string;
    readonly toolFill: string;
    readonly toolEyedropper: string;
    readonly toolSelection: string;
    readonly toolPan: string;
    readonly toolRotate: string;
    readonly toolbarControls: string;
    readonly toolbarCollapse: string;
    readonly toolbarMove: string;
    readonly toolbarMoveHelp: string;
    readonly toolbarCenter: string;
    readonly fillTolerance: string;
    readonly fillToleranceHint: string;
    readonly selectionExpandAmount: string;
    readonly selectionExpand: string;
    readonly selectionContract: string;
    readonly toolbarActionFailed: string;
    readonly toolbarDismissError: string;
    readonly presetsLabel: string;
    readonly size: string;
    readonly opacity: string;
    readonly stabilizer: string;
    readonly flow: string;
    readonly hardness: string;
    readonly spacing: string;
    readonly wetMix: string;
    readonly roundness: string;
    readonly angle: string;
    readonly paperGrain: string;
    readonly grainStrength: string;
    readonly pressureSize: string;
    readonly pressureOpacity: string;
    readonly followTrajectory: string;

    readonly navigatorTitle: string;
    readonly zoom: string;
    readonly rotation: string;
    readonly flipHorizontal: string;
    readonly resetView: string;
    readonly fitView: string;

    readonly layersTitle: string;
    readonly layersAdvBtn: string;
    readonly addLayer: string;
    readonly duplicateLayer: string;
    readonly mergeDown: string;
    readonly deleteLayer: string;
    readonly moveUp: string;
    readonly moveDown: string;
    readonly blendMode: string;
    readonly alphaLock: string;
    readonly clippingMask: string;
    readonly paperLayer: string;
    readonly clearSelection: string;
    readonly invertSelection: string;
  };
  readonly dialogs: {
    readonly emptyTitle: string;
    readonly emptySubtitle: string;
    readonly emptyBtnNew: string;
    readonly emptyBtnOpen: string;
    readonly emptyBtnStarter: string;

    readonly newDocTitle: string;
    readonly newDocSubtitle: string;
    readonly newDocName: string;
    readonly newDocPreset: string;
    readonly newDocWidth: string;
    readonly newDocHeight: string;
    readonly newDocOrientation: string;
    readonly newDocLandscape: string;
    readonly newDocPortrait: string;
    readonly newDocDpi: string;
    readonly newDocPaperColor: string;
    readonly newDocPaperTexture: string;
    readonly newDocPaperStrength: string;
    readonly newDocColorSpace: string;
    readonly newDocIccProfile: string;
    readonly newDocStarterArtwork: string;
    readonly newDocCancel: string;
    readonly newDocCreate: string;

    readonly exportTitle: string;
    readonly exportSubtitle: string;
    readonly exportFilename: string;
    readonly exportFormat: string;
    readonly exportFormatLumenTitle: string;
    readonly exportFormatLumenDesc: string;
    readonly exportFormatPngTitle: string;
    readonly exportFormatPngDesc: string;
    readonly exportIncludePaper: string;
    readonly exportScopeLabel: string;
    readonly exportScopeAllLayers: string;
    readonly exportScopeActiveLayer: string;
    readonly exportScaleLabel: string;
    readonly exportCancel: string;
    readonly exportConfirm: string;

    readonly dockManagerTitle: string;
    readonly dockManagerSubtitle: string;
    readonly dockLeftSide: string;
    readonly dockRightSide: string;
    readonly dockMoveLeft: string;
    readonly dockMoveRight: string;
    readonly dockClose: string;
  };
  readonly dock: {
    readonly pinDrawer: string;
    readonly unpinDrawer: string;
    readonly hoverPillHint: string;
    readonly emptyDrawerHint: string;
    readonly dragPanelHint: string;
  };
  readonly statusBar: {
    readonly cursor: string;
    readonly canvas: string;
    readonly zoom: string;
    readonly rotation: string;
    readonly mirrored: string;
    readonly activeLayer: string;
    readonly selectionActive: string;
    readonly noSelection: string;
    readonly noDocument: string;
  };
  readonly devInspector: {
    readonly title: string;
    readonly subtitle: string;
    readonly tabLayout: string;
    readonly tabTiles: string;
    readonly tabArchitecture: string;
    readonly tabMcpJudge: string;
    readonly wireframeOverlay: string;
    readonly tileGridOverlay: string;
    readonly damageRectOverlay: string;
    readonly resetPanels: string;
    readonly panelX: string;
    readonly panelY: string;
    readonly panelW: string;
    readonly panelH: string;
    readonly panelVisible: string;
    readonly runSpiralFlow: string;
    readonly runMandalaFlow: string;
    readonly runOilFlow: string;
    readonly gatePassed: string;
    readonly gateFailed: string;
  };
}

export const TRANSLATIONS: Record<LocaleId, TranslationDictionary> = {
  'pt-BR': {
    appTitle: 'Aladyn Studio',
    menus: {
      file: 'Arquivo',
      edit: 'Edição',
      image: 'Imagem',
      layer: 'Camada',
      selection: 'Seleção',
      symmetry: 'Simetria',
      window: 'Janela',
      settings: 'Configurações',

      newDocumentDialog: 'Novo Documento...',
      openUnifiedFile: 'Abrir Projeto ou Imagem (.lumen / .PNG)...',
      saveExportDialog: 'Salvar Como / Exportar...',
      closeDocument: 'Fechar Documento',
      newBlank1024: 'Novo Documento em Branco (1024×768)',
      newStarterIllustration: 'Novo com Ilustração de Estúdio',
      newFullHd: 'Novo Documento HD (1280×720)',
      newSquare: 'Novo Documento Quadrado (1024×1024)',
      openLumen: 'Abrir Pacote .lumen...',
      saveLumen: 'Salvar Pacote .lumen',
      exportPng: 'Exportar Imagem .PNG',

      undo: 'Desfazer',
      redo: 'Refazer',
      clearLayer: 'Limpar Pixels (Camada / Seleção)',
      fillWithPrimary: 'Preencher com Cor Principal',
      invertColors: 'Inverter Cores da Camada',
      cancelStroke: 'Cancelar Traço em Curso',

      canvasSizeSection: 'Resolução / Tamanho do Canvas',
      size1024x768: 'Redimensionar para 1024 × 768 px (4:3)',
      size1280x720: 'Redimensionar para 1280 × 720 px (16:9)',
      size1024x1024: 'Redimensionar para 1024 × 1024 px (1:1)',
      size768x1024: 'Redimensionar para 768 × 1024 px (Retrato)',
      canvasTransformSection: 'Transformação de Pixels do Canvas',
      rotate180Pixels: 'Girar Documento 180° (Pixels)',
      flipHorizontalPixels: 'Espelhar Canvas Horizontalmente (Pixels)',
      flipVerticalPixels: 'Espelhar Canvas Verticalmente (Pixels)',
      viewTransformSection: 'Navegação & Visão da Tela',
      rotateViewLeft15: 'Girar Visão -15°',
      rotateViewRight15: 'Girar Visão +15°',
      flipViewHorizontal: 'Espelhar Visão Horizontalmente',
      resetView100: 'Resetar Visão (100% · 0°)',
      togglePaperVisibility: 'Alternar Visibilidade do Papel (Camada 0)',

      newLayer: 'Nova Camada de Pintura',
      duplicateLayer: 'Duplicar Camada Ativa',
      mergeDown: 'Mesclar com Camada Abaixo',
      flattenImage: 'Achatar Todas as Camadas Visíveis',
      moveLayerUp: 'Subir Camada na Pilha',
      moveLayerDown: 'Descer Camada na Pilha',
      toggleLayerVisibility: 'Mostrar / Ocultar Camada Ativa',
      toggleLayerLock: 'Bloquear / Desbloquear Camada Ativa',
      toggleAlphaLock: 'Alternar Bloqueio de Alfa (Alpha Lock)',
      toggleClippingMask: 'Alternar Máscara de Recorte (Clipping Mask)',
      deleteLayer: 'Excluir Camada Ativa',

      selectAll: 'Selecionar Tudo (Canvas Inteiro)',
      selectCenter: 'Selecionar Quadro Central (50%)',
      deselect: 'Cancelar Seleção',
      invertSelection: 'Inverter Seleção Ativa',
      expandSelection8: 'Expandir Seleção (+8 px)',
      contractSelection8: 'Contrair Seleção (-8 px)',
      rectSelectionTool: 'Ativar Ferramenta Seleção Retangular',

      workspaceModeSection: 'Modos de Workspace',
      workspaceModeFloating: 'Painéis Flutuantes (Livre no Viewport)',
      workspaceModeDock: 'Modo Dock (Barras & Gavetas Laterais)',
      manageDockLayout: 'Gerenciar Disposição dos Painéis no Dock...',
      toggleFullscreen: 'Alternar Tela Cheia (Fullscreen)',
      toggleColorPanel: 'Painel: Roda de Cores',
      toggleBrushPanel: 'Painel: Pincéis & Ferramentas',
      toggleNavigatorPanel: 'Painel: Navegador',
      toggleLayersPanel: 'Painel: Camadas',
      toggleAllPanels: 'Mostrar / Ocultar Todos os Painéis',
      resetPanelsLayout: 'Restaurar Posição Padrão dos Painéis',

      compositingSection: 'Espaço Matemático de Composição',
      iccProfileSection: 'Perfil de Cor ICC do Documento',
      themeSection: 'Tema Visual do Estúdio',
      languageSection: 'Idioma da Interface',
      devSection: 'Modo Desenvolvedor & Diagnóstico ARCcC',
      toggleDevInspector: 'Abrir / Fechar Inspector ARCcC em Tempo Real',
      toggleTileGridOverlay: 'Exibir Grade de Tiles 128×128 no Canvas',
      toggleWireframeOverlay: 'Exibir Fronteiras Wireframe nos Painéis',
    },
    topBar: {
      newCanvas: 'Novo',
      exportPng: 'PNG',
      saveLumen: '.lumen',
      openLumen: 'Abrir',
      undo: 'Desfazer',
      redo: 'Refazer',
      clearLayer: 'Limpar',
      symmetry: 'Simetria',
      symNone: 'Desativada (Off)',
      symVertical: 'Simetria Vertical',
      symHorizontal: 'Simetria Horizontal',
      symQuad: 'Simetria Quádrupla (4x)',
      symRadial: 'Mandala Radial (6 Eixos)',
      colorSpaceLinear: 'Luz Linear (Físico)',
      colorSpaceSrgb: 'sRGB Codificado',
      themeDark: 'Obsidian Pro',
      themeGraphite: 'Grafite Studio',
      themeLight: 'Papel Diurno',
      devMode: 'Modo Dev',
      devModeActive: 'Inspector Dev',
    },
    panels: {
      colorTitle: 'Cor',
      colorAdvBtn: 'Sliders RGB & HSV',
      primaryColor: 'Cor Principal',
      secondaryColor: 'Cor Secundária',
      swapColors: 'Alternar Cores (X)',
      swatches: 'Paleta Rápida',
      colorHistory: 'Histórico',
      iccProfile: 'Perfil de Cor ICC',
      gamutWarning: 'Alerta heurístico: cor pode exceder limites do perfil',
      gamutSafe: 'Sem alerta heurístico; não é validação ICC',
      compositingSpace: 'Espaço de Mistura',

      brushTitle: 'Pincéis & Ferramentas',
      brushAdvBtn: 'Estúdio de Pincel',
      toolsLabel: 'Ferramentas',
      toolBrush: 'Pincel (B)',
      toolEraser: 'Borracha Real (E)',
      toolFill: 'Balde de Tinta (G)',
      toolEyedropper: 'Conta-Gotas (I)',
      toolSelection: 'Seleção Retangular (M)',
      toolPan: 'Mover Tela (H · Espaço)',
      toolRotate: 'Rotacionar Vista (R)',
      toolbarControls: 'Controles avançados da barra',
      toolbarCollapse: 'Ocultar controles avançados',
      toolbarMove: 'Mover barra flutuante',
      toolbarMoveHelp: 'Arraste para mover · setas para ajustar · Shift amplia o passo',
      toolbarCenter: 'Centralizar barra (Home ou duplo clique)',
      fillTolerance: 'Tolerância do preenchimento',
      fillToleranceHint: 'Valores baixos preservam diferenças de cor; valores altos incluem tons mais próximos.',
      selectionExpandAmount: 'Deslocamento da seleção',
      selectionExpand: 'Expandir',
      selectionContract: 'Contrair',
      toolbarActionFailed: 'Não foi possível concluir o comando.',
      toolbarDismissError: 'Dispensar aviso',
      presetsLabel: 'Pincéis Predefinidos',
      size: 'Tamanho',
      opacity: 'Opacidade',
      stabilizer: 'Estabilizador',
      flow: 'Fluxo (Flow)',
      hardness: 'Dureza da Ponta',
      spacing: 'Espaçamento (Dab)',
      wetMix: 'Mistura Úmida (Óleo)',
      roundness: 'Circularidade',
      angle: 'Ângulo da Ponta',
      paperGrain: 'Textura de Papel',
      grainStrength: 'Força da Textura',
      pressureSize: 'Pressão → Tamanho',
      pressureOpacity: 'Pressão → Opacidade',
      followTrajectory: 'Seguir Direção do Traço',

      navigatorTitle: 'Navegador',
      zoom: 'Zoom',
      rotation: 'Rotação',
      flipHorizontal: 'Espelhar Visão',
      resetView: 'Resetar (100%)',
      fitView: 'Ajustar',

      layersTitle: 'Camadas',
      layersAdvBtn: 'Mesclagem & Máscaras',
      addLayer: 'Nova Camada',
      duplicateLayer: 'Duplicar',
      mergeDown: 'Mesclar Abaixo',
      deleteLayer: 'Excluir',
      moveUp: 'Subir Camada',
      moveDown: 'Descer Camada',
      blendMode: 'Modo de Mesclagem',
      alphaLock: 'Travar Alfa (Alpha Lock)',
      clippingMask: 'Recorte na Base (Clipping)',
      paperLayer: 'Camada 0 · Papel de Fundo',
      clearSelection: 'Limpar Seleção',
      invertSelection: 'Inverter Seleção',
    },
    dialogs: {
      emptyTitle: 'Nenhum Documento Aberto',
      emptySubtitle: 'Crie uma nova tela com tamanho, cor de papel, textura e perfil ICC personalizados ou abra um projeto existente (.lumen ou .PNG).',
      emptyBtnNew: 'Criar Novo Documento...',
      emptyBtnOpen: 'Abrir Arquivo (.lumen / .PNG)...',
      emptyBtnStarter: 'Abrir Ilustração Demonstrativa',

      newDocTitle: 'Criar Novo Documento',
      newDocSubtitle: 'Configure dimensões, resolução, cor/textura física do papel (Camada 0) e espaço matemático de cor.',
      newDocName: 'Nome do Projeto',
      newDocPreset: 'Predefinições de Formato',
      newDocWidth: 'Largura (px)',
      newDocHeight: 'Altura (px)',
      newDocOrientation: 'Orientação',
      newDocLandscape: 'Paisagem',
      newDocPortrait: 'Retrato',
      newDocDpi: 'Resolução (DPI)',
      newDocPaperColor: 'Cor do Papel (Camada 0)',
      newDocPaperTexture: 'Textura da Superfície do Papel',
      newDocPaperStrength: 'Intensidade da Textura no Papel',
      newDocColorSpace: 'Espaço de Mistura',
      newDocIccProfile: 'Perfil de Cor ICC',
      newDocStarterArtwork: 'Iniciar com Ilustração de Estúdio (Multi-Camadas)',
      newDocCancel: 'Cancelar',
      newDocCreate: 'Criar Documento',

      exportTitle: 'Salvar Como / Exportar Documento',
      exportSubtitle: 'Escolha como deseja salvar ou exportar seu trabalho usando os formatos nativos do motor.',
      exportFilename: 'Nome do Arquivo',
      exportFormat: 'Formato de Saída',
      exportFormatLumenTitle: 'Pacote Aberto .lumen (Projeto Completo)',
      exportFormatLumenDesc: 'Preserva todas as camadas, modos de mesclagem, máscaras, textura/cor de papel e perfil ICC.',
      exportFormatPngTitle: 'Imagem Raster .PNG (Arte Final)',
      exportFormatPngDesc: 'Exporta os pixels compostos em alta fidelidade com opção de fundo transparente e escala.',
      exportIncludePaper: 'Incluir Papel de Fundo (Desmarque para PNG Transparente)',
      exportScopeLabel: 'Camadas Exportadas',
      exportScopeAllLayers: 'Todas as Camadas Visíveis',
      exportScopeActiveLayer: 'Somente a Camada Ativa',
      exportScaleLabel: 'Escala de Exportação',
      exportCancel: 'Cancelar',
      exportConfirm: 'Baixar Arquivo',

      dockManagerTitle: 'Gerenciar Disposição do Modo Dock',
      dockManagerSubtitle: 'Escolha em qual gaveta lateral (Esquerda ou Direita) cada painel fica ancorado e sua ordem vertical.',
      dockLeftSide: 'Gaveta Esquerda',
      dockRightSide: 'Gaveta Direita',
      dockMoveLeft: '← Mover p/ Esquerda',
      dockMoveRight: 'Mover p/ Direita →',
      dockClose: 'Concluir',
    },
    dock: {
      pinDrawer: 'Fixar Gaveta (Pin) · Recolhe a barra lateral',
      unpinDrawer: 'Desafixar Gaveta (Unpin)',
      hoverPillHint: 'Passe o mouse para exibir a barra de painéis',
      emptyDrawerHint: 'Clique nos ícones da barra para acumular painéis nesta gaveta.',
      dragPanelHint: 'Arraste para mover entre as barras esquerda e direita',
    },
    statusBar: {
      cursor: 'Cursor',
      canvas: 'Tela',
      zoom: 'Zoom',
      rotation: 'Rot',
      mirrored: 'Visão Espelhada',
      activeLayer: 'Camada',
      selectionActive: 'Seleção',
      noSelection: 'Sem Seleção',
      noDocument: 'Sem Documento Aberto',
    },
    devInspector: {
      title: 'Modo Desenvolvedor · Inspector ARCcC em Tempo Real',
      subtitle: 'Análise, alteração estrutural de UI, grade esparsa de tiles 128×128 e laboratório empírico (Pilares 1 a 5)',
      tabLayout: 'Estrutura & Layout da UI',
      tabTiles: 'Motor de Tiles 128×128 & Memória',
      tabArchitecture: 'Árvore ARCcC & Contratos',
      tabMcpJudge: 'Pilar 4 & 5: Simulação MCP & Juiz',
      wireframeOverlay: 'Exibir Wireframes & Fronteiras DOM na UI',
      tileGridOverlay: 'Exibir Grade de Tiles Alocados (128×128) no Canvas',
      damageRectOverlay: 'Exibir Retângulo de Dano (Dirty Rect)',
      resetPanels: 'Restaurar Posição dos 4 Painéis',
      panelX: 'Pos X (px)',
      panelY: 'Pos Y (px)',
      panelW: 'Largura (px)',
      panelH: 'Altura (px)',
      panelVisible: 'Visível',
      runSpiralFlow: 'Simular Traço Espiral (120 Amostras)',
      runMandalaFlow: 'Simular Mandala Radial (6 Eixos)',
      runOilFlow: 'Simular Pincel a Óleo Úmido',
      gatePassed: 'APROVADO',
      gateFailed: 'REJEITADO',
    },
  },
  'en-US': {
    appTitle: 'Aladyn Studio',
    menus: {
      file: 'File',
      edit: 'Edit',
      image: 'Image',
      layer: 'Layer',
      selection: 'Selection',
      symmetry: 'Symmetry',
      window: 'Window',
      settings: 'Settings',

      newDocumentDialog: 'New Document...',
      openUnifiedFile: 'Open Project or Image (.lumen / .PNG)...',
      saveExportDialog: 'Save As / Export...',
      closeDocument: 'Close Document',
      newBlank1024: 'New Blank Document (1024×768)',
      newStarterIllustration: 'New with Studio Illustration',
      newFullHd: 'New HD Document (1280×720)',
      newSquare: 'New Square Document (1024×1024)',
      openLumen: 'Open .lumen Package...',
      saveLumen: 'Save .lumen Package',
      exportPng: 'Export .PNG Image',

      undo: 'Undo',
      redo: 'Redo',
      clearLayer: 'Clear Pixels (Layer / Selection)',
      fillWithPrimary: 'Fill with Primary Color',
      invertColors: 'Invert Layer Colors',
      cancelStroke: 'Cancel Active Stroke',

      canvasSizeSection: 'Canvas Resolution & Dimensions',
      size1024x768: 'Resize Canvas to 1024 × 768 px (4:3)',
      size1280x720: 'Resize Canvas to 1280 × 720 px (16:9)',
      size1024x1024: 'Resize Canvas to 1024 × 1024 px (1:1)',
      size768x1024: 'Resize Canvas to 768 × 1024 px (Portrait)',
      canvasTransformSection: 'Canvas Pixel Transformations',
      rotate180Pixels: 'Rotate Document 180° (Pixels)',
      flipHorizontalPixels: 'Flip Canvas Horizontally (Pixels)',
      flipVerticalPixels: 'Flip Canvas Vertically (Pixels)',
      viewTransformSection: 'Viewport Navigation & View',
      rotateViewLeft15: 'Rotate View -15°',
      rotateViewRight15: 'Rotate View +15°',
      flipViewHorizontal: 'Mirror View Horizontally',
      resetView100: 'Reset View (100% · 0°)',
      togglePaperVisibility: 'Toggle Paper Visibility (Layer 0)',

      newLayer: 'New Painting Layer',
      duplicateLayer: 'Duplicate Active Layer',
      mergeDown: 'Merge Layer Down',
      flattenImage: 'Flatten Visible Layers',
      moveLayerUp: 'Move Layer Up',
      moveLayerDown: 'Move Layer Down',
      toggleLayerVisibility: 'Show / Hide Active Layer',
      toggleLayerLock: 'Lock / Unlock Active Layer',
      toggleAlphaLock: 'Toggle Alpha Lock',
      toggleClippingMask: 'Toggle Clipping Mask',
      deleteLayer: 'Delete Active Layer',

      selectAll: 'Select All (Full Canvas)',
      selectCenter: 'Select Center Frame (50%)',
      deselect: 'Deselect',
      invertSelection: 'Invert Active Selection',
      expandSelection8: 'Expand Selection (+8 px)',
      contractSelection8: 'Contract Selection (-8 px)',
      rectSelectionTool: 'Activate Rectangular Selection Tool',

      workspaceModeSection: 'Workspace Modes',
      workspaceModeFloating: 'Floating Panels (Free Viewport)',
      workspaceModeDock: 'Dock Mode (Side Bars & Drawers)',
      manageDockLayout: 'Manage Dock Panel Layout...',
      toggleFullscreen: 'Toggle Fullscreen',
      toggleColorPanel: 'Panel: Color Wheel',
      toggleBrushPanel: 'Panel: Brushes & Tools',
      toggleNavigatorPanel: 'Panel: Navigator',
      toggleLayersPanel: 'Panel: Layers',
      toggleAllPanels: 'Show / Hide All Panels',
      resetPanelsLayout: 'Reset Panels Default Position',

      compositingSection: 'Compositing Math Space',
      iccProfileSection: 'Document ICC Color Profile',
      themeSection: 'Studio Visual Theme',
      languageSection: 'Interface Language',
      devSection: 'Developer Mode & ARCcC Diagnostics',
      toggleDevInspector: 'Open / Close Real-Time ARCcC Inspector',
      toggleTileGridOverlay: 'Show 128×128 Sparse Tile Grid on Canvas',
      toggleWireframeOverlay: 'Show DOM Wireframe Borders on Panels',
    },
    topBar: {
      newCanvas: 'New',
      exportPng: 'Export PNG',
      saveLumen: 'Save .lumen',
      openLumen: 'Open .lumen',
      undo: 'Undo',
      redo: 'Redo',
      clearLayer: 'Clear Layer',
      symmetry: 'Symmetry',
      symNone: 'Disabled (Off)',
      symVertical: 'Vertical Mirror',
      symHorizontal: 'Horizontal Mirror',
      symQuad: 'Quad Symmetry (4x)',
      symRadial: 'Radial Mandala (6-Axis)',
      colorSpaceLinear: 'Linear Light (Physical)',
      colorSpaceSrgb: 'Historical sRGB',
      themeDark: 'Obsidian Dark',
      themeGraphite: 'Studio Graphite',
      themeLight: 'Daylight Paper',
      devMode: 'Developer Mode',
      devModeActive: 'Dev Inspector Active',
    },
    panels: {
      colorTitle: 'Color',
      colorAdvBtn: 'RGB & HSV Sliders',
      primaryColor: 'Primary Color',
      secondaryColor: 'Secondary Color',
      swapColors: 'Swap Colors (X)',
      swatches: 'Quick Swatches',
      colorHistory: 'Recent',
      iccProfile: 'ICC Color Profile',
      gamutWarning: 'Heuristic alert: color may exceed profile thresholds',
      gamutSafe: 'No heuristic alert; not ICC gamut validation',
      compositingSpace: 'Compositing Space',

      brushTitle: 'Brushes & Tools',
      brushAdvBtn: 'Brush Studio',
      toolsLabel: 'Tools',
      toolBrush: 'Brush (B)',
      toolEraser: 'True Eraser (E)',
      toolFill: 'Flood Fill (G)',
      toolEyedropper: 'Eyedropper (I)',
      toolSelection: 'Rect Selection (M)',
      toolPan: 'Pan Canvas (H · Space)',
      toolRotate: 'Rotate View (R)',
      toolbarControls: 'Advanced toolbar controls',
      toolbarCollapse: 'Hide advanced controls',
      toolbarMove: 'Move floating toolbar',
      toolbarMoveHelp: 'Drag to move · arrow keys to adjust · Shift increases the step',
      toolbarCenter: 'Center toolbar (Home or double-click)',
      fillTolerance: 'Fill tolerance',
      fillToleranceHint: 'Lower values preserve subtle color differences; higher values include more similar tones.',
      selectionExpandAmount: 'Selection offset',
      selectionExpand: 'Expand',
      selectionContract: 'Contract',
      toolbarActionFailed: 'The command could not be completed.',
      toolbarDismissError: 'Dismiss warning',
      presetsLabel: 'Brush Presets',
      size: 'Size',
      opacity: 'Opacity',
      stabilizer: 'Stabilizer',
      flow: 'Flow',
      hardness: 'Tip Hardness',
      spacing: 'Dab Spacing',
      wetMix: 'Wet Mix (Oil)',
      roundness: 'Roundness',
      angle: 'Tip Angle',
      paperGrain: 'Paper Grain',
      grainStrength: 'Grain Strength',
      pressureSize: 'Pressure → Size',
      pressureOpacity: 'Pressure → Opacity',
      followTrajectory: 'Follow Stroke Direction',

      navigatorTitle: 'Navigator',
      zoom: 'Zoom',
      rotation: 'Rotation',
      flipHorizontal: 'Flip View',
      resetView: 'Reset (100%)',
      fitView: 'Fit',

      layersTitle: 'Layers',
      layersAdvBtn: 'Blending & Masks',
      addLayer: 'New Layer',
      duplicateLayer: 'Duplicate',
      mergeDown: 'Merge Down',
      deleteLayer: 'Delete',
      moveUp: 'Move Layer Up',
      moveDown: 'Move Layer Down',
      blendMode: 'Blend Mode',
      alphaLock: 'Alpha Lock',
      clippingMask: 'Clipping Mask',
      paperLayer: 'Layer 0 · Canvas Paper',
      clearSelection: 'Clear Selection',
      invertSelection: 'Invert Selection',
    },
    dialogs: {
      emptyTitle: 'No Open Document',
      emptySubtitle: 'Create a new canvas with custom dimensions, paper color, surface grain, and ICC profile, or open an existing file (.lumen or .PNG).',
      emptyBtnNew: 'Create New Document...',
      emptyBtnOpen: 'Open File (.lumen / .PNG)...',
      emptyBtnStarter: 'Open Demo Studio Illustration',

      newDocTitle: 'Create New Document',
      newDocSubtitle: 'Configure dimensions, DPI, physical paper color/grain (Layer 0), and color space.',
      newDocName: 'Project Name',
      newDocPreset: 'Size Presets',
      newDocWidth: 'Width (px)',
      newDocHeight: 'Height (px)',
      newDocOrientation: 'Orientation',
      newDocLandscape: 'Landscape',
      newDocPortrait: 'Portrait',
      newDocDpi: 'Resolution (DPI)',
      newDocPaperColor: 'Paper Color (Layer 0)',
      newDocPaperTexture: 'Paper Surface Grain',
      newDocPaperStrength: 'Paper Grain Strength',
      newDocColorSpace: 'Compositing Space',
      newDocIccProfile: 'ICC Color Profile',
      newDocStarterArtwork: 'Seed Multi-Layer Studio Illustration',
      newDocCancel: 'Cancel',
      newDocCreate: 'Create Document',

      exportTitle: 'Save As / Export Document',
      exportSubtitle: 'Choose how to save or export your project using native engine formats.',
      exportFilename: 'File Name',
      exportFormat: 'Output Format',
      exportFormatLumenTitle: 'Open .lumen Package (Full Project)',
      exportFormatLumenDesc: 'Preserves all layers, blend modes, masks, paper color/grain, and ICC profile.',
      exportFormatPngTitle: 'Raster .PNG Image (Final Artwork)',
      exportFormatPngDesc: 'Exports high-fidelity composited pixels with optional transparent background and scaling.',
      exportIncludePaper: 'Include Background Paper (Uncheck for Transparent PNG)',
      exportScopeLabel: 'Exported Layers',
      exportScopeAllLayers: 'All Visible Layers',
      exportScopeActiveLayer: 'Active Layer Only',
      exportScaleLabel: 'Export Scale',
      exportCancel: 'Cancel',
      exportConfirm: 'Download File',

      dockManagerTitle: 'Manage Dock Mode Layout',
      dockManagerSubtitle: 'Configure which side drawer (Left or Right) hosts each panel and its vertical order.',
      dockLeftSide: 'Left Drawer',
      dockRightSide: 'Right Drawer',
      dockMoveLeft: '← Move to Left',
      dockMoveRight: 'Move to Right →',
      dockClose: 'Done',
    },
    dock: {
      pinDrawer: 'Pin Drawer · Collapses dock bar',
      unpinDrawer: 'Unpin Drawer',
      hoverPillHint: 'Hover to reveal panel dock bar',
      emptyDrawerHint: 'Click panel icons on the bar to stack panels in this drawer.',
      dragPanelHint: 'Drag to move between left and right dock bars',
    },
    statusBar: {
      cursor: 'Cursor',
      canvas: 'Canvas',
      zoom: 'Zoom',
      rotation: 'Rot',
      mirrored: 'Mirrored View',
      activeLayer: 'Layer',
      selectionActive: 'Selection',
      noSelection: 'No Selection',
      noDocument: 'No Document Open',
    },
    devInspector: {
      title: 'Developer Mode · Real-Time ARCcC Inspector',
      subtitle: 'Live UI structure mutation, 128×128 sparse tile diagnostics & empirical lab (Pillars 1–5)',
      tabLayout: 'UI Structure & Layout Tree',
      tabTiles: '128×128 Tile Engine & Memory',
      tabArchitecture: 'ARCcC Tree & Contracts',
      tabMcpJudge: 'Pillar 4 & 5: MCP Sim & Judge',
      wireframeOverlay: 'Show UI DOM Wireframes & Jurisdiction Bounds',
      tileGridOverlay: 'Show Allocated 128×128 Sparse Tiles on Canvas',
      damageRectOverlay: 'Show Last Dirty Damage Rectangle',
      resetPanels: 'Reset 4 Floating Panels Geometry',
      panelX: 'Pos X (px)',
      panelY: 'Pos Y (px)',
      panelW: 'Width (px)',
      panelH: 'Height (px)',
      panelVisible: 'Visible',
      runSpiralFlow: 'Simulate 120-Sample Spiral Stroke',
      runMandalaFlow: 'Simulate 6-Axis Radial Mandala',
      runOilFlow: 'Simulate Wet Oil Impasto Stroke',
      gatePassed: 'PASSED',
      gateFailed: 'REJECTED',
    },
  },
  'es-ES': {
    appTitle: 'Aladyn Studio',
    menus: {
      file: 'Archivo',
      edit: 'Edición',
      image: 'Imagen',
      layer: 'Capa',
      selection: 'Selección',
      symmetry: 'Simetría',
      window: 'Ventana',
      settings: 'Configuración',

      newDocumentDialog: 'Nuevo Documento...',
      openUnifiedFile: 'Abrir Proyecto o Imagen (.lumen / .PNG)...',
      saveExportDialog: 'Guardar Como / Exportar...',
      closeDocument: 'Cerrar Documento',
      newBlank1024: 'Nuevo Documento en Blanco (1024×768)',
      newStarterIllustration: 'Nuevo con Ilustración de Estudio',
      newFullHd: 'Nuevo Documento HD (1280×720)',
      newSquare: 'Nuevo Documento Cuadrado (1024×1024)',
      openLumen: 'Abrir Paquete .lumen...',
      saveLumen: 'Guardar Paquete .lumen',
      exportPng: 'Exportar Imagen .PNG',

      undo: 'Deshacer',
      redo: 'Rehacer',
      clearLayer: 'Limpiar Píxeles (Capa / Selección)',
      fillWithPrimary: 'Rellenar con Color Principal',
      invertColors: 'Invertir Colores de la Capa',
      cancelStroke: 'Cancelar Trazo Activo',

      canvasSizeSection: 'Resolución y Tamaño del Lienzo',
      size1024x768: 'Redimensionar a 1024 × 768 px (4:3)',
      size1280x720: 'Redimensionar a 1280 × 720 px (16:9)',
      size1024x1024: 'Redimensionar a 1024 × 1024 px (1:1)',
      size768x1024: 'Redimensionar a 768 × 1024 px (Retrato)',
      canvasTransformSection: 'Transformación de Píxeles del Lienzo',
      rotate180Pixels: 'Girar Documento 180° (Píxeles)',
      flipHorizontalPixels: 'Voltear Lienzo Horizontalmente (Píxeles)',
      flipVerticalPixels: 'Voltear Lienzo Verticalmente (Píxeles)',
      viewTransformSection: 'Navegación y Vista',
      rotateViewLeft15: 'Girar Vista -15°',
      rotateViewRight15: 'Girar Vista +15°',
      flipViewHorizontal: 'Espejar Vista Horizontalmente',
      resetView100: 'Reiniciar Vista (100% · 0°)',
      togglePaperVisibility: 'Alternar Visibilidad del Papel (Capa 0)',

      newLayer: 'Nueva Capa de Pintura',
      duplicateLayer: 'Duplicar Capa Activa',
      mergeDown: 'Combinar con Capa Inferior',
      flattenImage: 'Aplanar Capas Visibles',
      moveLayerUp: 'Subir Capa',
      moveLayerDown: 'Bajar Capa',
      toggleLayerVisibility: 'Mostrar / Ocultar Capa Activa',
      toggleLayerLock: 'Bloquear / Desbloquear Capa Activa',
      toggleAlphaLock: 'Alternar Bloqueo Alfa',
      toggleClippingMask: 'Alternar Máscara de Recorte',
      deleteLayer: 'Eliminar Capa Activa',

      selectAll: 'Seleccionar Todo (Lienzo Completo)',
      selectCenter: 'Seleccionar Cuadro Central (50%)',
      deselect: 'Deseleccionar',
      invertSelection: 'Invertir Selección Activa',
      expandSelection8: 'Expandir Selección (+8 px)',
      contractSelection8: 'Contraer Selección (-8 px)',
      rectSelectionTool: 'Activar Herramienta Selección Rectangular',

      workspaceModeSection: 'Modos de Workspace',
      workspaceModeFloating: 'Paneles Flotantes (Libre en Viewport)',
      workspaceModeDock: 'Modo Dock (Barras y Cajones Laterales)',
      manageDockLayout: 'Gestionar Disposición de Paneles en Dock...',
      toggleFullscreen: 'Alternar Pantalla Completa',
      toggleColorPanel: 'Panel: Rueda de Color',
      toggleBrushPanel: 'Panel: Pinceles y Herramientas',
      toggleNavigatorPanel: 'Panel: Navegador',
      toggleLayersPanel: 'Panel: Capas',
      toggleAllPanels: 'Mostrar / Ocultar Todos los Paneles',
      resetPanelsLayout: 'Restaurar Posición de los Paneles',

      compositingSection: 'Espacio Matemático de Composición',
      iccProfileSection: 'Perfil de Color ICC del Documento',
      themeSection: 'Tema Visual del Estudio',
      languageSection: 'Idioma de la Interfaz',
      devSection: 'Modo Desarrollador y Diagnóstico ARCcC',
      toggleDevInspector: 'Abrir / Cerrar Inspector ARCcC en Tiempo Real',
      toggleTileGridOverlay: 'Mostrar Cuadrícula de Tiles 128×128 en Lienzo',
      toggleWireframeOverlay: 'Mostrar Bordes Wireframe en Paneles',
    },
    topBar: {
      newCanvas: 'Nuevo',
      exportPng: 'Exportar PNG',
      saveLumen: 'Guardar .lumen',
      openLumen: 'Abrir .lumen',
      undo: 'Deshacer',
      redo: 'Rehacer',
      clearLayer: 'Limpiar Capa',
      symmetry: 'Simetría',
      symNone: 'Desactivada (Off)',
      symVertical: 'Espejo Vertical',
      symHorizontal: 'Espejo Horizontal',
      symQuad: 'Simetría Cuádruple (4x)',
      symRadial: 'Mandala Radial (6 Ejes)',
      colorSpaceLinear: 'Luz Lineal (Físico)',
      colorSpaceSrgb: 'sRGB Histórico',
      themeDark: 'Obsidiana Oscuro',
      themeGraphite: 'Grafito Estudio',
      themeLight: 'Papel Diurno',
      devMode: 'Modo Desarrollador',
      devModeActive: 'Inspector Dev Activo',
    },
    panels: {
      colorTitle: 'Color',
      colorAdvBtn: 'Sliders RGB y HSV',
      primaryColor: 'Color Principal',
      secondaryColor: 'Color Secundario',
      swapColors: 'Alternar Colores (X)',
      swatches: 'Muestras Rápidas',
      colorHistory: 'Historial',
      iccProfile: 'Perfil de Color ICC',
      gamutWarning: 'Alerta heurística: el color puede superar los límites del perfil',
      gamutSafe: 'Sin alerta heurística; no es una validación ICC',
      compositingSpace: 'Espacio de Mezcla',

      brushTitle: 'Pinceles y Herramientas',
      brushAdvBtn: 'Estudio de Pincel',
      toolsLabel: 'Herramientas',
      toolBrush: 'Pincel (B)',
      toolEraser: 'Borrador Real (E)',
      toolFill: 'Cubo de Pintura (G)',
      toolEyedropper: 'Cuentagotas (I)',
      toolSelection: 'Selección Rectangular (M)',
      toolPan: 'Mover Lienzo (H · Espacio)',
      toolRotate: 'Rotar Vista (R)',
      toolbarControls: 'Controles avanzados de la barra',
      toolbarCollapse: 'Ocultar controles avanzados',
      toolbarMove: 'Mover barra flotante',
      toolbarMoveHelp: 'Arrastra para mover · flechas para ajustar · Shift amplía el paso',
      toolbarCenter: 'Centrar barra (Home o doble clic)',
      fillTolerance: 'Tolerancia de relleno',
      fillToleranceHint: 'Los valores bajos respetan diferencias de color; los altos incluyen tonos más similares.',
      selectionExpandAmount: 'Desplazamiento de selección',
      selectionExpand: 'Expandir',
      selectionContract: 'Contraer',
      toolbarActionFailed: 'No se pudo completar el comando.',
      toolbarDismissError: 'Descartar aviso',
      presetsLabel: 'Ajustes de Pincel',
      size: 'Tamaño',
      opacity: 'Opacidad',
      stabilizer: 'Estabilizador',
      flow: 'Flujo (Flow)',
      hardness: 'Dureza de Punta',
      spacing: 'Espaciado (Dab)',
      wetMix: 'Mezcla Húmeda (Óleo)',
      roundness: 'Redondez',
      angle: 'Ángulo de Punta',
      paperGrain: 'Grano de Papel',
      grainStrength: 'Fuerza de Textura',
      pressureSize: 'Presión → Tamaño',
      pressureOpacity: 'Presión → Opacidad',
      followTrajectory: 'Seguir Dirección del Trazo',

      navigatorTitle: 'Navegador',
      zoom: 'Zoom',
      rotation: 'Rotación',
      flipHorizontal: 'Voltear Vista',
      resetView: 'Reiniciar (100%)',
      fitView: 'Ajustar',

      layersTitle: 'Capas',
      layersAdvBtn: 'Fusión y Máscaras',
      addLayer: 'Nueva Capa',
      duplicateLayer: 'Duplicar',
      mergeDown: 'Combinar Abajo',
      deleteLayer: 'Eliminar',
      moveUp: 'Subir Capa',
      moveDown: 'Bajar Capa',
      blendMode: 'Modo de Fusión',
      alphaLock: 'Bloquear Alfa',
      clippingMask: 'Máscara de Recorte',
      paperLayer: 'Capa 0 · Papel de Fondo',
      clearSelection: 'Borrar Selección',
      invertSelection: 'Invertir Selección',
    },
    dialogs: {
      emptyTitle: 'Ningún Documento Abierto',
      emptySubtitle: 'Crea un nuevo lienzo con dimensiones, color de papel, textura y perfil ICC personalizados, o abre un proyecto existente (.lumen o .PNG).',
      emptyBtnNew: 'Crear Nuevo Documento...',
      emptyBtnOpen: 'Abrir Archivo (.lumen / .PNG)...',
      emptyBtnStarter: 'Abrir Ilustración Demostrativa',

      newDocTitle: 'Crear Nuevo Documento',
      newDocSubtitle: 'Configura dimensiones, DPI, color/textura del papel (Capa 0) y espacio de color.',
      newDocName: 'Nombre del Proyecto',
      newDocPreset: 'Formatos Predefinidos',
      newDocWidth: 'Ancho (px)',
      newDocHeight: 'Alto (px)',
      newDocOrientation: 'Orientación',
      newDocLandscape: 'Horizontal',
      newDocPortrait: 'Vertical',
      newDocDpi: 'Resolución (DPI)',
      newDocPaperColor: 'Color del Papel (Capa 0)',
      newDocPaperTexture: 'Textura de Superficie del Papel',
      newDocPaperStrength: 'Intensidad de Textura en Papel',
      newDocColorSpace: 'Espacio de Mezcla',
      newDocIccProfile: 'Perfil de Color ICC',
      newDocStarterArtwork: 'Iniciar con Ilustración de Estudio (Multicapa)',
      newDocCancel: 'Cancelar',
      newDocCreate: 'Crear Documento',

      exportTitle: 'Guardar Como / Exportar Documento',
      exportSubtitle: 'Elige cómo guardar o exportar tu proyecto con los formatos nativos del motor.',
      exportFilename: 'Nombre del Archivo',
      exportFormat: 'Formato de Salida',
      exportFormatLumenTitle: 'Paquete Abierto .lumen (Proyecto Completo)',
      exportFormatLumenDesc: 'Preserva todas las capas, modos de fusión, máscaras, color/textura de papel y perfil ICC.',
      exportFormatPngTitle: 'Imagen Raster .PNG (Arte Final)',
      exportFormatPngDesc: 'Exporta los píxeles compuestos en alta fidelidad con opción de fondo transparente y escala.',
      exportIncludePaper: 'Incluir Papel de Fondo (Desmarcar para PNG Transparente)',
      exportScopeLabel: 'Capas Exportadas',
      exportScopeAllLayers: 'Todas las Capas Visibles',
      exportScopeActiveLayer: 'Solo la Capa Activa',
      exportScaleLabel: 'Escala de Exportación',
      exportCancel: 'Cancelar',
      exportConfirm: 'Descargar Archivo',

      dockManagerTitle: 'Gestionar Disposición del Modo Dock',
      dockManagerSubtitle: 'Elige en qué cajón lateral (Izquierdo o Derecho) se ubica cada panel y su orden vertical.',
      dockLeftSide: 'Cajón Izquierdo',
      dockRightSide: 'Cajón Derecho',
      dockMoveLeft: '← Mover a Izquierda',
      dockMoveRight: 'Mover a Derecha →',
      dockClose: 'Listo',
    },
    dock: {
      pinDrawer: 'Fijar Cajón (Pin) · Oculta barra lateral',
      unpinDrawer: 'Desfijar Cajón (Unpin)',
      hoverPillHint: 'Pasa el cursor para mostrar la barra de paneles',
      emptyDrawerHint: 'Haz clic en los iconos de la barra para apilar paneles en este cajón.',
      dragPanelHint: 'Arrastra para mover entre las barras izquierda y derecha',
    },
    statusBar: {
      cursor: 'Cursor',
      canvas: 'Lienzo',
      zoom: 'Zoom',
      rotation: 'Rot',
      mirrored: 'Vista Espejada',
      activeLayer: 'Capa',
      selectionActive: 'Selección',
      noSelection: 'Sin Selección',
      noDocument: 'Sin Documento Abierto',
    },
    devInspector: {
      title: 'Modo Desarrollador · Inspector ARCcC en Tiempo Real',
      subtitle: 'Inspección y edición de UI, cuadrícula dispersa de tiles 128×128 y laboratorio empírico (Pilares 1–5)',
      tabLayout: 'Estructura y Layout de UI',
      tabTiles: 'Motor de Tiles 128×128 y Memoria',
      tabArchitecture: 'Árbol ARCcC y Contratos',
      tabMcpJudge: 'Pilar 4 y 5: Simulación MCP y Juez',
      wireframeOverlay: 'Mostrar Wireframes y Fronteras DOM en UI',
      tileGridOverlay: 'Mostrar Cuadrícula de Tiles (128×128) en Lienzo',
      damageRectOverlay: 'Mostrar Rectángulo de Daño (Dirty Rect)',
      resetPanels: 'Restaurar Posición de los 4 Paneles',
      panelX: 'Pos X (px)',
      panelY: 'Pos Y (px)',
      panelW: 'Ancho (px)',
      panelH: 'Alto (px)',
      panelVisible: 'Visible',
      runSpiralFlow: 'Simular Trazo Espiral (120 Muestras)',
      runMandalaFlow: 'Simular Mandala Radial (6 Ejes)',
      runOilFlow: 'Simular Pincel al Óleo Húmedo',
      gatePassed: 'APROBADO',
      gateFailed: 'RECHAZADO',
    },
  },
};
