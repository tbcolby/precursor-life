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
    // Spaceship: period 4, moves two cells sideways.
    let mut l = big("Spaceship", Edge::Dead);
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
    assert!(got == moved_sorted || got == shifted_left, "Spaceship did not translate by 2");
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
    assert_eq!(l.row_runs(1).collect::<Vec<_>>(), vec![(1, 3), (7, 1)]);
    assert!(l.row_runs(0).next().is_none());
    l.clear();
    assert!(l.row_runs(1).next().is_none());
}

#[test]
fn edge_toggle() {
    assert_eq!(Edge::Wrap.toggle(), Edge::Dead);
    assert_eq!(Edge::Dead.toggle().label(), "edges wrap");
}

// ---- outcomes, snowflake, drawings, records ---------------------------------

fn run_until_outcome(l: &mut Life, limit: u32) -> Outcome {
    for _ in 0..limit {
        l.step();
        if let Some(o) = l.outcome() {
            return o;
        }
    }
    panic!("no outcome after {limit} generations");
}

#[test]
fn outcomes_name_the_generation_and_the_period() {
    let start = |name: &str| {
        let mut l = Life::with_size(60, 60, Edge::Dead);
        l.load_pattern(pat(name));
        l
    };
    assert_eq!(run_until_outcome(&mut start("Blinker"), 5), Outcome::Settled { at: 0, period: 2 });
    assert_eq!(run_until_outcome(&mut start("Pulsar"), 5), Outcome::Settled { at: 0, period: 3 });
    // Diehard is famous for vanishing after exactly 130 generations.
    assert_eq!(run_until_outcome(&mut start("Diehard"), 140), Outcome::Died { at: 130 });
    // A block: still from the start.
    let mut l = from(8, 8, Edge::Dead, &[(2, 2), (3, 2), (2, 3), (3, 3)]);
    assert_eq!(run_until_outcome(&mut l, 2), Outcome::Settled { at: 0, period: 1 });
    // One cell dies at once.
    let mut l = from(8, 8, Edge::Dead, &[(2, 2)]);
    assert_eq!(run_until_outcome(&mut l, 2), Outcome::Died { at: 1 });
}

#[test]
fn outcome_stays_put_and_an_edit_or_edge_change_forgets_it() {
    let mut l = from(9, 9, Edge::Dead, &[(3, 4), (4, 4), (5, 4)]);
    let o = run_until_outcome(&mut l, 5);
    for _ in 0..200 {
        l.step();
    }
    assert_eq!(l.outcome(), Some(o));
    l.set_edge(Edge::Wrap);
    assert_eq!(l.outcome(), None);
    run_until_outcome(&mut l, 5);
    l.toggle(0, 0);
    assert_eq!(l.outcome(), None);
}

#[test]
fn a_travelling_glider_is_not_called_settled() {
    let mut l = Life::new(Edge::Wrap);
    l.load_pattern(pat("Glider"));
    for _ in 0..500 {
        l.step();
        assert_eq!(l.outcome(), None);
    }
}

#[test]
fn outcome_agrees_with_a_full_comparison_on_random_boards() {
    for seed in 1..6 {
        let mut l = Life::with_size(20, 20, Edge::Wrap);
        l.randomise(&mut SimRng::new(seed), 30);
        let mut past = vec![l.snapshot()];
        for g in 1..3000u32 {
            l.step();
            let now = l.snapshot();
            let seen = past.iter().rev().take(Watch::MEMORY).position(|p| *p == now);
            let want = match seen {
                _ if l.population() == 0 => Some(Outcome::Died { at: g }),
                Some(back) => Some(Outcome::Settled { at: g - back as u32 - 1, period: back as u32 + 1 }),
                None => None,
            };
            assert_eq!(l.outcome(), want, "seed {seed} generation {g}");
            if want.is_some() {
                break;
            }
            past.push(now);
        }
    }
}

#[test]
fn snowflake_starts_and_stays_symmetric() {
    let mut l = Life::new(Edge::Wrap);
    l.snowflake(&mut SimRng::new(5), FLAKE_SIZE, FLAKE_DENSITY);
    assert!(l.population() > 100);
    let (w, h) = (l.width(), l.height());
    for g in 0..60 {
        for (x, y) in cells(&l) {
            assert!(l.get(w - 1 - x, y) && l.get(x, h - 1 - y), "generation {g}");
        }
        l.step();
    }
    l.snowflake(&mut Broken, FLAKE_SIZE, FLAKE_DENSITY);
    assert_eq!(l.population(), 0);
}

// Regression: R ("start over") after drawing wiped the drawing, because only
// the empty board it was drawn on was remembered.
#[test]
fn a_drawing_comes_back_from_its_snapshot() {
    let mut l = Life::with_size(12, 12, Edge::Wrap);
    for (x, y) in [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)] {
        l.toggle(x, y);
    }
    let (drawn, before) = (l.snapshot(), cells(&l));
    for _ in 0..7 {
        l.step();
    }
    assert_ne!(cells(&l), before);
    l.restore(&drawn);
    assert_eq!((cells(&l), l.generation(), l.population()), (before, 0, 5));
    l.restore(&[1]); // too short: the rest stays empty
    assert_eq!(l.population(), 1);
}

#[test]
fn records_only_improve_and_the_challenge_has_a_cell_limit() {
    let mut b = Best::default();
    assert!(b.random_ended(Outcome::Settled { at: 300, period: 2 }));
    assert!(!b.random_ended(Outcome::Died { at: 300 }));
    assert_eq!(b.random, 300);
    assert!(!b.drawing_ended(CHALLENGE_CELLS + 1, Outcome::Died { at: 900 }), "too many cells");
    assert!(!b.drawing_ended(4, Outcome::Settled { at: 0, period: 1 }), "a block goes nowhere");
    assert!(b.drawing_ended(7, Outcome::Died { at: 50 }));
    assert!(b.drawing_ended(5, Outcome::Died { at: 50 }), "same length, fewer cells");
    assert!(!b.drawing_ended(6, Outcome::Died { at: 50 }));
    let back: Best = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    assert_eq!(back, b);
}

// ---- the word-at-a-time engine, the way back, the chart, the text format ------

/// The rule cell by cell, to hold the engine against.
fn slow_step(l: &Life) -> Vec<(usize, usize)> {
    let mut v = Vec::new();
    for y in 0..l.height() {
        for x in 0..l.width() {
            if next_state(l.get(x, y), l.neighbours(x, y)) {
                v.push((x, y));
            }
        }
    }
    v
}

#[test]
fn a_step_agrees_with_counting_every_cell_on_any_size_and_edge() {
    for (w, h) in [(3, 3), (5, 9), (31, 7), (32, 8), (33, 6), (42, 52), (64, 5), (84, 20), (96, 4), (128, 5)] {
        for edge in [Edge::Wrap, Edge::Dead] {
            let mut l = Life::with_size(w, h, edge);
            l.randomise(&mut SimRng::new((w * h) as u32), 35);
            for g in 0..12 {
                let want = slow_step(&l);
                l.step();
                assert_eq!(cells(&l), want, "{w}x{h} {edge:?} generation {g}");
                assert_eq!(l.population() as usize, want.len());
            }
        }
    }
}

#[test]
fn going_back_retraces_every_generation_and_forward_again_repeats_it() {
    let mut l = Life::new(Edge::Wrap);
    l.randomise(&mut SimRng::new(3), 30);
    let mut past = vec![(cells(&l), l.population())];
    for _ in 0..30 {
        l.step();
        past.push((cells(&l), l.population()));
    }
    assert_eq!(l.can_go_back(), 30);
    for g in (10..30).rev() {
        assert!(l.back());
        assert_eq!((cells(&l), l.population()), past[g], "back to {g}");
        assert_eq!(l.generation() as usize, g);
    }
    for then in &past[11..=30] {
        l.step();
        assert_eq!((cells(&l), l.population()), *then, "forward to {}", l.generation());
    }
    // A change by hand ends the way back.
    l.toggle(0, 0);
    assert!(!l.back());
}

#[test]
fn the_way_back_forgets_the_oldest_steps_but_never_goes_wrong() {
    let mut l = Life::new(Edge::Wrap);
    l.load_pattern(pat("Acorn"));
    for _ in 0..900 {
        l.step();
    }
    let n = l.can_go_back();
    assert!((40..900).contains(&n), "{n}");
    while l.back() {}
    assert_eq!(l.generation() as usize, 900 - n);
    let mut again = Life::new(Edge::Wrap);
    again.load_pattern(pat("Acorn"));
    for _ in 0..900 - n {
        again.step();
    }
    assert_eq!(cells(&l), cells(&again));
}

// Going back past the end and forward again must name the same generation.
#[test]
fn an_outcome_survives_going_back() {
    let mut l = Life::new(Edge::Dead);
    l.load_pattern(pat("Diehard"));
    let o = run_until_outcome(&mut l, 140);
    for _ in 0..20 {
        l.back();
    }
    assert_eq!(l.outcome(), None);
    for _ in 0..19 {
        l.step();
        assert_eq!(l.outcome(), None);
    }
    l.step();
    assert_eq!(l.outcome(), Some(o));
}

#[test]
fn the_trail_remembers_where_life_has_been() {
    let mut l = Life::with_size(30, 30, Edge::Dead);
    l.stamp(pat("Glider"), 5, 5);
    let start = cells(&l);
    for _ in 0..40 {
        l.step();
    }
    assert!(start.iter().all(|&(x, y)| l.was_here(x, y)));
    assert!(!l.was_here(29, 0));
    l.clear();
    assert!(!l.was_here(start[0].0, start[0].1));
}

#[test]
fn the_chart_scales_wraps_and_never_hides_a_survivor() {
    let mut p = Pulse::new(10);
    p.restart(100);
    assert_eq!(p.column(0, 20), Some(16));
    assert_eq!(p.column(1, 20), None);
    assert!(!p.set(1, 1));
    assert_eq!(p.column(1, 20), Some(1), "one cell still shows");
    assert!(p.set(2, 1000), "a new scale");
    assert_eq!(p.column(2, 20), Some(16));
    p.set(12, 0);
    assert_eq!(p.column(2, 20), Some(0), "written over");
    assert_eq!(p.column(10, 20), None);
    // A new round fits the scale to what is left of the crowd.
    let changes: Vec<u32> = (13..=30).filter(|&g| p.set(g, 40)).collect();
    assert_eq!(changes, vec![20]);
    assert_eq!(p.column(0, 20), Some(16));
}

#[test]
fn a_drawing_survives_as_text_and_rubbish_is_refused() {
    let mut l = Life::with_size(42, 52, Edge::Wrap);
    l.randomise(&mut SimRng::new(8), 40);
    let (w, h, live) = from_rle(&to_rle(&l)).unwrap();
    assert_eq!((w, h), (42, 52));
    let mut want = cells(&l);
    want.sort();
    let mut live = live;
    live.sort();
    assert_eq!(live, want);
    // The usual glider, as other programs write it.
    let g = from_rle("x = 3, y = 3, rule = B3/S23\nbo$2bo$3o!").unwrap();
    assert_eq!(g, (3, 3, vec![(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)]));
    let good = to_rle(&l);
    for n in 0..good.len() {
        assert!(from_rle(&good[..n]).is_none(), "cut short at {n}");
    }
    for bad in ["", "x = 3", "x = 3, y = 3\n4o!", "x = 999, y = 3\n!", "x = 3, y = 3\n99999999999999999999o!", "x = 3, y = 3\n?!"] {
        assert!(from_rle(bad).is_none(), "{bad}");
    }
}

#[test]
fn many_generations_at_once_equal_one_at_a_time_and_stop_at_the_end() {
    let mut a = Life::new(Edge::Wrap);
    a.randomise(&mut SimRng::new(12), 25);
    let mut b = Life::new(Edge::Wrap);
    b.restore(&a.snapshot());
    let before = cells(&a);
    let mut noted = Vec::new();
    a.advance(7, |g, p| noted.push((g, p)));
    (0..7).for_each(|_| b.step());
    assert_eq!((cells(&a), a.generation()), (cells(&b), 7));
    assert_eq!((noted.len(), noted[6]), (7, (7, a.population())));
    let after = cells(&a);
    let moved = a.changed().count();
    assert_eq!(moved, before.iter().filter(|c| !after.contains(c)).count() + after.iter().filter(|c| !before.contains(c)).count());
    let mut l = Life::new(Edge::Dead);
    l.load_pattern(pat("Diehard"));
    l.advance(500, |_, _| ());
    assert_eq!((l.generation(), l.population()), (130, 0));
}

#[test]
fn numbers_are_drawn_left_to_right_inside_their_box() {
    let one = number(1, (10, 20), 2);
    assert!(one.iter().all(|r| r.0 >= 10 && r.2 < 20 && r.1 >= 20 && r.3 < 34));
    let many = number(1204, (0, 0), 1);
    assert_eq!(many.iter().map(|r| r.2).max(), Some(3 * 6 + 4));
    assert_eq!(star((0, 0), 1).iter().map(|r| r.3).max(), Some(10));
}

#[test]
fn records_from_the_first_version_still_open() {
    let b: Best = serde_json::from_str(r#"{"version":1,"random":812,"drawing":40,"cells":7}"#).unwrap();
    assert_eq!((b.random, b.drawing, b.cells), (812, 40, 7));
}
