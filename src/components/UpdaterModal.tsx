import { useCallback, useEffect, useRef, useState } from "react";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { CheckCircle2, Download, ExternalLink, RefreshCw, ShieldCheck, X } from "lucide-react";
import { isTauriRuntime } from "../runtime";

interface Props {
  open: boolean;
  currentVersion: string;
  hasUnsavedWork: boolean;
  /** Saves the project; false when the user cancels. */
  onSaveFirst: () => Promise<boolean>;
  onClose: () => void;
}

type Status =
  | { kind: "checking" }
  | { kind: "up_to_date" }
  | { kind: "available"; update: Update }
  | { kind: "downloading"; downloaded: number; total: number | null }
  | { kind: "installed" }
  | { kind: "error"; message: string };

export function UpdaterModal({ open, currentVersion, hasUnsavedWork, onSaveFirst, onClose }: Props) {
  const [status, setStatus] = useState<Status>({ kind: "checking" });
  const [saving, setSaving] = useState(false);
  const reqSeqRef = useRef(0);
  const pendingUpdateRef = useRef<Update | null>(null);

  const releasePendingUpdate = useCallback(() => {
    const u = pendingUpdateRef.current;
    pendingUpdateRef.current = null;
    if (u) {
      u.close().catch(() => {});
    }
  }, []);

  const runCheck = useCallback(async () => {
    releasePendingUpdate();
    const seq = ++reqSeqRef.current;
    setStatus({ kind: "checking" });
    try {
      const update = await check();
      if (seq !== reqSeqRef.current) {
        if (update) update.close().catch(() => {});
        return;
      }
      if (update) {
        pendingUpdateRef.current = update;
        setStatus({ kind: "available", update });
      } else {
        setStatus({ kind: "up_to_date" });
      }
    } catch (e) {
      if (seq !== reqSeqRef.current) return;
      const msg = e instanceof Error ? e.message : String(e);
      setStatus({
        kind: "error",
        message: msg || "Could not reach GitHub Releases. You can continue working completely offline.",
      });
    }
  }, [releasePendingUpdate]);

  useEffect(() => {
    if (!open) {
      reqSeqRef.current += 1;
      releasePendingUpdate();
      return;
    }
    if (!isTauriRuntime()) {
      return;
    }
    runCheck();
    return () => {
      reqSeqRef.current += 1;
      releasePendingUpdate();
    };
  }, [open, runCheck, releasePendingUpdate]);

  const canClose = !isTauriRuntime() || (!saving && status.kind !== "downloading" && status.kind !== "installed");

  useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === "Escape" && canClose) {
        e.preventDefault();
        onClose();
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [open, canClose, onClose]);

  if (!open) return null;

  const handleInstall = async (update: Update) => {
    let downloaded = 0;
    let total: number | null = null;
    setStatus({ kind: "downloading", downloaded: 0, total: null });
    try {
      await update.downloadAndInstall((event) => {
        if (event.event === "Started") {
          total = event.data.contentLength ?? null;
          setStatus({ kind: "downloading", downloaded: 0, total });
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          setStatus({ kind: "downloading", downloaded, total });
        } else if (event.event === "Finished") {
          setStatus({ kind: "downloading", downloaded: total ?? downloaded, total });
        }
      });
      pendingUpdateRef.current = null;
      setStatus({ kind: "installed" });
      await relaunch();
    } catch (e) {
      const msg = e instanceof Error ? e.message : String(e);
      setStatus({ kind: "error", message: `Update installation failed: ${msg}` });
    }
  };

  const pct =
    status.kind === "downloading" && status.total && status.total > 0
      ? Math.min(100, Math.round((status.downloaded / status.total) * 100))
      : null;

  return (
    <div className="modal-backdrop" onClick={() => canClose && onClose()}>
      <div className="modal" style={{ maxWidth: 460 }} onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <ShieldCheck size={16} color="var(--primary)" />
            Software Update (Opt-In)
          </span>
          {canClose && (
            <button className="tb-btn ghost" onClick={onClose}>
              <X size={15} />
            </button>
          )}
        </div>
        <div className="modal-body" style={{ fontSize: 13, lineHeight: 1.55 }}>
          {!isTauriRuntime() ? (
            <>
              <div className="modal-hint" style={{ margin: 0 }}>
                <strong>Browser WASM Demo Active</strong>
                <div style={{ marginTop: 4, fontSize: 12, color: "var(--text-muted)" }}>
                  You are running the 100% client-side Rust WebAssembly engine directly in your browser. For offline native performance, Excel (<code>.xlsx/.xls</code>) import/export, and signed auto-updates, install the ~6 MB Desktop app.
                </div>
              </div>
              <div className="modal-foot">
                <button className="tb-btn" onClick={onClose}>Close</button>
                <a
                  className="tb-btn primary"
                  href="https://github.com/kaan418/sigmastudio/releases"
                  target="_blank"
                  rel="noopener noreferrer"
                  style={{ textDecoration: "none" }}
                >
                  <ExternalLink size={13} /> Download Desktop App
                </a>
              </div>
            </>
          ) : (
            <>
              <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                Current version: <strong>v{currentVersion}</strong> · Cryptographically signed GitHub Releases
              </div>

              {status.kind === "checking" && (
                <div style={{ display: "flex", alignItems: "center", gap: 10, padding: "14px 0" }}>
                  <RefreshCw size={16} className="spin" />
                  <span>Checking GitHub Releases for signed updates…</span>
                </div>
              )}

              {status.kind === "up_to_date" && (
                <div className="modal-hint" style={{ display: "flex", alignItems: "center", gap: 10, margin: 0 }}>
                  <CheckCircle2 size={18} color="#10b981" />
                  <div>
                    <strong>You&apos;re up to date!</strong>
                    <div style={{ fontSize: 12, color: "var(--text-muted)" }}>
                      SigmaStudio v{currentVersion} is the latest available release.
                    </div>
                  </div>
                </div>
              )}

              {status.kind === "available" && (
                <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                  <div className="decision-box" style={{ margin: 0 }}>
                    <strong>Update Available: v{status.update.version}</strong>
                    {status.update.date && (
                      <span style={{ marginLeft: 8, fontSize: 11.5, color: "var(--text-muted)" }}>
                        ({status.update.date})
                      </span>
                    )}
                  </div>
                  {status.update.body && (
                    <pre className="code-pre" style={{ maxHeight: 160, whiteSpace: "pre-wrap", margin: 0 }}>
                      {status.update.body}
                    </pre>
                  )}
                  <div className="modal-hint" style={{ margin: 0 }}>
                    Installing closes and restarts SigmaStudio, including its other windows.
                    {hasUnsavedWork && <strong> This window has unsaved work.</strong>}
                  </div>
                  <div className="modal-foot">
                    <button className="tb-btn" disabled={saving} onClick={onClose}>Later</button>
                    <button className={`tb-btn ${hasUnsavedWork ? "" : "primary"}`} disabled={saving} onClick={() => handleInstall(status.update)}>
                      <Download size={13} /> {hasUnsavedWork ? "Install Without Saving" : "Download & Install"}
                    </button>
                    {hasUnsavedWork && (
                      <button
                        className="tb-btn primary"
                        disabled={saving}
                        onClick={async () => {
                          setSaving(true);
                          const saved = await onSaveFirst().finally(() => setSaving(false));
                          if (saved) await handleInstall(status.update);
                        }}
                      >
                        <Download size={13} /> Save &amp; Install
                      </button>
                    )}
                  </div>
                </div>
              )}

              {status.kind === "downloading" && (
                <div style={{ display: "flex", flexDirection: "column", gap: 8, padding: "8px 0" }}>
                  <div>
                    Downloading &amp; verifying signature…{" "}
                    {pct !== null
                      ? `${pct}%`
                      : `${(status.downloaded / (1024 * 1024)).toFixed(2)} MB`}
                  </div>
                  <div style={{ height: 8, background: "var(--border)", borderRadius: 99, overflow: "hidden" }}>
                    <div
                      style={{
                        height: "100%",
                        width: `${pct ?? 45}%`,
                        background: "var(--primary)",
                        transition: "width 0.15s ease",
                      }}
                    />
                  </div>
                </div>
              )}

              {status.kind === "installed" && (
                <div className="modal-hint" style={{ margin: 0 }}>
                  <strong>Update installed.</strong> Restarting SigmaStudio…
                </div>
              )}

              {status.kind === "error" && (
                <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
                  <div className="decision-box error" style={{ margin: 0 }}>
                    <strong>Unable to check for updates:</strong> {status.message}
                  </div>
                  <div className="modal-foot">
                    <button className="tb-btn" onClick={onClose}>Close</button>
                    <button className="tb-btn primary" onClick={runCheck}>
                      <RefreshCw size={12} /> Retry
                    </button>
                  </div>
                </div>
              )}

              {status.kind === "up_to_date" && (
                <div className="modal-foot">
                  <button className="tb-btn" onClick={runCheck}>
                    <RefreshCw size={12} /> Check Again
                  </button>
                  <button className="tb-btn primary" onClick={onClose}>Close</button>
                </div>
              )}
            </>
          )}
        </div>
      </div>
    </div>
  );
}
