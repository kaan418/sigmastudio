type Cell = string | number | null;

/** A number Excel may take as one. Codes such as 007 or 0x1A are not numbers. */
const NUMBER = /^-?(0|[1-9]\d*)(\.\d+)?(e[+-]?\d+)?$/i;
const esc = (v: unknown) => String(v ?? "").replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
const page = (table: string) =>
  `<html xmlns:x="urn:schemas-microsoft-com:office:excel"><meta charset="utf-8"><body>${table}</body></html>`;
const asText = (v: Cell) => `<td style="mso-number-format:'\\@'">${esc(v)}</td>`;

/** A result table for Word (a real table) and Excel (true numbers whatever its decimal separator is). */
export function resultTable(headers: string[], rows: Cell[][]): { text: string; html: string } {
  const cell = (v: Cell) => {
    const isNum = NUMBER.test(String(v ?? ""));
    const dec = isNum && !/e/i.test(String(v)) ? (String(v).split(".")[1]?.length ?? 0) : 0;
    return isNum
      ? `<td align="right" x:num="${v}" style="mso-number-format:'${/e/i.test(String(v)) ? "0.00E+00" : `0${dec ? "." + "0".repeat(dec) : ""}`}'">${esc(v)}</td>`
      : asText(v);
  };
  const head = headers.map((h) => `<th align="left" style="border-bottom:.75pt solid">${esc(h)}</th>`).join("");
  return {
    text: [headers.join("\t"), ...rows.map((r) => r.map((v) => v ?? "").join("\t"))].join("\n"),
    html: page(
      `<table style="border-collapse:collapse;border-top:1.5pt solid;border-bottom:1.5pt solid"><tr>${head}</tr>${rows.map((r) => `<tr>${r.map(cell).join("")}</tr>`).join("")}</table>`
    ),
  };
}

const MAX_HTML_CELLS = 200_000;

/**
 * Cells copied from the sheet, for Excel: a Turkish Excel reads the plain text 2.5 as a date, so
 * numbers travel as numbers. Codes such as 007 or 1-2 stay text. Null when plain text is enough.
 */
export function sheetTable(tsv: string, isNumeric: boolean[]): string | null {
  const rows = tsv.split("\n").map((line) => line.split("\t"));
  if (rows.length * isNumeric.length > MAX_HTML_CELLS || rows.some((r) => r.length !== isNumeric.length)) return null;
  if (rows.length === 1 && isNumeric.length === 1 && !isNumeric[0]) return null;
  const cell = (v: string, c: number) => {
    if (isNumeric[c] && NUMBER.test(v)) return `<td x:num="${v}">${v}</td>`;
    const convertible = /^[\s\d=+\-.,(]/.test(v) && !/^\d{4}-\d{2}-\d{2}$/.test(v);
    return convertible ? asText(v) : `<td>${esc(v)}</td>`;
  };
  return page(`<table>${rows.map((r) => `<tr>${r.map(cell).join("")}</tr>`).join("")}</table>`);
}

/** Puts plain text, and the same content as a table when given, on the clipboard. */
export async function putOnClipboard(text: string, html: string | null): Promise<void> {
  if (html) {
    const onCopy = (e: ClipboardEvent) => {
      e.preventDefault();
      e.clipboardData?.setData("text/plain", text);
      e.clipboardData?.setData("text/html", html);
    };
    document.addEventListener("copy", onCopy, { once: true, capture: true });
    const ok = document.execCommand("copy");
    document.removeEventListener("copy", onCopy, { capture: true });
    if (ok) return;
  }
  await navigator.clipboard.writeText(text);
}

/** The last block copied inside the app: its size is exact even when it ends with empty cells. */
let ownCopy: string | null = null;
const plain = (text: string) => text.replace(/\r\n/g, "\n");
export const rememberCopy = (text: string) => {
  ownCopy = plain(text);
};

/**
 * Repeats a copied block over the selected cells, as spreadsheets do: one value fills them all, a larger
 * block repeats when the selection is a multiple of it. With whole rows or columns selected only a
 * single value (or a single row/column) repeats, so a short list never fills a column by surprise.
 */
export function fillSelection(text: string, rows: number, cols: number, whole: boolean): string {
  const body = plain(text);
  const lines = ownCopy === body ? body.split("\n") : body.replace(/\n$/, "").split("\n");
  const block = lines.map((l) => l.split("\t"));
  const width = Math.max(...block.map((l) => l.length));
  const times = (selected: number, size: number) =>
    selected % size === 0 && (!whole || size === 1) ? selected / size : 1;
  const down = times(rows, block.length);
  const across = times(cols, width);
  if (down === 1 && across === 1) return text;
  if (down * block.length * across * width > 1_000_000) throw new Error("Selection exceeds 1,000,000 cells paste limit.");
  const wide = block.map((l) => {
    const full = [...l, ...Array<string>(width - l.length).fill("")];
    return Array.from({ length: across }, () => full.join("\t")).join("\t");
  });
  return Array.from({ length: down }, () => wide.join("\n")).join("\n");
}
