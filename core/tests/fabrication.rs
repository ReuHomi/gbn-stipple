use gbn_stipple::*;

#[test]
fn real_weights_preserve_sub_byte_contrast_and_scale() {
    let sample = |values: &[f64]| {
        let field = Density::from_weights(3, 1, values).unwrap();
        let settings = Settings {
            points: 60,
            iterations: 5,
            ..Default::default()
        };
        optimize::<f64>(&field, settings).unwrap().points().to_vec()
    };
    assert_eq!(sample(&[0., 1., 2.]), sample(&[0., 0.5, 1.]));
    assert_ne!(sample(&[0., 1., 2.]), sample(&[0., 1.00001, 2.]));
    assert!(Density::from_weights(2, 1, &[0.0f32, 0.00003]).is_ok());
    for x in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(Density::from_weights(2, 1, &[0., x]).is_err());
    }
    assert!(Density::from_weights(2, 2, &[1., 1.]).is_err());
}

#[test]
fn mask_holes_and_edges_constrain_seeds_and_moves() {
    let mut cells = vec![true; 32 * 24];
    for (i, v) in cells.iter_mut().enumerate() {
        if (12..20).contains(&(i % 32)) || (9..14).contains(&(i / 32)) {
            *v = false;
        }
    }
    let mask = Mask::new(32, 24, &cells).unwrap();
    assert!(mask.fits(11., 5., 1.));
    assert!(!mask.fits(11.01, 5., 1.));
    assert!(!mask.fits(0.5, 0.5, 0.51));
    let map = Density::from_weights(32, 24, &[2f32; 32 * 24])
        .unwrap()
        .with_mask(mask.clone(), 1.)
        .unwrap();
    for iterations in [0, 24] {
        let settings = Settings {
            points: 80,
            iterations,
            ..Default::default()
        };
        let dots = optimize::<f32>(&map, settings).unwrap();
        assert!(
            dots.points()
                .iter()
                .all(|p| mask.fits(p.x as f64, p.y as f64, 1.))
        );
        let layout = Layout::new(&dots, 1., None, 0., None).unwrap();
        assert_eq!(layout.check(0., 0., Some(&mask)).unwrap().outside_mask, 0);
    }
    assert!(
        Density::new(32, 24, &[0; 32 * 24])
            .unwrap()
            .with_mask(mask, 10.)
            .is_err()
    );
}

#[test]
fn counts_all_unordered_pairs_even_when_they_share_a_neighbor() {
    let dots = Distribution::from_points(
        100,
        50,
        0.7,
        [0.5, 1.5, 2.5, 5.5].map(|x| Point { x, y: 20. }).to_vec(),
    )
    .unwrap();
    let layout = Layout::new(&dots, 1., Some(120.), 10., Some(2.)).unwrap();
    let s = layout.check(0., 1., None).unwrap();
    assert_eq!((s.closest, s.gap), (1., -1.));
    assert_eq!(s.overlapping_pairs, 2);
    assert_eq!(s.violating_pairs, 3);
    assert_eq!(s.outside_artwork, 1);
    assert_eq!(layout.check(4.1, 0., None).unwrap().violating_pairs, 5);
    assert!(layout.check(-1., 0., None).is_err());
    assert!(Layout::new(&dots, 1., Some(100.), 50., None).is_err());
}

#[test]
fn physical_csv_and_svg_share_origin_and_scale() {
    let d = Distribution::from_points(
        50,
        25,
        0.7,
        vec![Point { x: 5., y: 5. }, Point { x: 45., y: 20. }],
    )
    .unwrap();
    let l = Layout::new(&d, 0.4, Some(120.), 10., Some(1.2)).unwrap();
    let mut svg = vec![];
    let mut csv = vec![];
    l.svg(&mut svg, true).unwrap();
    l.csv(&mut csv).unwrap();
    let svg = String::from_utf8(svg).unwrap();
    assert!(svg.contains(r#"width="120mm" height="82mm" viewBox="0 0 120 82""#));
    assert!(svg.contains(r#"cx="20" cy="20" r="0.6""#));
    assert!(svg.contains("M0 0H100"));
    assert_eq!(
        String::from_utf8(csv).unwrap(),
        "id,x_mm,y_mm,diameter_mm\n0,20,20,1.2\n1,100,50,1.2\n"
    );
    assert!(l.check(1., 0.5, None).unwrap().passes());
}

#[test]
fn corridors_as_wide_as_the_disk_keep_seeds_apart() {
    fn check<T: num_traits::Float>(vertical: bool) {
        let cells: Vec<_> = (0..900)
            .map(|i| if vertical { i % 30 } else { i / 30 } % 10 == 5)
            .collect();
        let mask = Mask::new(30, 30, &cells).unwrap();
        let map = Density::new(30, 30, &[0; 900])
            .unwrap()
            .with_mask(mask.clone(), 0.5)
            .unwrap();
        let settings = Settings {
            points: 300,
            iterations: 3,
            ..Default::default()
        };
        let dots = optimize::<T>(&map, settings).unwrap();
        let layout = Layout::new(&dots, 0.01, None, 0., None).unwrap();
        let spacing = layout.check(0., 0., Some(&mask)).unwrap();
        assert!(spacing.closest > 0.);
        assert_eq!(spacing.outside_mask, 0);
    }
    for vertical in [true, false] {
        check::<f32>(vertical);
        check::<f64>(vertical);
    }
}

#[test]
fn tangent_disks_pass_at_every_page_scale() {
    let mask = Mask::new(3, 3, &[true; 9]).unwrap();
    let r = 0.7;
    let dots =
        Distribution::from_points(3, 3, 0.7, [r, 2.3].map(|x| Point { x, y: r }).to_vec()).unwrap();
    for width in 1..2000 {
        let layout = Layout::new(&dots, r, Some(width as f64 * 0.1), 0., None).unwrap();
        let s = layout.check(0., 0., Some(&mask)).unwrap();
        assert_eq!((s.outside_artwork, s.outside_mask), (0, 0), "{width}");
    }
}
