import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import { App } from "./App";
import { LibraryProvider } from "./data/library";
import "./styles.css";

const root = document.getElementById("root");
if (!root) throw new Error("The #root element is missing from index.html.");

createRoot(root).render(
  <StrictMode>
    <LibraryProvider>
      <App />
    </LibraryProvider>
  </StrictMode>,
);
