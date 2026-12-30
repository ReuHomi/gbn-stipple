use gbn_stipple::*;

#[test]
fn deterministic_coordinates_and_svg() {
    let map = Density::new(8, 8, &[128; 64]).unwrap();
    let run = |seed| {
        let d = optimize::<f64>(
            &map,
            Settings {
                points: 50,
                iterations: 10,
                seed,
                ..Default::default()
            },
        )
        .unwrap();
        let coords: Vec<_> = d
            .points()
            .iter()
            .flat_map(|p| [p.x, p.y])
            .flat_map(f64::to_le_bytes)
            .collect();
        let mut svg = Vec::new();
        d.svg(&mut svg, 0.3).unwrap();
        (coords, svg)
    };
    assert_eq!(run(11), run(11));
    assert_ne!(run(11).0, run(12).0);
}

#[test]
fn cutoff_is_below_machine_precision() {
    for (k, eps) in [
        (cutoff::<f32>() as f64, f32::EPSILON as f64),
        (cutoff::<f64>(), f64::EPSILON),
    ] {
        assert!((6.0..=9.0).contains(&k));
        assert!((-k * k / 2.).exp() <= eps * (1. + 1e-12));
    }
}

#[test]
fn uniform_gray_loses_low_frequency_energy() {
    let map = Density::new(40, 40, &[128; 1600]).unwrap();
    let run = |iterations| {
        spectrum(
            &optimize::<f64>(
                &map,
                Settings {
                    points: 400,
                    iterations,
                    ..Default::default()
                },
            )
            .unwrap(),
        )
    };
    let initial = run(0);
    let last = run(80);
    assert!(last.low_frequency_power < 0.003);
    assert!(last.low_frequency_power < initial.low_frequency_power / 10.);
    assert!(last.radial_power.iter().any(|&v| v > 0.5));
}

#[test]
fn adaptive_tone_and_bounds() {
    let gray: Vec<_> = (0..128).map(|k| if k % 16 < 8 { 0 } else { 204 }).collect();
    let map = Density::new(16, 8, &gray).unwrap();
    for boundary in [Boundary::Reflect, Boundary::Clamp] {
        let d = optimize::<f32>(
            &map,
            Settings {
                points: 96,
                iterations: 20,
                boundary,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(
            d.points()
                .iter()
                .all(|p| (0.0..=16.).contains(&p.x) && (0.0..=8.).contains(&p.y))
        );
        assert!(d.points().iter().filter(|p| p.x < 8.).count() > 70);
        let r = d.reconstruct();
        let mean = |start| {
            r.as_chunks::<16>()
                .0
                .iter()
                .flat_map(|row| &row[start..start + 8])
                .map(|&v| v as usize)
                .sum::<usize>()
                / 64
        };
        assert!(mean(0) + 80 < mean(8));
        assert_eq!(d.preview(3, 0.4).unwrap().len(), 128 * 9);
    }
}

#[test]
fn invalid_requests_fail_cleanly() {
    assert!(Density::new(1, 1, &[255]).is_err());
    assert!(Density::new(2, 1, &[0]).is_err());
    let map = Density::new(1, 1, &[0]).unwrap();
    for (points, sigma) in [(1, 1.), (30, 0.), (30, f64::NAN)] {
        assert!(
            optimize::<f32>(
                &map,
                Settings {
                    points,
                    sigma,
                    ..Default::default()
                }
            )
            .is_err()
        );
    }
}

#[test]
fn progress_and_cancellation() {
    let map = Density::new(20, 20, &[110; 400]).unwrap();
    let settings = Settings {
        points: 200,
        iterations: 3,
        ..Default::default()
    };
    let mut moves = vec![];
    let result = optimize_with_progress::<f32>(&map, settings, |v| {
        moves.push(v);
        v < 200
    });
    assert_eq!(result.unwrap_err(), "Cancelled");
    assert_eq!(moves, [0, 128, 200]);
    let mut end = 0;
    let d = optimize_with_progress::<f32>(&map, settings, |v| {
        end = v;
        true
    })
    .unwrap();
    assert_eq!(end, 600);
    assert_eq!(
        d.points(),
        optimize::<f32>(&map, settings).unwrap().points()
    );
}

#[test]
fn matched_sheets_recover_mean_without_moving_points() {
    for value in [63u8, 191] {
        let map = Density::new(48, 48, &vec![value; 48 * 48]).unwrap();
        let d = optimize::<f64>(
            &map,
            Settings {
                points: 100,
                iterations: 6,
                ..Default::default()
            },
        )
        .unwrap();
        let (radius, estimated) = d.match_radius(value as f64).unwrap();
        assert!((estimated - value as f64).abs() < 1.);
        for gray in [
            d.preview(4, radius).unwrap(),
            d.reconstruct_matched(value as f64).unwrap(),
        ] {
            let mean = gray.iter().map(|&v| v as f64).sum::<f64>() / gray.len() as f64;
            assert!((mean - value as f64).abs() < 8., "{mean} vs {value}");
        }
    }
}

#[test]
fn random_starts_stay_isotropic_while_strata_keep_a_lattice() {
    let map = Density::new(60, 60, &[128; 3600]).unwrap();
    let ring = |initial| {
        let settings = Settings {
            points: 900,
            iterations: 60,
            initial,
            ..Default::default()
        };
        let s = spectrum(&optimize::<f64>(&map, settings).unwrap());
        // Annuli from 0.9 to 1.1 cycles per spacing hold the first lattice peak.
        let bins: Vec<_> = (0..s.anisotropy.len())
            .filter(|&k| (0.9..=1.1).contains(&((k + 1) as f64 * s.bin_width)))
            .collect();
        bins.iter().map(|&k| s.anisotropy[k]).sum::<f64>() / bins.len() as f64
    };
    let (random, strata) = (ring(Initial::Random), ring(Initial::Stratified));
    assert!(random < 1.6, "{random}");
    assert!(strata > 3., "{strata}");
}

#[test]
fn random_starts_follow_the_density() {
    // Three quarters of the mass lies in the left half.
    let weights: Vec<f64> = (0..800)
        .map(|i| if i % 40 < 20 { 3. } else { 1. })
        .collect();
    let map = Density::from_weights(40, 20, &weights).unwrap();
    let settings = Settings {
        points: 10000,
        iterations: 0,
        ..Default::default()
    };
    let d = optimize::<f32>(&map, settings).unwrap();
    let left = d.points().iter().filter(|p| p.x < 20.).count();
    // Four binomial standard deviations.
    assert!(left.abs_diff(7500) < 174, "{left}");
}

#[test]
fn expelled_points_stay_next_to_the_drawing() {
    // A dark disk on white. Random surpluses push points across its edge.
    let (w, center) = (96, 48.);
    let gray: Vec<u8> = (0..w * w)
        .map(|i| {
            let (x, y) = ((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
            if (x - center).hypot(y - center) < 24. {
                40
            } else {
                255
            }
        })
        .collect();
    let map = Density::new(w, w, &gray).unwrap();
    for seed in 0..12 {
        let settings = Settings {
            points: 300,
            iterations: 60,
            seed,
            ..Default::default()
        };
        let d = optimize::<f64>(&map, settings).unwrap();
        let farthest = d
            .points()
            .iter()
            .map(|p| (p.x - center).hypot(p.y - center))
            .fold(0., f64::max);
        assert!(farthest < 27., "seed {seed}: {farthest}");
    }
}
