import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { prepareApi } from "./lib/api";

prepareApi().then(() =>
  ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  ),
);
