import { useState } from "react";

interface TransferBoxProps {
  available: string[];
  selected: string[];
  onChange: (next: string[]) => void;
  leftTitle?: string;
  rightTitle?: string;
}

export function TransferBox({
  available,
  selected,
  onChange,
  leftTitle = "Available Variables",
  rightTitle = "Selected Variables",
}: TransferBoxProps) {
  const [hlLeft, setHlLeft] = useState<string | null>(null);
  const [hlRight, setHlRight] = useState<string | null>(null);

  const leftItems = available.filter((v) => !selected.includes(v));

  const moveRight = (name?: string | null) => {
    const target = name ?? hlLeft ?? leftItems[0];
    if (!target || selected.includes(target)) return;
    onChange([...selected, target]);
    setHlLeft(null);
  };

  const moveLeft = (name?: string | null) => {
    const target = name ?? hlRight ?? selected[selected.length - 1];
    if (!target) return;
    onChange(selected.filter((x) => x !== target));
    setHlRight(null);
  };

  return (
    <div className="transfer-box">
      <div className="transfer-col">
        <div className="transfer-title">{leftTitle} ({leftItems.length})</div>
        <div className="transfer-list">
          {leftItems.map((name) => (
            <div
              key={name}
              className={`transfer-item ${hlLeft === name ? "hl" : ""}`}
              onClick={() => setHlLeft(name)}
              onDoubleClick={() => moveRight(name)}
            >
              {name}
            </div>
          ))}
        </div>
      </div>

      <div className="transfer-actions">
        <button type="button" className="tb-btn" title="Move selected right" onClick={() => moveRight()}>→</button>
        <button type="button" className="tb-btn" title="Move selected left" onClick={() => moveLeft()}>←</button>
        <button type="button" className="tb-btn" title="Select all" onClick={() => onChange([...available])}>»</button>
        <button type="button" className="tb-btn" title="Clear all" onClick={() => onChange([])}>«</button>
      </div>

      <div className="transfer-col">
        <div className="transfer-title">{rightTitle} ({selected.length})</div>
        <div className="transfer-list">
          {selected.map((name) => (
            <div
              key={name}
              className={`transfer-item ${hlRight === name ? "hl" : ""}`}
              onClick={() => setHlRight(name)}
              onDoubleClick={() => moveLeft(name)}
            >
              {name}
            </div>
          ))}
        </div>
      </div>
    </div>
  );
}
