import React from "react";
import ReactDOM from "react-dom/client";
// Шрифт вшит в лаунчер (лицензия OFL): интерфейс выглядит одинаково, есть он в системе или нет.
import "@fontsource/jetbrains-mono/400.css";
import "@fontsource/jetbrains-mono/500.css";
import "@fontsource/jetbrains-mono/700.css";
import App from "./App";
import { installNativeFeel } from "./nativeFeel";

installNativeFeel();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
