//! Validates the comparison layer against synthetic distributions whose true
//! difference is known in advance.
//!
//! This is the test that makes the tool trustworthy: if it cannot detect a
//! planted regression, or if it invents a difference between two samples drawn
//! from the same distribution, every real-world verdict is worthless.

use parallax_bench::stats::{compare, mann_whitney_u, quantile};

/// Deterministic frame-time generator: a tight base with an occasional long
/// frame, which is roughly the shape of real compositor output.
fn synth(n: usize, base_ms: f64, spike_every: usize, spike_ms: f64, seed: u64) -> Vec<f64> {
    let mut s = seed | 1;
    (0..n)
        .map(|i| {
            s ^= s >> 12;
            s ^= s << 25;
            s ^= s >> 27;
            let jitter =
                ((s.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 40) as f64 / 16_777_216.0) * 0.4;
            if spike_every > 0 && i % spike_every == 0 {
                base_ms + spike_ms + jitter
            } else {
                base_ms + jitter
            }
        })
        .collect()
}

#[test]
fn quantile_matches_known_values() {
    let xs: Vec<f64> = (1..=100).map(|v| v as f64).collect();
    assert!((quantile(&xs, 0.0) - 1.0).abs() < 1e-9);
    assert!((quantile(&xs, 1.0) - 100.0).abs() < 1e-9);
    assert!((quantile(&xs, 0.5) - 50.5).abs() < 1e-9);
}

#[test]
fn detects_planted_regression() {
    let baseline = synth(20_000, 6.0, 0, 0.0, 1);
    let candidate = synth(20_000, 6.5, 0, 0.0, 2); // +0.5ms median
    let r = compare(&baseline, &candidate, 0.1);
    assert!(r.detectable, "failed to detect a planted 0.5ms regression");
    assert!(
        (r.effect_ms_median - 0.5).abs() < 0.1,
        "effect size wrong: {}",
        r.effect_ms_median
    );
}

#[test]
fn reports_no_difference_for_same_distribution() {
    let a = synth(20_000, 6.0, 0, 0.0, 11);
    let b = synth(20_000, 6.0, 0, 0.0, 22);
    let r = compare(&a, &b, 0.1);
    assert!(
        !r.detectable,
        "invented a difference between identical distributions (effect {}ms, p {})",
        r.effect_ms_median, r.p_value
    );
}

#[test]
fn effect_below_noise_floor_is_not_reported() {
    let a = synth(20_000, 6.0, 0, 0.0, 5);
    let b = synth(20_000, 6.02, 0, 0.0, 6); // real but trivial
    let r = compare(&a, &b, 0.5);
    assert!(
        !r.detectable,
        "reported an effect below the stated noise floor"
    );
}

/// The headline case: identical medians, worse tail. An average-FPS metric
/// would call these equivalent; the whole point of the tool is that it does not.
#[test]
fn catches_tail_regression_with_equal_median() {
    let smooth = synth(20_000, 6.0, 0, 0.0, 7);
    let stuttery = synth(20_000, 6.0, 300, 12.0, 8);
    let r = compare(&smooth, &stuttery, 0.1);
    assert!(
        (r.effect_ms_median).abs() < 0.1,
        "medians should be near-identical, got {}",
        r.effect_ms_median
    );
    // A spike every 300 frames is 0.33% of frames, so it sits above p99.67 and
    // is correctly invisible at p99. The deep tail is what must expose it.
    assert!(
        r.effect_ms_p999 > 5.0,
        "p99.9 should expose the stutter, got {}",
        r.effect_ms_p999
    );
}

#[test]
fn mann_whitney_handles_heavy_ties() {
    let a = vec![5.0; 500];
    let b = vec![5.0; 500];
    let (_, p) = mann_whitney_u(&a, &b);
    assert!(
        p > 0.99,
        "all-ties sample should be indistinguishable, p={p}"
    );
}
