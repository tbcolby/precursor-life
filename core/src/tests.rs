use super::*;
use precursor_appkit_core::entropy::testing::{Broken, XorShift};
use precursor_appkit_core::entropy::SimRng;

fn pat(name: &str) -> &'static Pattern { PATTERNS.iter().find(|p| p.name == name).unwrap() }

/// Live cells as a sorted list, for exact comparisons.
fn cells(l: &Life) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for y in 0..l.height() {
        for x in 0..l.width() {
            if l.get(x, y) {
                v.push((x, y));
            }
        }
    }
    v
}

fn from(w: usize, h: usize, edge: Edge, live: &[(usize, usize)]) -> Life {
    let mut l = Life::with_size(w, h, edge);
    for &(x, y) in live {
        l.set(x, y, true);
    }
    l
}

#[test]
fn rule_truth_table_b3_s23() {
    for alive in [false, true] {
        for n in 0..=8u8 {
            let expected = if alive { n == 2 || n == 3 } else { n == 3 };
            assert_eq!(next_state(alive, n), expected, "alive={alive} n={n}");
        }
    }
}

#[test]
fn rule_applied_on_the_grid_for_every_neighbour_count() {
    // Centre of a 5x5 dead-edge grid with n of its 8 neighbours alive.
    let ring = [(1, 1), (2, 1), (3, 1), (1, 2), (3, 2), (1, 3), (2, 3), (3, 3)];
    for alive in [false, true] {
        for n in 0..=8usize {
            let mut l = from(5, 5, Edge::Dead, &ring[..n]);
            l.set(2, 2, alive);
            assert_eq!(l.neighbours(2, 2), n as u8);
            l.step();
            let expected = if alive { n == 2 || n == 3 } else { n == 3 };
            assert_eq!(l.get(2, 2), expected, "alive={alive} n={n}");
        }
    }
}

#[test]
fn still_lifes_do_not_change() {
    let still: &[&[(usize, usize)]] = &[
        &[(1, 1), (2, 1), (1, 2), (2, 2)],                                 // block
        &[(2, 1), (3, 1), (1, 2), (4, 2), (2, 3), (3, 3)],                 // beehive
        &[(2, 1), (3, 1), (1, 2), (4, 2), (2, 3), (4, 3), (3, 4)],         // loaf
        &[(1, 1), (2, 1), (1, 2), (3, 2), (2, 3)],                         // boat
    ];
    for s in still {
        for edge in [Edge::Wrap, Edge::Dead] {
            let mut l = from(8, 8, edge, s);
            let before = cells(&l);
            for _ in 0..5 {
                l.step();
                assert_eq!(cells(&l), before);
                assert_eq!(l.changed().count(), 0);
            }
        }
    }
}

#[test]
fn blinker_period_two() {
    let mut l = from(7, 7, Edge::Dead, &[(2, 3), (3, 3), (4, 3)]);
    l.step();
    assert_eq!(cells(&l), vec![(3, 2), (3, 3), (3, 4)]);
    l.step();
    assert_eq!(cells(&l), vec![(2, 3), (3, 3), (4, 3)]);
    assert_eq!(l.generation(), 2);
}

#[test]
fn glider_moves_one_diagonal_every_four_generations() {
    let mut l = Life::with_size(30, 30, Edge::Dead);
    l.stamp(pat("Glider"), 10, 10);
    let start = cells(&l);
    for _ in 0..4 {
        l.step();
    }
    let moved: Vec<_> = start.iter().map(|&(x, y)| (x + 1, y + 1)).collect();
    assert_eq!(cells(&l), moved);
    assert_eq!(l.population(), 5);
}

#[test]
fn glider_wraps_around_the_torus_back_to_start() {
    // 8x6 torus: after 4 * lcm(8, 6) = 96 generations the glider is home.
    let mut l = Life::with_size(8, 6, Edge::Wrap);
    l.stamp(pat("Glider"), 3, 3);
    let start = cells(&l);
    for g in 1..=96 {
        l.step();
        assert_eq!(l.population(), 5, "gen {g}");
    }
    assert_eq!(cells(&l), start);
}

#[test]
fn edge_rules_are_explicit_and_different() {
    // A horizontal blinker on the top row.
    let live = [(2, 0), (3, 0), (4, 0)];
    let mut wrap = from(7, 7, Edge::Wrap, &live);
    let mut dead = from(7, 7, Edge::Dead, &live);
    for _ in 0..2 {
        wrap.step();
        dead.step();
    }
    // On the torus the blinker keeps oscillating through the seam (period 2 returns it).
    assert_eq!(cells(&wrap), live.to_vec());
    // With a dead edge it loses cells to the border and dies out.
    assert!(dead.population() < 3);
    dead.step();
    dead.step();
    assert_eq!(dead.population(), 0);
}

#[test]
fn wrap_counts_across_both_edges() {
    let l = from(5, 5, Edge::Wrap, &[(4, 4)]);
    assert_eq!(l.neighbours(0, 0), 1);
    let l = from(5, 5, Edge::Dead, &[(4, 4)]);
    assert_eq!(l.neighbours(0, 0), 0);
    assert_eq!(l.neighbours(3, 3), 1);
}

#[test]
fn pattern_tables_are_well_formed() {
    for p in PATTERNS {
        assert_eq!(p.cells.len(), p.width * p.height, "{}", p.name);
        assert!(p.cells.iter().all(|&c| c <= 1), "{}", p.name);
    }
}

#[test]
fn known_pattern_behaviour() {
    let big = |p: &str, edge| {
        let mut l = Life::new(edge);
        l.load_pattern(pat(p));
        l
    };
    // Period-2 oscillators.
    for name in ["Toad", "Beacon"] {
        let mut l = big(name, Edge::Wrap);
        let start = cells(&l);
        l.step();
        assert_ne!(cells(&l), start, "{name}");
        l.step();
        assert_eq!(cells(&l), start, "{name}");
    }
    // Pulsar: 48 cells, period 3.
    let mut l = big("Pulsar", Edge::Wrap);
    let start = cells(&l);
    assert_eq!(l.population(), 48);
    for _ in 0..3 {
        l.step();
    }
    assert_eq!(cells(&l), start);
    // LWSS: period 4, moves two cells sideways.
    let mut l = big("LWSS", Edge::Dead);
    let start = cells(&l);
    for _ in 0..4 {
        l.step();
    }
    let moved: Vec<_> = start.iter().map(|&(x, y)| (x + 2, y)).collect();
    let mut shifted_left: Vec<_> = start.iter().map(|&(x, y)| (x - 2, y)).collect();
    shifted_left.sort();
    let mut moved_sorted = moved;
    moved_sorted.sort();
    let mut got = cells(&l);
    got.sort();
    assert!(got == moved_sorted || got == shifted_left, "LWSS did not translate by 2");
    assert_eq!(l.population(), 9);
    // Diehard vanishes at generation 130 (infinite plane; here the edge is dead and nothing reaches it).
    let mut l = big("Diehard", Edge::Dead);
    for _ in 0..129 {
        l.step();
    }
    assert!(l.population() > 0);
    l.step();
    assert_eq!(l.population(), 0);
}

#[test]
fn gosper_gun_emits_a_glider_every_thirty_generations() {
    let mut l = Life::new(Edge::Dead);
    l.load_pattern(pat("Gosper Gun"));
    assert_eq!(l.population(), 36);
    for gen in 1..=60 {
        l.step();
        if gen == 30 {
            assert_eq!(l.population(), 41);
        }
    }
    assert_eq!(l.population(), 46);
}

#[test]
fn changed_cells_are_exactly_the_difference() {
    let mut l = Life::new(Edge::Wrap);
    l.randomise(&mut SimRng::new(5), RANDOM_DENSITY);
    for _ in 0..6 {
        let before = cells(&l);
        l.step();
        let after = cells(&l);
        let mut expected: Vec<(usize, usize)> = before.iter().filter(|c| !after.contains(c)).copied().collect();
        expected.extend(after.iter().filter(|c| !before.contains(c)));
        expected.sort();
        let mut got: Vec<_> = l.changed().map(|(x, y, alive)| {
            assert_eq!(alive, l.get(x, y));
            (x, y)
        }).collect();
        got.sort();
        assert_eq!(got, expected);
    }
}

#[test]
fn population_always_matches_the_grid() {
    let mut l = Life::with_size(30, 20, Edge::Wrap);
    l.randomise(&mut XorShift(99), 40);
    for _ in 0..20 {
        assert_eq!(l.population() as usize, cells(&l).len());
        l.step();
    }
    l.toggle(1, 1);
    l.toggle(1, 1);
    l.set(100, 100, true); // off-grid writes are ignored
    assert_eq!(l.population() as usize, cells(&l).len());
    l.clear();
    assert_eq!((l.population(), l.generation()), (0, 0));
}

#[test]
fn random_fill_density_and_failing_entropy() {
    let mut l = Life::new(Edge::Wrap);
    l.randomise(&mut SimRng::new(1234), 25);
    let pct = l.population() as usize * 100 / (GRID_W * GRID_H);
    assert!((20..=30).contains(&pct), "{pct}%");
    // A broken entropy source leaves the grid empty rather than all-alive/dead noise.
    l.randomise(&mut Broken, 25);
    assert_eq!(l.population(), 0);
    // Same seed, same board.
    let (mut a, mut b) = (Life::new(Edge::Wrap), Life::new(Edge::Wrap));
    a.randomise(&mut SimRng::new(9), 25);
    b.randomise(&mut SimRng::new(9), 25);
    assert_eq!(cells(&a), cells(&b));
}

#[test]
fn stamp_clips_at_the_edge_and_row_runs_report_cells() {
    let mut l = Life::with_size(10, 10, Edge::Dead);
    l.stamp(pat("Pulsar"), 1, 1); // mostly off-grid; must not panic
    assert!(l.population() > 0);
    let mut l = from(10, 3, Edge::Dead, &[(1, 1), (2, 1), (3, 1), (7, 1)]);
    assert_eq!(l.row_runs(1), vec![(1, 3), (7, 1)]);
    assert!(l.row_runs(0).is_empty());
    l.clear();
    assert!(l.row_runs(1).is_empty());
}

#[test]
fn edge_toggle() {
    assert_eq!(Edge::Wrap.toggle(), Edge::Dead);
    assert_eq!(Edge::Dead.toggle().label(), "wrap");
}
