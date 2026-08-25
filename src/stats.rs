//! Distribution comparison for frame-time series.
//!
//! Frame times are heavy-tailed and non-normal, so nothing here assumes a
//! normal distribution or reports a mean as a headline number. Comparisons are
//! quantile-based, with bootstrap confidence intervals and a rank-based test.
//!
//! Everything in this module is a pure function over slices, which is what
//! makes it testable against synthetic distributions with a known difference.

/// Linear-interpolated quantile. `q` in [0, 1]. `xs` need not be sorted.
pub fn quantile(xs: &[f64], q: f64) -> f64 {
    assert!((0.0..=1.0).contains(&q), "quantile out of range: {q}");
    if xs.is_empty() {
        return f64::NAN;
    }
    let mut v = xs.to_vec();
    v.sort_by(|a, b| a.partial_cmp(b).expect("NaN in sample"));
    let pos = q * (v.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    if lo == hi {
        v[lo]
    } else {
        v[lo] + (v[hi] - v[lo]) * (pos - lo as f64)
    }
}

/// Deterministic xorshift64* PRNG.
///
/// Deliberately not `rand`: bootstrap resampling must be reproducible so that
/// a reported confidence interval is stable across invocations on the same
/// data. A fixed seed means re-running `compare` never changes the verdict.
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    fn next_usize(&mut self, bound: usize) -> usize {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        ((x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize) % bound
    }
}

/// Percentile bootstrap CI for an arbitrary statistic.
pub fn bootstrap_ci<F>(xs: &[f64], stat: F, iters: usize, alpha: f64) -> (f64, f64)
where
    F: Fn(&[f64]) -> f64,
{
    if xs.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    let mut rng = Rng::new(0x9E37_79B9_7F4A_7C15);
    let mut sample = vec![0.0; xs.len()];
    let mut stats = Vec::with_capacity(iters);
    for _ in 0..iters {
        for slot in sample.iter_mut() {
            *slot = xs[rng.next_usize(xs.len())];
        }
        stats.push(stat(&sample));
    }
    (
        quantile(&stats, alpha / 2.0),
        quantile(&stats, 1.0 - alpha / 2.0),
    )
}

/// Abramowitz & Stegun 7.1.26 error-function approximation.
/// Max absolute error ~1.5e-7, far below what we need for a screening p-value.
fn erf(x: f64) -> f64 {
    let sign = if x < 0.0 { -1.0 } else { 1.0 };
    let x = x.abs();
    let t = 1.0 / (1.0 + 0.3275911 * x);
    let y = 1.0
        - (((((1.061405429 * t - 1.453152027) * t) + 1.421413741) * t - 0.284496736) * t
            + 0.254829592)
            * t
            * (-x * x).exp();
    sign * y
}

/// Two-sided Mann-Whitney U test via normal approximation with tie correction.
///
/// Rank-based, so it makes no distributional assumption. Returns (U, p).
/// The normal approximation is sound here because frame-time samples are large
/// (thousands of frames); it is not appropriate for tiny n.
pub fn mann_whitney_u(a: &[f64], b: &[f64]) -> (f64, f64) {
    let (n1, n2) = (a.len(), b.len());
    if n1 == 0 || n2 == 0 {
        return (f64::NAN, f64::NAN);
    }
    let mut all: Vec<(f64, bool)> = a
        .iter()
        .map(|&v| (v, true))
        .chain(b.iter().map(|&v| (v, false)))
        .collect();
    all.sort_by(|x, y| x.0.partial_cmp(&y.0).expect("NaN in sample"));

    // Midrank assignment, accumulating the tie-correction term.
    let mut ranks = vec![0.0; all.len()];
    let mut tie_term = 0.0f64;
    let mut i = 0;
    while i < all.len() {
        let mut j = i;
        while j + 1 < all.len() && all[j + 1].0 == all[i].0 {
            j += 1;
        }
        let midrank = (i + j + 2) as f64 / 2.0; // ranks are 1-based
        for r in ranks.iter_mut().take(j + 1).skip(i) {
            *r = midrank;
        }
        let t = (j - i + 1) as f64;
        tie_term += t * t * t - t;
        i = j + 1;
    }

    let r1: f64 = ranks
        .iter()
        .zip(all.iter())
        .filter(|(_, (_, is_a))| *is_a)
        .map(|(r, _)| r)
        .sum();

    let (n1f, n2f) = (n1 as f64, n2 as f64);
    let u1 = r1 - n1f * (n1f + 1.0) / 2.0;
    let mu = n1f * n2f / 2.0;
    let n = n1f + n2f;
    let sigma2 = (n1f * n2f / 12.0) * ((n + 1.0) - tie_term / (n * (n - 1.0)));
    if sigma2 <= 0.0 {
        return (u1, 1.0);
    }
    let z = (u1 - mu).abs() / sigma2.sqrt();
    let p = 1.0 - erf(z / std::f64::consts::SQRT_2);
    (u1, p.clamp(0.0, 1.0))
}

/// Summary of one recorded frame-time series, in milliseconds.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Summary {
    pub n: usize,
    pub median: f64,
    pub p95: f64,
    pub p99: f64,
    pub p999: f64,
    pub median_ci: (f64, f64),
}

impl Summary {
    pub fn of(frame_times_ms: &[f64]) -> Self {
        Summary {
            n: frame_times_ms.len(),
            median: quantile(frame_times_ms, 0.50),
            p95: quantile(frame_times_ms, 0.95),
            p99: quantile(frame_times_ms, 0.99),
            p999: quantile(frame_times_ms, 0.999),
            median_ci: bootstrap_ci(frame_times_ms, |s| quantile(s, 0.50), 1000, 0.05),
        }
    }
}

/// The verdict rendered by `parallax compare`.
///
/// `effect_ms` leads and `p` follows, deliberately: with tens of thousands of
/// frames almost any difference is "significant", so the milliseconds are the
/// number that decides whether you care.
#[derive(Debug, Clone, serde::Serialize)]
pub struct Comparison {
    pub baseline: Summary,
    pub candidate: Summary,
    pub effect_ms_median: f64,
    pub effect_ms_p99: f64,
    /// The deep tail, where rare stutter lives. A spike once every few hundred
    /// frames sits above p99 entirely and is invisible at any coarser quantile.
    pub effect_ms_p999: f64,
    pub p_value: f64,
    pub detectable: bool,
}

/// `noise_floor_ms` is the smallest median shift worth reporting, and should be
/// derived from between-session variance rather than guessed.
pub fn compare(baseline: &[f64], candidate: &[f64], noise_floor_ms: f64) -> Comparison {
    let (b, c) = (Summary::of(baseline), Summary::of(candidate));
    let (_, p) = mann_whitney_u(baseline, candidate);
    let effect = c.median - b.median;
    Comparison {
        effect_ms_median: effect,
        effect_ms_p99: c.p99 - b.p99,
        effect_ms_p999: c.p999 - b.p999,
        p_value: p,
        detectable: p < 0.05 && effect.abs() >= noise_floor_ms,
        baseline: b,
        candidate: c,
    }
}
