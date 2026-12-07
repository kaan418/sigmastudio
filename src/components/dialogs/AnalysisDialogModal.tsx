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

  if (!dialog) return null;

  const title =
    dialog === "value_labels"
      ? `Value Labels (1 ⇄ A) — ${allVars[vlIdx]?.name ?? ""}`
      : TITLE_MAP[dialog];

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal modal-wide" onClick={(e) => e.stopPropagation()}>
        <div className="modal-head">
          <span>{title}</span>
          <button className="tb-btn" onClick={onClose}>×</button>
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
          <button className="tb-btn" onClick={onClose}>Cancel</button>
          <button
            className="tb-btn primary"
            onClick={() => submitDialogAction(dialog, s, props)}
          >
            {dialog.startsWith("t_") || dialog.startsWith("d_") ? "Apply" : "Run"}
          </button>
        </div>
      </div>
    </div>
  );
}
