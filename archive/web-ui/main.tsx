import React from "react";
import ReactDOM from "react-dom/client";

const root = ReactDOM.createRoot(document.getElementById("root") as HTMLElement);

// (The notch panel is native now: src-tauri/src/notch_native.rs.)
void import("./App").then(({ default: App }) =>
  root.render(
    <React.StrictMode>
      <App />
    </React.StrictMode>,
  ),
);
