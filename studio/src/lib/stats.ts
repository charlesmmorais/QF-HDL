// Statistics for comparing sampled counts with exact probabilities
// (manuscript §14.1: never compare frequencies by exact equality).

/** Wilson score interval for a binomial proportion. */
export function wilson(successes: number, n: number, z = 1.959963984540054): [number, number] {
  if (n === 0) return [0, 1];
  const p = successes / n;
  const z2 = z * z;
  const denom = 1 + z2 / n;
  const center = (p + z2 / (2 * n)) / denom;
  const half = (z * Math.sqrt((p * (1 - p)) / n + z2 / (4 * n * n))) / denom;
  return [Math.max(0, center - half), Math.min(1, center + half)];
}

/** ln Γ(x), Lanczos approximation (|error| < 2e-10 for x > 0). */
function lnGamma(x: number): number {
  const g = 7;
  const c = [
    0.99999999999980993, 676.5203681218851, -1259.1392167224028, 771.32342877765313, -176.61502916214059, 12.507343278686905,
    -0.13857109526572012, 9.9843695780195716e-6, 1.5056327351493116e-7,
  ];
  if (x < 0.5) return Math.log(Math.PI / Math.sin(Math.PI * x)) - lnGamma(1 - x);
  x -= 1;
  let a = c[0]!;
  const t = x + g + 0.5;
  for (let i = 1; i < g + 2; i++) a += c[i]! / (x + i);
  return 0.5 * Math.log(2 * Math.PI) + (x + 0.5) * Math.log(t) - t + Math.log(a);
}

/** Regularized upper incomplete gamma Q(s, x). */
export function gammaQ(s: number, x: number): number {
  if (x <= 0) return 1;
  if (x < s + 1) {
    // Series for P, then Q = 1 − P.
    let sum = 1 / s;
    let term = sum;
    for (let n = 1; n < 1000; n++) {
      term *= x / (s + n);
      sum += term;
      if (Math.abs(term) < Math.abs(sum) * 1e-15) break;
    }
    return 1 - sum * Math.exp(-x + s * Math.log(x) - lnGamma(s));
  }
  // Continued fraction (Lentz).
  let b = x + 1 - s;
  let c = 1e300;
  let d = 1 / b;
  let h = d;
  for (let i = 1; i < 1000; i++) {
    const an = -i * (i - s);
    b += 2;
    d = an * d + b;
    if (Math.abs(d) < 1e-300) d = 1e-300;
    c = b + an / c;
    if (Math.abs(c) < 1e-300) c = 1e-300;
    d = 1 / d;
    const del = d * c;
    h *= del;
    if (Math.abs(del - 1) < 1e-15) break;
  }
  return Math.exp(-x + s * Math.log(x) - lnGamma(s)) * h;
}

export interface ChiSquare {
  statistic: number;
  df: number;
  pValue: number;
  /** Outcomes merged because their expected count was below 5. */
  pooled: number;
}

/**
 * Pearson χ² goodness of fit of `counts` against `probabilities`. Outcomes
 * with expected count < 5 are pooled into one cell, the usual validity rule.
 * Observed outcomes with probability 0 make the test fail outright.
 */
export function chiSquare(counts: Record<string, number>, probabilities: Record<string, number>): ChiSquare {
  const n = Object.values(counts).reduce((a, b) => a + b, 0);
  const keys = new Set([...Object.keys(counts), ...Object.keys(probabilities)]);
  let statistic = 0;
  let cells = 0;
  let pooled = 0;
  let poolObs = 0;
  let poolExp = 0;
  for (const k of keys) {
    const o = counts[k] ?? 0;
    const e = (probabilities[k] ?? 0) * n;
    if (e === 0) {
      if (o > 0) return { statistic: Infinity, df: Math.max(1, keys.size - 1), pValue: 0, pooled: 0 };
      continue;
    }
    if (e < 5) {
      poolObs += o;
      poolExp += e;
      pooled++;
      continue;
    }
    statistic += ((o - e) * (o - e)) / e;
    cells++;
  }
  if (poolExp > 0) {
    statistic += ((poolObs - poolExp) * (poolObs - poolExp)) / poolExp;
    cells++;
  }
  const df = Math.max(1, cells - 1);
  return { statistic, df, pValue: cells < 2 ? 1 : gammaQ(df / 2, statistic / 2), pooled };
}
