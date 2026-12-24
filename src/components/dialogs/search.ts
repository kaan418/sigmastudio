import { ANALYSIS_CATALOG, type CatalogItem } from "./catalog";

/** Everyday and Turkish words for a command. Typed with or without Turkish letters. */
const ALSO: Record<string, string> = {
  d_split_file: "dosyayi bol gruplara ayir",
  d_select_cases: "filtrele vaka sec kosul filtre",
  d_merge_external: "dosya birlestir",
  missing_pattern: "eksik veri kayip deger missing data",
  t_outliers: "aykiri deger uc deger",
  t_sort: "sirala",
  t_find_replace: "bul degistir",
  t_remove_dups: "tekrar eden satirlari sil yinelenenleri",
  t_stack: "melt alt alta getir sutunlari birlestir yigin wide to long genis uzun pivot",
  t_unstack: "yan yana getir sutunlara ayir long to wide pivot",
  t_aggregate: "ozetle grupla topla pivot",
  t_compute: "hesapla degisken formul yeni sutun",
  t_recode: "yeniden kodla grupla yas grubu kategori",
  t_reverse_code: "ters madde ters kodlama",
  t_standardize: "z skoru z puani standartlastir",
  t_impute: "eksik veri doldur missing data",
  frequencies: "frekans siklik yuzde dagilim frequency percentage pasta grafigi pie chart mode",
  descriptives: "betimsel tanimlayici istatistik ortalama medyan standart sapma standard deviation varyans carpiklik basiklik guven araligi confidence interval ozet summary",
  normality: "normallik testi normal dagilim kolmogorov smirnov shapiro",
  one_sample_t: "ttest tek orneklem t testi",
  two_sample_t: "ttest bagimsiz orneklem t testi iki grup independent groups",
  paired_t: "ttest eslestirilmis bagimli orneklem t testi once sonra dependent",
  one_way_anova: "tukey hsd posthoc post hoc tek yonlu varyans analizi one way coklu karsilastirma etki buyuklugu effect size",
  two_way_anova: "iki yonlu varyans analizi two way etkilesim",
  repeated_anova: "tekrarli olcumler varyans analizi",
  ancova: "kovaryans analizi",
  one_proportion: "oran testi z testi",
  two_proportions: "iki oran testi z testi",
  one_variance: "varyans testi",
  two_variances: "varyans homojenligi",
  summarized_test: "z testi z test ozet veri ham veri yok sigma biliniyor",
  correlation: "korelasyon iliski",
  partial_corr: "kismi korelasyon",
  regression: "dogrusal regresyon coklu multiple tahmin predict",
  hierarchical_regression: "hiyerarsik regresyon",
  logistic: "lojistik regresyon",
  imr_chart: "kontrol grafigi",
  xbar_r_chart: "kontrol grafigi",
  p_chart: "kontrol grafigi",
  u_chart: "kontrol grafigi",
  kaplan_meier: "sagkalim yasam analizi",
  cox_ph: "sagkalim yasam analizi",
  chisquare: "kikare ki kare capraz tablo bagimsizlik cross tabulation chi squared crosstab",
  gof_chisquare: "ki kare uyum iyiligi",
  fisher_exact: "fisher kesin test",
  reliability: "guvenirlik guvenilirlik cronbach alfa",
  factor_pca: "faktor analizi temel bilesenler",
  kmeans: "kumeleme",
  power: "guc analizi orneklem buyuklugu sample size",
  time_series: "zaman serisi tahmin mevsim",
  mann_whitney: "parametrik olmayan iki grup",
  wilcoxon: "isaretli siralar",
  kruskal_wallis: "parametrik olmayan varyans analizi",
  probability: "olasilik hesapla normal dagilim z tablosu t tablosu kritik deger",
  g_histogram: "histogram dagilim grafigi",
  g_boxplot: "kutu grafigi box plot whisker",
  g_scatter: "sacilim serpilme grafigi scatterplot",
  g_bar: "cubuk sutun grafigi bar graph",
};

const fold = (s: string) =>
  s.toLocaleLowerCase("tr").replace(/ı/g, "i").normalize("NFD").replace(/[\u0300-\u036f]/g, "").replace(/[^a-z0-9]+/g, " ").trim();

const FILLER = new Set("analizi analiz testi test hesapla hesaplama yap yapma ciz cizme bul olustur olusturma mi mu icin arasi arasindaki iki ile ve veri anket nasil grafik grafigi analysis the for".split(" "));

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
  // Turkish endings: "filtreleme" and "filtrele", "gruplar" and "grup" share their beginning.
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
    return { item, score: (label.startsWith(words.join(" ")) ? 100 : 0) + inLabel * 10 - i / 1000 };
  })
    .filter((x): x is { item: CatalogItem; score: number } => x !== null)
    .sort((a, b) => b.score - a.score)
    .map((x) => x.item);
}
