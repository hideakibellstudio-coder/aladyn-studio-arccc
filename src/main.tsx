import { createRoot } from "react-dom/client";
import "./index.css";
import { createTauriNativeSessionTransport, NativeEngineSessionClient } from "./bridge/native-session-client";
import { NativeStudioBridgeAdapter } from "./bridge/native-studio-bridge-adapter";
import { installStudioBridge } from "./bridge/studio-bridge-runtime";

function renderBootstrapFailure(rootElement: HTMLElement, error: unknown): void {
  const panel = document.createElement("main");
  panel.setAttribute("role", "alert");
  panel.style.cssText = [
    "min-height:100vh",
    "display:grid",
    "place-content:center",
    "padding:48px",
    "box-sizing:border-box",
    "background:#111318",
    "color:#e8eaf0",
    "font-family:Inter,Segoe UI,sans-serif",
  ].join(";");

  const title = document.createElement("h1");
  title.textContent = "Aladyn Studio não conseguiu iniciar o motor nativo";
  title.style.cssText = "font-size:22px;margin:0 0 12px";

  const explanation = document.createElement("p");
  explanation.textContent =
    "O aplicativo exige uma sessão Rust válida dentro do Tauri. Nenhum motor alternativo foi iniciado.";
  explanation.style.cssText = "max-width:620px;color:#aeb5c2;line-height:1.6;margin:0 0 18px";

  const details = document.createElement("pre");
  details.textContent = error instanceof Error ? error.message : String(error);
  details.style.cssText =
    "max-width:760px;max-height:240px;overflow:auto;white-space:pre-wrap;padding:16px;background:#1b2029;border:1px solid #343b49;border-radius:8px;color:#ffcb9a";

  const retry = document.createElement("button");
  retry.type = "button";
  retry.textContent = "Tentar iniciar novamente";
  retry.style.cssText =
    "justify-self:start;margin-top:20px;padding:10px 16px;border:1px solid #596477;border-radius:6px;background:#273244;color:#fff;cursor:pointer";
  retry.addEventListener("click", () => window.location.reload());

  panel.append(title, explanation, details, retry);
  rootElement.replaceChildren(panel);
}

async function bootstrapStudio(): Promise<void> {
  const rootElement = document.getElementById("root");
  if (!rootElement) {
    throw new Error("Aladyn Studio root element #root was not found.");
  }

  try {
    // The transport rejects execution outside the Tauri host. There is
    // deliberately no browser, WASM, or TypeScript-engine fallback.
    const transport = createTauriNativeSessionTransport();
    const session = new NativeEngineSessionClient(transport);
    await session.bootstrap();

    // Constructor validates session identity, protocol/contract versions,
    // full-canvas RGBA8 payload, and accepted pixel-cache dimensions.
    const bridge = new NativeStudioBridgeAdapter(session);
    installStudioBridge(bridge);

    // Importing App evaluates the entire UI module graph. It must happen only
    // after the single native owner and bridge registry are ready.
    const { default: App } = await import("./App");
    createRoot(rootElement).render(<App />);
  } catch (error) {
    console.error("[Aladyn Studio] Tauri native bootstrap failed:", error);
    renderBootstrapFailure(rootElement, error);
  }
}

void bootstrapStudio();
