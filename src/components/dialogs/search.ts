import { ANALYSIS_CATALOG, type CatalogItem } from "./catalog";

/** Other everyday names for a command. */
const ALSO: Record<string, string> = {
  missing_pattern: "missing data",
  t_stack: "melt wide to long pivot",
  t_unstack: "long to wide pivot",
  t_aggregate: "pivot",
  t_impute: "missing data",
  frequencies: "frequency percentage pie chart mode",
  descriptives: "statistics standard deviation confidence interval summary",
  normality: "kolmogorov smirnov shapiro",
  one_sample_t: "ttest",
  two_sample_t: "ttest independent groups",
  paired_t: "ttest dependent",
  one_way_anova: "tukey hsd posthoc post hoc one way effect size",
  two_way_anova: "two way",
  one_proportion: "z test",
  two_proportions: "z test",
  summarized_test: "z test",
  regression: "multiple predict",
  chisquare: "cross tabulation chi squared crosstab",
  power: "sample size",
  probability: "critical value z table t table",
  g_boxplot: "box plot whisker",
  g_scatter: "scatterplot",
  g_dotplot: "dot plot",
  means: "compare means group means average",
  g_bar: "bar graph",
};

/** Lower-case letters and digits only, so "Ölçüm_No" and "olcum no" are the same. */
export const fold = (s: string) =>
  s.toLocaleLowerCase("tr").replace(/ı/g, "i").replace(/\b([a-z])-\1\b/g, "$1$1").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, " ").trim();

const FILLER = new Set(["analysis", "test", "the", "for", "of", "a", "an", "run", "how", "to", "my"]);

/** Letters to add, drop, change or swap to turn one word into the other. */
function distance(a: string, b: string): number {
  let before: number[] = [];
  let prev = Array.from({ length: b.length + 1 }, (_, i) => i);
  for (let i = 1; i <= a.length; i++) {
    const row = [i];
    for (let j = 1; j <= b.length; j++) {
      const same = a[i - 1] === b[j - 1];
      row[j] = Math.min(prev[j] + 1, row[j - 1] + 1, prev[j - 1] + (same ? 0 : 1));
      if (i > 1 && j > 1 && a[i - 1] === b[j - 2] && a[i - 2] === b[j - 1]) row[j] = Math.min(row[j], before[j - 2] + 1);
    }
    before = prev;
    prev = row;
  }
  return prev[b.length];
}

/** Every typed word must match the start of a word; commands named that way come first. */
export function searchCommands(query: string): CatalogItem[] {
  const words = fold(query).split(" ").filter(Boolean);
  if (!words.length) return ANALYSIS_CATALOG;
  const exact = (text: string, w: string) => ` ${text} `.includes(w.length < 2 ? ` ${w} ` : ` ${w}`);
  // Word endings: "correlate" and "correlation" share their beginning.
  const stem = (text: string, w: string) =>
    exact(text, w) || (w.length >= 6 && exact(text, w.slice(0, Math.max(4, Math.ceil(w.length * 0.6)))));
  const near = (text: string, w: string) =>
    stem(text, w) || (w.length >= 5 && text.split(" ").some((t) => distance(w, t) <= (w.length >= 8 ? 2 : 1)));
  // Words that fit almost every command only count when nothing else was typed.
  const telling = words.filter((w) => !FILLER.has(w));
  for (const [list, fits] of [[words, exact], [words, stem], [telling, stem], [words, near], [telling, near]] as const) {
    const found = list.length ? rank(list, fits) : [];
    if (found.length) return found;
  }
  return [];
}

function rank(words: string[], starts: (text: string, w: string) => boolean): CatalogItem[] {
  return ANALYSIS_CATALOG.map((item, i) => {
    const label = fold(item.label);
    const all = `${label} ${fold(item.category.split(" ")[0])} ${fold(item.keywords)} ${ALSO[item.kind] ?? ""}`;
    if (!words.every((w) => starts(all, w))) return null;
    const inLabel = words.filter((w) => starts(label, w)).length;
    const opens = label.startsWith(words.join(" ")) ? 100 : starts(label.split(" ")[0], words[0]) ? 15 : 0;
    return { item, score: opens + inLabel * 10 - i / 1000 };
  })
    .filter((x): x is { item: CatalogItem; score: number } => x !== null)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.item);
}
