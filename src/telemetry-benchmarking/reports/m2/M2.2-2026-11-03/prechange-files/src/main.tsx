import {createRoot} from 'react-dom/client';
import App from './App.tsx';
import './index.css';
import initWasm from './engine-wasm/aladyn_engine.js';

initWasm()
  .catch((err) => {
    console.error('Failed to initialize Aladyn Rust Wasm Engine:', err);
  })
  .finally(() => {
    createRoot(document.getElementById('root')!).render(<App />);
  });
