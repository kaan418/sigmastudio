import React from "react";
import ReactDOM from "react-dom/client";
import App from "./App";
import { ErrorBoundary } from "./components/ErrorBoundary";
import "./styles.css";

ReactDOM.createRoot(document.getElementById("root")!).render(
  <React.StrictMode>
    <ErrorBoundary
      fallback={
        <div style={{ padding: 40, fontFamily: "Segoe UI, sans-serif" }}>
          <h3>Something went wrong while drawing this window</h3>
          <p>Your data is still open. Reload the window to go on; analyses that were not saved have to be run again.</p>
          <button onClick={() => window.location.reload()}>Reload Window</button>
        </div>
      }
    >
      <App />
    </ErrorBoundary>
  </React.StrictMode>
);
