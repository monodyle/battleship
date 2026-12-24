//! Acceptance tests for random layouts: every legal layout has the same chance.

use battleship::engine::layout::{enumerate, placements, sample_sequential, sample_uniform};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::collections::HashMap;

#[test]
fn placement_counts_match_the_board() {
    // On 10x10 a ship of length n has 2 * 10 * (11 - n) placements.
    assert_eq!(placements(10, 10, 5).len(), 120);
    assert_eq!(placements(10, 10, 4).len(), 140);
    assert_eq!(placements(10, 10, 3).len(), 160);
    assert_eq!(placements(10, 10, 2).len(), 180);
    assert_eq!(placements(4, 1, 2).len(), 3);
    assert_eq!(placements(4, 1, 1).len(), 4);
    for mask in placements(10, 10, 5) {
        assert_eq!(mask.count_ones(), 5);
        assert!(mask < 1 << 100);
    }
}

/// Draws `n` layouts and returns how often each one came up.
fn frequencies(
    n: usize,
    mut draw: impl FnMut(&mut StdRng) -> Vec<u128>,
) -> HashMap<Vec<u128>, usize> {
    let mut rng = StdRng::seed_from_u64(7);
    let mut seen = HashMap::new();
    for _ in 0..n {
        *seen.entry(draw(&mut rng)).or_insert(0) += 1;
    }
    seen
}

/// Pearson's chi-square statistic against equal chances for `all` layouts.
fn chi_square(seen: &HashMap<Vec<u128>, usize>, all: &[Vec<u128>], n: usize) -> f64 {
    let expected = n as f64 / all.len() as f64;
    all.iter()
        .map(|l| {
            let got = *seen.get(l).unwrap_or(&0) as f64;
            (got - expected) * (got - expected) / expected
        })
        .sum()
}

#[test]
fn the_smallest_example_shows_the_bias_of_one_by_one_placement() {
    // A 4x1 board with a ship of 2 and a ship of 1 has 6 legal layouts.
    // One-by-one placement puts the small ship first. With it on an inner
    // cell the ship of 2 has one place left, with it on an end cell two.
    // So two layouts get 1/4 each and four layouts get 1/8 each.
    let all = enumerate(4, 1, &[2, 1]);
    assert_eq!(all.len(), 6);
    let n = 60_000;

    let uniform = frequencies(n, |rng| sample_uniform(4, 1, &[2, 1], rng));
    for layout in &all {
        let share = uniform[layout] as f64 / n as f64;
        assert!((share - 1.0 / 6.0).abs() < 0.01, "uniform share {share}");
    }

    let sequential = frequencies(n, |rng| sample_sequential(4, 1, &[2, 1], rng).unwrap());
    let mut shares: Vec<f64> = all.iter().map(|l| sequential[l] as f64 / n as f64).collect();
    shares.sort_by(|a, b| a.partial_cmp(b).unwrap());
    for share in &shares[..4] {
        assert!((share - 0.125).abs() < 0.01, "sequential share {share}");
    }
    for share in &shares[4..] {
        assert!((share - 0.25).abs() < 0.01, "sequential share {share}");
    }
}

#[test]
fn uniform_sampling_passes_chi_square_on_a_small_board() {
    // 5x5 with ships 3, 2, 2: enough layouts to be a real test, few enough to count.
    let lengths = [3, 2, 2];
    let all = enumerate(5, 5, &lengths);
    let n = all.len() * 40;
    let seen = frequencies(n, |rng| sample_uniform(5, 5, &lengths, rng));
    assert!(seen.keys().all(|l| all.contains(l)), "a drawn layout is not legal");
    let chi = chi_square(&seen, &all, n);
    // With k-1 degrees of freedom, chi-square has mean k-1 and sd sqrt(2(k-1)).
    let dof = (all.len() - 1) as f64;
    let z = (chi - dof) / (2.0 * dof).sqrt();
    assert!(z.abs() < 4.0, "chi-square z-score {z} for uniform sampling");

    // The same test rejects one-by-one placement by a wide margin.
    let seen = frequencies(n, |rng| sample_sequential(5, 5, &lengths, rng).unwrap());
    let z = (chi_square(&seen, &all, n) - dof) / (2.0 * dof).sqrt();
    assert!(z > 20.0, "chi-square z-score {z} for one-by-one placement");
}
