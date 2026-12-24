import { X } from "lucide-react";
import type { ExcelSheet } from "../types";
import { SigmaLogo } from "./SigmaLogo";

interface AddVariableModalProps {
  modal: { isText: boolean; name: string } | null;
  onChange: (next: { isText: boolean; name: string }) => void;
  onClose: () => void;
  onSubmit: (target: { isText: boolean; name: string }) => void;
}

export function AddVariableModal({ modal, onChange, onClose, onSubmit }: AddVariableModalProps) {
  if (!modal) return null;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" style={{ maxWidth: 400 }} role="dialog" aria-modal="true" aria-labelledby="add-var-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="add-var-title">{modal.isText ? "Add Text Variable" : "Add Numeric Variable"}</span>
          <button className="tb-btn ghost" onClick={onClose} aria-label="Close"><X size={15} /></button>
        </div>
        <div className="modal-body">
          <div className="field">
            <label>Variable Name</label>
            <input
              autoFocus
              value={modal.name}
              placeholder={modal.isText ? "e.g. Department" : "e.g. Score"}
              onChange={(e) => onChange({ ...modal, name: e.target.value })}
              onKeyDown={(e) => {
                if (e.key === "Enter" && modal.name.trim()) {
                  onSubmit(modal);
                }
              }}
            />
          </div>
          <div className="modal-foot">
            <button className="tb-btn" onClick={onClose}>Cancel</button>
            <button
              className="tb-btn primary"
              disabled={!modal.name.trim()}
              onClick={() => onSubmit(modal)}
            >
              Add Variable
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

interface AboutModalProps {
  open: boolean;
  isWebDemo: boolean;
  version: string;
  onClose: () => void;
  onOpenUpdater: () => void;
}

export function AboutModal({ open, isWebDemo, version, onClose, onOpenUpdater }: AboutModalProps) {
  if (!open) return null;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" style={{ maxWidth: 500 }} role="dialog" aria-modal="true" aria-labelledby="about-modal-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="about-modal-title" style={{ display: "inline-flex", alignItems: "center", gap: 8 }}>
            <SigmaLogo size={20} />
            About SigmaStudio
          </span>
          <button className="tb-btn ghost" onClick={onClose} aria-label="Close"><X size={15} /></button>
        </div>
        <div className="modal-body" style={{ fontSize: 12.5, lineHeight: 1.55 }}>
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <SigmaLogo size={44} />
            <div>
              <strong style={{ fontSize: 15 }}>SigmaStudio Desktop v{version}</strong>
              <div style={{ color: "var(--text-muted)", fontSize: 12 }}>
                100% Pure-Rust Statistical Workbench · Tauri v2 · Apache ECharts
              </div>
            </div>
          </div>
          <p style={{ margin: 0 }}>
            Open-source desktop statistical analysis software inspired by classic academic and quality-engineering workflows. Runs completely offline with native <code>.sav</code>, Excel <code>.xlsx</code>, CSV, and Word <code>.docx</code> support.
          </p>
          <div className="modal-hint" style={{ margin: 0 }}>
            <strong>License &amp; Warranty Disclaimer (MIT):</strong> This software is provided{" "}
            <strong>&ldquo;AS IS&rdquo;</strong>, without warranty of any kind, express or implied. Results used for
            critical, commercial, regulatory, or medical decisions must be independently verified by the user.
          </div>
          <p style={{ margin: 0, fontSize: 11.5, color: "var(--text-muted)" }}>
            <strong>Trademarks:</strong> SigmaStudio is an independent open-source project and is not affiliated with,
            sponsored by, or endorsed by any other statistics software vendor. All third-party trademarks belong to their
            respective owners.
          </p>
          <div className="modal-foot">
            {!isWebDemo && (
              <button className="tb-btn" onClick={onOpenUpdater}>Check for Updates</button>
            )}
            <button className="tb-btn primary" onClick={onClose}>Close</button>
          </div>
        </div>
      </div>
    </div>
  );
}

interface CloseConfirmModalProps {
  open: boolean;
  onCancel: () => void;
  onDiscard: () => void;
  onSaveAndClose: () => void;
}

export function CloseConfirmModal({ open, onCancel, onDiscard, onSaveAndClose }: CloseConfirmModalProps) {
  if (!open) return null;
  return (
    <div className="modal-backdrop" onClick={onCancel}>
      <div className="modal" style={{ maxWidth: 440 }} role="dialog" aria-modal="true" aria-labelledby="close-confirm-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="close-confirm-title">Unsaved Changes</span>
          <button className="tb-btn ghost" onClick={onCancel} aria-label="Cancel"><X size={15} /></button>
        </div>
        <div className="modal-body" style={{ fontSize: 13 }}>
          <p style={{ margin: 0 }}>You have unsaved data edits or analysis outputs. Do you want to save your SigmaStudio project before closing?</p>
          <div className="modal-foot">
            <button className="tb-btn" onClick={onCancel}>Cancel</button>
            <button className="tb-btn" onClick={onDiscard}>Discard &amp; Close</button>
            <button className="tb-btn primary" onClick={onSaveAndClose}>Save &amp; Close</button>
          </div>
        </div>
      </div>
    </div>
  );
}

export interface ConfirmRequest {
  title: string;
  text: string;
  action: string;
  onConfirm: () => void;
}

/** Asks before something that throws work away. */
export function ConfirmModal({ request, onClose }: { request: ConfirmRequest | null; onClose: () => void }) {
  if (!request) return null;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" style={{ maxWidth: 440 }} role="dialog" aria-modal="true" aria-labelledby="confirm-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="confirm-title">{request.title}</span>
          <button className="tb-btn ghost" onClick={onClose} aria-label="Cancel"><X size={15} /></button>
        </div>
        <div className="modal-body" style={{ fontSize: 13 }}>
          <p style={{ margin: 0 }}>{request.text}</p>
          <div className="modal-foot">
            <button className="tb-btn" autoFocus onClick={onClose}>Cancel</button>
            <button
              className="tb-btn primary"
              onClick={() => {
                onClose();
                request.onConfirm();
              }}
            >
              {request.action}
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}

export interface SheetChoice {
  path: string;
  fileName: string;
  sheets: ExcelSheet[];
}

interface SheetPickerModalProps {
  choice: SheetChoice | null;
  onClose: () => void;
  onPick: (choice: SheetChoice, sheet: string) => void;
}

export function SheetPickerModal({ choice, onClose, onPick }: SheetPickerModalProps) {
  if (!choice) return null;
  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal" style={{ maxWidth: 440 }} role="dialog" aria-modal="true" aria-labelledby="sheet-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="sheet-title">Choose a Worksheet</span>
          <button className="tb-btn ghost" onClick={onClose} aria-label="Cancel"><X size={15} /></button>
        </div>
        <div className="modal-body" style={{ fontSize: 13 }}>
          <p style={{ margin: 0 }}>{choice.fileName} has {choice.sheets.length} worksheets with data. Which one do you want to open?</p>
          <div style={{ display: "flex", flexDirection: "column", gap: 6, padding: 3, maxHeight: 320, overflowY: "auto" }}>
            {choice.sheets.map((sheet, i) => (
              <button
                key={sheet.name}
                className="tb-btn"
                autoFocus={i === 0}
                style={{ justifyContent: "space-between", width: "100%", flexShrink: 0 }}
                onClick={() => onPick(choice, sheet.name)}
              >
                <span>{sheet.name}</span>
                <span className="status-mono">{sheet.rows} {sheet.rows === 1 ? "row" : "rows"} × {sheet.cols} {sheet.cols === 1 ? "column" : "columns"}</span>
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
}
