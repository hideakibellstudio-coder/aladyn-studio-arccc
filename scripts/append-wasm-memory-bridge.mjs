import { appendFileSync, readFileSync } from 'node:fs';

const jsPath = 'src/engine-wasm/aladyn_engine.js';
const declarationPath = 'src/engine-wasm/aladyn_engine.d.ts';

const helperExport = 'export function getWasmMemory() { return wasm ? wasm.memory : null; }';
const jsSource = readFileSync(jsPath, 'utf8');
if (!jsSource.includes('export function getWasmMemory()')) {
  appendFileSync(jsPath, `\n${helperExport}\n`);
}

const declaration = 'export function getWasmMemory(): WebAssembly.Memory | null;';
const declarationSource = readFileSync(declarationPath, 'utf8');
if (!declarationSource.includes(declaration)) {
  appendFileSync(declarationPath, `\n${declaration}\n`);
}
