import { useEffect, useRef, useState } from "react";
import { TITLE_MAP, DIALOGS_WITH_ALPHA } from "./catalog";
import { AlphaPicker } from "./CommandPalette";
import { submitDialogAction, useDialogFormState, type DialogProps } from "./dialogState";
import { DataTransformDialogs } from "./sections/DataTransformDialogs";
import { DescriptiveGraphDialogs } from "./sections/DescriptiveGraphDialogs";
import { MeansAnovaDialogs } from "./sections/MeansAnovaDialogs";
import { MultivariateQualityDialogs } from "./sections/MultivariateQualityDialogs";

export function AnalysisDialogModal(props: DialogProps) {
  const { dialog, showHints, allVars, vlIdx, onClose } = props;
  const s = useDialogFormState(props);

  // One run per click: a second click waits, and an analysis whose window was closed is dropped.
  const [running, setRunning] = useState(false);
  const runRef = useRef(0);
  useEffect(() => {
    runRef.current += 1;
    setRunning(false);
  }, [dialog]);

  if (!dialog) return null;

  const run = async () => {
    if (running) return;
    const id = ++runRef.current;
    const stillOpen = () => runRef.current === id;
    setRunning(true);
    await submitDialogAction(dialog, s, {
      ...props,
      onClose: () => {
        if (stillOpen()) onClose();
      },
      onResult: (res, req) => {
        // Columns it saved are already in the data, so that result is always shown.
        if (stillOpen() || res.save_columns?.length) props.onResult(res, req);
      },
      notify: (msg, err) => {
        if (stillOpen()) props.notify(msg, err);
      },
    });
    if (stillOpen()) setRunning(false);
  };

  const title =
    dialog === "value_labels"
      ? `Value Labels (1 ⇄ A) — ${allVars[vlIdx]?.name ?? ""}`
      : TITLE_MAP[dialog];

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal modal-wide" role="dialog" aria-modal="true" aria-labelledby="analysis-dialog-title" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span id="analysis-dialog-title">{title}</span>
          <button className="tb-btn" onClick={onClose} aria-label="Close">×</button>
        </div>

        <div className={`modal-body ${showHints ? "" : "hide-hints"}`}>
          <DataTransformDialogs dialog={dialog} s={s} />
          <DescriptiveGraphDialogs dialog={dialog} s={s} />
          <MeansAnovaDialogs dialog={dialog} s={s} />
          <MultivariateQualityDialogs dialog={dialog} s={s} />

          {/* IN-DIALOG ALPHA PICKER FOR EVERY RELEVANT TEST/CI POP-UP */}
          {DIALOGS_WITH_ALPHA.has(dialog) && (
            <AlphaPicker value={s.alphaStr} onChange={s.setAlphaStr} />
          )}
        </div>

        <div className="modal-foot">
          {dialog === "d_select_cases" && props.meta?.active_filter_label && (
            <button
              type="button"
              className="tb-btn"
              style={{ marginRight: "auto" }}
              onClick={s.clearActiveSelectCases}
            >
              Clear Filter
            </button>
          )}
          {dialog === "d_split_file" && props.meta?.split_col && (
            <button
              type="button"
              className="tb-btn"
              style={{ marginRight: "auto" }}
              onClick={s.clearActiveSplitFile}
            >
              Turn Off Split
            </button>
          )}
          <button className="tb-btn" onClick={onClose}>Cancel</button>
          <button
            className="tb-btn primary"
            disabled={running}
            onClick={run}
          >
            {running ? "Running…" : dialog.startsWith("t_") || dialog.startsWith("d_") ? "Apply" : "Run"}
          </button>
        </div>
      </div>
    </div>
  );
}
