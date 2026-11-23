import fs from 'node:fs';
import path from 'node:path';

const root = process.cwd();
const outDir = path.join(root, 'src/telemetry-benchmarking/reports/m2/M2-2026-11-02');
const read = (relative) => fs.readFileSync(path.join(root, relative), 'utf8');
const lines = (relative) => read(relative).split(/\r?\n/);
const locate = (relative, pattern) => {
  const source = lines(relative);
  const index = source.findIndex((line) => pattern.test(line));
  return index < 0 ? null : { file: relative, line: index + 1, excerpt: source[index].trim() };
};
const allLines = (relative, pattern) => {
  const source = lines(relative);
  return source.flatMap((line, index) => pattern.test(line)
    ? [{ file: relative, line: index + 1, excerpt: line.trim() }]
    : []);
};
const walk = (dir, result = []) => {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    if (entry.name === 'node_modules' || entry.name === 'reports' || entry.name === 'dist') continue;
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) walk(full, result);
    else if (/\.(?:ts|tsx|js|jsx)$/.test(entry.name)) result.push(full);
  }
  return result;
};

const main = 'src-tauri/src/main.rs';
const uiBridge = 'src/ui/infrastructure/bridge-client/index.ts';
const bridge = 'src/bridge/core/bindings/index.ts';
const viewport = 'src/ui/core/canvas-viewport/index.tsx';
const uiBoundary = 'src/ui/boundary/index.tsx';
const tauriAdapter = 'src/bridge/tauri/index.ts';

const sourceFiles = walk(path.join(root, 'src'));
const sourceText = sourceFiles.map((file) => fs.readFileSync(file, 'utf8')).join('\n');
const uiFiles = walk(path.join(root, 'src/ui'));
const uiSource = uiFiles.map((file) => fs.readFileSync(file, 'utf8')).join('\n');

const commandNames = [
  'native_begin_stroke',
  'native_continue_stroke',
  'native_end_stroke',
  'native_undo',
  'native_redo',
];

const audit = {
  schema: 'aladyn.m2.static-authority-audit.v1',
  generatedAt: new Date().toISOString(),
  classification: 'STATIC_SOURCE_AUDIT_NOT_RUNTIME_SHARED_STATE_PROOF',
  workspace: 'aladyn-studio-—-arccc-digital-painting-engine',
  checks: [],
  conclusion: {},
};

function record(id, expected, evidence, detail, confirmed = Boolean(evidence && evidence.length)) {
  audit.checks.push({
    id,
    result: confirmed ? 'CONFIRMED' : 'NOT_CONFIRMED',
    expected,
    evidence: evidence || [],
    detail,
  });
}

record(
  'HOST_APPSTATE_OWNS_ENGINE',
  'Tauri AppState stores an AladynPaintingEngineFacade behind Mutex',
  [
    locate(main, /pub struct AppState/),
    locate(main, /pub engine:\s*Mutex<AladynPaintingEngineFacade>/),
  ].filter(Boolean),
  'Confirms a native-process Engine instance owned by Tauri state.'
);

record(
  'HOST_INITIALIZES_OPEN_DOCUMENT',
  'Tauri constructs its Engine with startWithOpenDocument=true and seedStarterArtwork=true',
  [locate(main, /AladynPaintingEngineFacade::new\(1024,\s*768,\s*true,\s*true\)/)].filter(Boolean),
  'The host initial document state differs from the UI singleton configuration.'
);

record(
  'UI_OWNS_SEPARATE_BRIDGE_INSTANCE',
  'The UI module creates its own EngineBridgeClient instance',
  [locate(uiBridge, /new EngineBridgeClient\(1024,\s*768,\s*false,\s*false\)/)].filter(Boolean),
  'The UI singleton is a distinct JavaScript/WebView object, initially without an open document.'
);

record(
  'BRIDGE_SELECTS_WASM_OR_TYPESCRIPT',
  'EngineBridgeClient constructs WASM when memory is available and otherwise a TypeScript facade',
  [
    locate(bridge, /if \(getWasmMemory\(\)\)/),
    locate(bridge, /new WasmAladynEngineFacade/),
    locate(bridge, /if \(!this\._wasmEngine\)/),
    locate(bridge, /new AladynPaintingEngineFacade/),
  ].filter(Boolean),
  'The normal UI route is WebView-owned WASM or TypeScript fallback, not the Tauri AppState.'
);

record(
  'UI_POINTER_EVENTS_TARGET_LOCAL_BRIDGE',
  'CanvasViewport calls EngineBridgeClient pointer methods directly',
  [
    locate(viewport, /bridge\.pointerDown\(/),
    locate(viewport, /bridge\.pointerMove\(/),
    locate(viewport, /bridge\.pointerUp\(\)/),
    locate(viewport, /bridge\.cancelActiveStroke\(\)/),
  ].filter(Boolean),
  'These event handlers are synchronous calls against the supplied UI bridge.'
);

record(
  'UI_UNDO_REDO_TARGET_LOCAL_BRIDGE',
  'UI controls invoke undo/redo on EngineBridgeClient',
  [
    locate('src/ui/core/top-bar/index.tsx', /bridge\.undo\(\)/),
    locate('src/ui/core/top-bar/index.tsx', /bridge\.redo\(\)/),
    locate('src/ui/core/floating-toolbar/index.tsx', /bridge\.undo\(\)/),
    locate('src/ui/core/floating-toolbar/index.tsx', /bridge\.redo\(\)/),
  ].filter(Boolean),
  'Undo/Redo remain on the same local bridge object as pointer events.'
);

record(
  'HOST_STROKE_COMMANDS_REGISTERED',
  'Tauri registers native stroke, undo and redo commands',
  commandNames.flatMap((name) => allLines(main, new RegExp('\\b' + name + '\\b'))),
  'Commands exist in the host handler, but registration alone does not make the UI call them.'
);

record(
  'UI_DOES_NOT_INVOKE_NATIVE_STROKE_COMMANDS',
  'No native stroke/undo/redo command identifiers are referenced in src/ui',
  uiSource.includes('native_begin_stroke') ||
    uiSource.includes('native_continue_stroke') ||
    uiSource.includes('native_end_stroke') ||
    uiSource.includes('native_undo') ||
    uiSource.includes('native_redo')
      ? null
      : [{ scope: 'src/ui/**', matches: 0 }],
  'Absence is scoped to UI TypeScript/TSX source; this is a static search, not an execution trace.'
);

record(
  'TAURI_ADAPTER_HAS_NO_UI_CONSUMER',
  'TauriDesktopBridge is not imported or instantiated by UI source',
  uiSource.includes('TauriDesktopBridge')
    ? null
    : [{ scope: 'src/ui/**', matches: 0 }],
  'The adapter file defines TauriDesktopBridge; no consumer exists in src/ui.'
);

record(
  'TAURI_ADAPTER_INVOKE_IS_ASYNC',
  'Tauri adapter invokes host commands with asynchronous methods',
  [
    locate(tauriAdapter, /public static async getNativeTablets/),
    locate(tauriAdapter, /public static async getNativeEngineStats/),
    locate(tauriAdapter, /public static async saveArtworkNative/),
    locate(tauriAdapter, /await tauri\.core\.invoke/),
  ].filter(Boolean),
  'Tauri IPC calls return through async/await while EngineBridgeClient UI methods expose synchronous calls.'
);

record(
  'ENGINEBRIDGE_MUTATIONS_ARE_SYNCHRONOUS',
  'Core UI bridge pointer/document operations are synchronous methods',
  [
    locate(bridge, /public pointerDown\(sample: PointerSample\): void/),
    locate(bridge, /public pointerMove\(sample: PointerSample,/),
    locate(bridge, /public pointerUp\(\): void/),
    locate(bridge, /public createDocument\(spec: CreateDocumentSpec\): void/),
    locate(bridge, /public importLumenJson\(json: string\): void/),
    locate(bridge, /public exportLumenJson\(\): string/),
  ].filter(Boolean),
  'A direct replacement with async IPC would require a public API/lifecycle redesign, not a command-name substitution.'
);

record(
  'UI_OPEN_LOAD_USES_BROWSER_FILE_READER',
  'The UI reads .lumen and raster files through FileReader and imports them into the local bridge',
  [
    locate(uiBoundary, /new FileReader\(\)/),
    locate(uiBoundary, /bridge\.importLumenJson\(reader\.result\)/),
    locate(uiBoundary, /bridge\.importRasterImageRgba\(/),
  ].filter(Boolean),
  'No native Tauri document-load command is used by the UI file-open workflow.'
);

record(
  'UI_SAVE_EXPORT_USES_LOCAL_BRIDGE_AND_BROWSER_DOWNLOAD',
  'The UI exports .lumen/.png from EngineBridgeClient then uses Blob/data URL download',
  [
    locate(uiBoundary, /bridge\.exportLumenJson\(\)/),
    locate(uiBoundary, /bridge\.renderExportBuffer\(options\)/),
    locate(uiBoundary, /new Blob\(\[json\]/),
    locate(uiBoundary, /a\.download\s*=/),
  ].filter(Boolean),
  'The native save_artwork_file adapter is not part of this UI save/export path.'
);

const hostSource = read(main);
const hostLines = hostSource.split(/\r?\n/);
const hostCommandDefinitions = hostLines.flatMap((line, index) => {
  if (line.trim() !== '#[tauri::command]') return [];
  const declaration = (hostLines[index + 1] || '').trim();
  if (!declaration.startsWith('fn ')) return [];
  return [declaration.slice(3).split('(')[0]];
});
const requiredNativeDocumentCommands = [
  'native_create_document',
  'native_close_document',
  'native_import_lumen',
  'native_export_lumen',
  'native_render_export_buffer',
  'native_get_composited_pixels',
];
const missingNativeDocumentCommands = requiredNativeDocumentCommands.filter(
  (name) => !hostCommandDefinitions.includes(name)
);

record(
  'HOST_LACKS_EXPOSED_DOCUMENT_LIFECYCLE_AND_PIXEL_COMMANDS',
  'main.rs does not expose create/open/import/export document or composited-pixel read commands',
  missingNativeDocumentCommands.map((name) => ({ file: main, missingCommand: name })),
  'The Rust facade has document/export functions internally, but main.rs exposes no Tauri commands for the UI to operate that lifecycle or read document pixels.',
  missingNativeDocumentCommands.length === requiredNativeDocumentCommands.length
);

const hostCommandHits = commandNames.reduce((count, name) => count + (sourceText.match(new RegExp('\\b' + name + '\\b', 'g')) || []).length, 0);
const adapterConsumers = sourceFiles.flatMap((file) => {
  if (file.endsWith(path.normalize('src/bridge/tauri/index.ts'))) return [];
  const text = fs.readFileSync(file, 'utf8');
  return [...text.matchAll(/\bTauriDesktopBridge\b/g)].map((hit) => ({
    file: path.relative(root, file).replaceAll('\\', '/'),
    offset: hit.index,
  }));
});

audit.conclusion = {
  sharedSingleEngineProven: false,
  separateHostAndUiEngineConstructionConfirmed: true,
  nativeCommandsRegistered: commandNames.every((name) => read(main).includes(name)),
  nativeStrokeCommandReferencesInUi: (uiSource.match(/\bnative_(?:begin|continue|end)_stroke|native_(?:undo|redo)\b/g) || []).length,
  tauriAdapterConsumersOutsideDefinition: adapterConsumers.length,
  nativeCommandIdentifierOccurrencesInFrontendSrc: hostCommandHits,
  hostCommandDefinitions,
  missingNativeDocumentCommands,
  integrationGate: 'BLOCKED_BY_SPLIT_OWNERSHIP_AND_INCOMPLETE_NATIVE_DOCUMENT_API',
  runtimeChoice: 'NOT_DECIDED',
  recommendedNextGate: 'ARCHITECTURE_SPIKE_FOR_ONE_AUTHORITY_WITH_FULL_DOCUMENT_LIFECYCLE_PIXEL_TRANSPORT_AND_UI_CONTRACT',
};

const output = path.join(outDir, 'M2-static-authority-audit.json');
fs.mkdirSync(outDir, { recursive: true });
fs.writeFileSync(output, JSON.stringify(audit, null, 2) + '\n', 'utf8');
console.log(JSON.stringify({
  output,
  classification: audit.classification,
  checks: audit.checks.length,
  confirmed: audit.checks.filter((check) => check.result === 'CONFIRMED').length,
  notConfirmed: audit.checks.filter((check) => check.result !== 'CONFIRMED').map((check) => check.id),
  conclusion: audit.conclusion,
}, null, 2));
