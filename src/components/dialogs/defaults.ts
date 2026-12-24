import type { VariableMeta } from "../../types";
import { fold } from "./search";

/** Words of a column name, plain and lower-case: "HastaNo" and "Hasta_No" both give hasta, no. */
const words = (name: string) => fold(name.replace(/([a-zçğıöşü])([A-ZÇĞİÖŞÜ])/g, "$1 $2")).split(" ");

const NUMBERING = new Set(["id", "no", "nr", "sno", "numara", "numarasi", "barkod", "barcode"]);
const PERSON = new Set([
  "case", "row", "index", "sira", "participant", "subject", "respondent", "patient", "student", "customer", "person", "name", "surname",
  "katilimci", "denek", "hasta", "ogrenci", "musteri", "kisi", "ad", "adi", "isim", "soyad", "soyadi", "satir", "vaka",
]);
const GROUPING = new Set([
  "group", "grup", "gender", "sex", "cinsiyet", "class", "sinif", "treatment", "tedavi", "method", "yontem", "category",
  "kategori", "factor", "faktor", "operator", "machine", "makine", "region", "bolge",
]);

/** Columns that only number or name the rows ("Hasta No", "ParticipantID"): never what a test is about. */
export function numbersRows(name: string): boolean {
  const w = words(name);
  return NUMBERING.has(w[w.length - 1]) || w.every((x) => PERSON.has(x) || NUMBERING.has(x));
}

/** Variables in the order in which a window should offer them as its starting choice. */
export function startingChoices(allVars: VariableMeta[]) {
  const real = allVars.filter((v) => !numbersRows(v.name));
  const isGroup = (v: VariableMeta) =>
    v.var_type === "Text" || Object.keys(v.value_labels).length > 0 || v.measure !== "Scale" || GROUPING.has(words(v.name)[0]);
  const order = (first: VariableMeta[]) => [...first, ...real.filter((v) => !first.includes(v)), ...allVars.filter((v) => !real.includes(v))];
  const labelled = real.filter((v) => Object.keys(v.value_labels).length > 0 || v.var_type === "Text");
  const measured = order(real.filter((v) => !isGroup(v)));
  const cats = order([...labelled, ...real.filter((v) => isGroup(v) && !labelled.includes(v))]);
  const numeric = (list: VariableMeta[]) => list.filter((v) => v.var_type === "Numeric").map((v) => v.name);
  // With no grouping column at all, do not offer the measured variable as its own group.
  const group = real.some(isGroup) ? cats : [...cats.filter((v) => v !== measured[0]), ...cats.filter((v) => v === measured[0])];
  return {
    measured: numeric(measured),
    group: group.map((v) => v.name),
    /** Numeric columns as they stand in the sheet, without the ones that only number the rows. */
    inOrder: numeric(real).length ? numeric(real) : numeric(allVars),
  };
}

/** Items that belong together by name (S1, S2, S3 or Week0, Week4, Week8), when there are at least three. */
export function itemSeries(names: string[]): string[] {
  const groups = new Map<string, string[]>();
  for (const n of names) {
    const m = /^(.*?)[\s_.-]*\d+$/.exec(n);
    if (m) groups.set(m[1].toLowerCase(), [...(groups.get(m[1].toLowerCase()) ?? []), n]);
  }
  const best = [...groups.values()].sort((a, b) => b.length - a.length)[0] ?? [];
  return best.length >= 3 ? best : [];
}

const BEFORE = /^(before|pre|baseline|once|oncesi|on|ontest|ilk|test ?1|t0)\b/;
const AFTER = /^(after|post|followup|sonra|sonrasi|son|sontest|test ?2|t1)\b/;

/** The two columns of a paired test: "Pre"/"Post" or "Ön test"/"Son test" when present, else the first two. */
export function beforeAfter(measured: string[]): [string, string] {
  const pick = (re: RegExp) => measured.find((n) => words(n).some((_, i, w) => re.test(w.slice(i).join(" "))));
  const before = pick(BEFORE);
  const after = pick(AFTER);
  if (before && after && before !== after) return [before, after];
  return [measured[0] ?? "", measured[1] ?? measured[0] ?? ""];
}

/** Dependent variable to start a regression with: the column called Y, else the second of an x-y pair, else the first. */
export function dependent(measured: string[]): string {
  return measured.find((n) => ["y", "yi"].includes(words(n)[0])) ?? (measured.length === 2 ? measured[1] : measured[0] ?? "");
}
