import type { OutputItem } from "./types";

type Loose = Record<string, unknown>;
const isObject = (v: unknown): v is Loose => typeof v === "object" && v !== null && !Array.isArray(v);
const text = (v: unknown) => (typeof v === "string" ? v : "");

/**
 * Analyses read from a project file, made safe to show: a damaged or hand-edited file must not
 * take the window down. Entries without a result cannot be shown and are left out.
 */
export function usableOutputs(raw: unknown): { items: OutputItem[]; skipped: number } {
  const list = Array.isArray(raw) ? raw : [];
  const seen = new Set<string>();
  const items: OutputItem[] = [];
  list.forEach((entry, i) => {
    if (!isObject(entry) || !isObject(entry.result)) return;
    const r = entry.result;
    let id = text(entry.id) || `out_saved_${i}`;
    while (seen.has(id)) id = `${id}_${i}`;
    seen.add(id);
    items.push({
      ...(entry as unknown as OutputItem),
      id,
      time: text(entry.time),
      request: isObject(entry.request) ? entry.request : undefined,
      result: {
        ...(r as unknown as OutputItem["result"]),
        title: text(r.title) || "Saved analysis",
        decision: text(r.decision),
        r_code: text(r.r_code),
        spss_syntax: text(r.spss_syntax),
        sample_note: text(r.sample_note) || null,
        guards: Array.isArray(r.guards) ? r.guards.filter(isObject) as unknown as OutputItem["result"]["guards"] : [],
        tables: (Array.isArray(r.tables) ? r.tables : []).filter(isObject).map((t) => ({
          caption: text(t.caption),
          headers: Array.isArray(t.headers) ? t.headers.map(String) : [],
          rows: (Array.isArray(t.rows) ? t.rows : []).filter(Array.isArray),
        })),
        charts: (Array.isArray(r.charts) ? r.charts : [])
          .filter((c): c is Loose => isObject(c) && isObject(c.payload))
          .map((c) => ({ ...(c as unknown as OutputItem["result"]["charts"][number]), title: text(c.title), chart_type: text(c.chart_type) })),
      },
    });
  });
  return { items, skipped: list.length - items.length };
}
