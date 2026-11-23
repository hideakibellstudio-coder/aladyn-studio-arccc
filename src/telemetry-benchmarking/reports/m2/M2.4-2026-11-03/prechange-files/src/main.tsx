import { createRoot } from 'react-dom/client';
import './index.css';
import initWasm from './engine-wasm/aladyn_engine.js';
import { loadApplicationAfterWasmInitialization } from './wasm-bootstrap';

async function bootstrapStudio(): Promise<void> {
  const { default: App } = await loadApplicationAfterWasmInitialization(
    () => initWasm(),
    () => import('./App.tsx'),
    (error) => {
      console.error('Failed to initialize Aladyn Rust Wasm Engine; using TypeScript fallback:', error);
    }
  );

  const rootElement = document.getElementById('root');
  if (!rootElement) {
    throw new Error('Aladyn Studio root element #root was not found.');
  }

  createRoot(rootElement).render(<App />);
}

void bootstrapStudio().catch((error) => {
  console.error('Failed to bootstrap Aladyn Studio:', error);
});
