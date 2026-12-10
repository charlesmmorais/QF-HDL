import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "./styles/tokens.css";
import "./styles/app.css";
import "./i18n";

import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import { App } from "./App";
import { createEngine } from "./engine";
import { createFiles } from "./platform/files";
import { useStudio } from "./state/store";

async function start() {
  const [engine, files] = await Promise.all([createEngine(), createFiles()]);
  createRoot(document.getElementById("root")!).render(
    <StrictMode>
      <App />
    </StrictMode>,
  );
  await useStudio.getState().boot(engine, files);
}

void start();
