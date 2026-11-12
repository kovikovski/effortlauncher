import React from "react";
import ReactDOM from "react-dom/client";
// Шрифты вшиты в лаунчер (лицензия OFL): интерфейс выглядит одинаково, есть они в системе
// или нет. Какой из них главный — выбирает человек в настройках.
import "./fonts.css";
import App from "./App";
import { installNativeFeel } from "./nativeFeel";

installNativeFeel();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
