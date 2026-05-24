import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

import "@fontsource-variable/geist";
import "@fontsource-variable/geist-mono";
import { App } from "./app";
import "./styles.css";

const storedTheme =
  typeof globalThis.localStorage?.getItem === "function"
    ? globalThis.localStorage.getItem("hiveplane-theme")
    : null;

if (storedTheme === "dark" || storedTheme === "light") {
  document.documentElement.dataset.theme = storedTheme;
}

const themeColor = document.querySelector('meta[name="theme-color"]');

if (themeColor) {
  themeColor.setAttribute(
    "content",
    storedTheme === "light" ? "#f7f8fa" : "#08090B",
  );
}

const root = document.getElementById("root");

if (!root) {
  throw new Error("Missing root element");
}

createRoot(root).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
