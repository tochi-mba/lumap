use super::*;

fn textured_wall(w: u32, h: u32) -> (Gray, Gray) {
    let black = Gray::from_fn(w, h, |x, y| {
        let grain = if (x + y) % 2 == 0 { 10 } else { 0 };
        30 + grain
    });
    let white = Gray::from_fn(w, h, |x, y| {
        let grain = if (x + y) % 2 == 0 { 10 } else { 0 };
        210 + grain
    });
    (white, black)
}

#[test]
fn shirts_over_moving_picture_are_called_body_in_at_least_nine_of_ten_cells() {
    let (w, h) = (GRID_W, GRID_H);
    let (white, black) = textured_wall(w, h);
    let reach = vec![true; (w * h) as usize];
    for reflectance in [0.05_f32, 0.50, 0.80] {
        let mut clf = WallClassifier::new(&white, &black);
        let proj = Gray::from_fn(w, h, |x, _| {
            let phase = (f32::from(x as u16) / f32::from(w as u16)) * std::f32::consts::TAU;
            (180.0 + 55.0 * phase.sin()) as u8
        });
        let exp: Vec<u8> = (0..(w * h) as usize)
            .map(|i| {
                let b = f32::from(black.data[i]);
                let span = f32::from(white.data[i] - black.data[i]);
                (b + span * (f32::from(proj.data[i]) / 255.0)).clamp(0.0, 255.0) as u8
            })
            .collect();
        let mut obs = exp.clone();
        let mut body_cells = Vec::new();
        for y in 25..65 {
            for x in 60..90 {
                let i = y as usize * w as usize + x as usize;
                // Flat shirt hides wall grain and reflects `reflectance` of projector light.
                let shirt = (15.0 + f32::from(proj.data[i]) * reflectance).clamp(0.0, 255.0) as u8;
                obs[i] = shirt;
                body_cells.push(i);
            }
        }
        let observed = Gray {
            width: w,
            height: h,
            data: obs,
        };
        let report = clf.classify(&FrameInput {
            observed: &observed,
            expected_lo: &exp,
            expected_hi: &exp,
            reach: &reach,
            gain: 1.0,
            offset: 0.0,
            t_secs: 0.1,
            person_mask: None,
        });
        let hit = body_cells
            .iter()
            .filter(|&&i| report.labels[i] == CellLabel::Body)
            .count();
        assert!(
            hit * 10 >= body_cells.len() * 9,
            "reflectance {reflectance}: only {hit}/{} called Body",
            body_cells.len()
        );
    }
}

#[test]
fn three_hours_of_sunset_give_no_shadow_and_lamp_settles_within_two_seconds() {
    let (w, h) = (GRID_W, GRID_H);
    let (white, black) = textured_wall(w, h);
    let reach = vec![true; (w * h) as usize];
    let base_exp: Vec<u8> = (0..(w * h) as usize)
        .map(|i| black.data[i].saturating_add(100))
        .collect();

    // 3 hours of sunset (+120 grey levels gradually over 10800 s).
    let mut clf = WallClassifier::new(&white, &black);
    for step in 0..=1080 {
        let t = f64::from(step) * 10.0;
        let drift = (120.0 * (t / 10_800.0)) as f32;
        let obs = Gray {
            width: w,
            height: h,
            data: base_exp
                .iter()
                .map(|&e| (f32::from(e) + drift).clamp(0.0, 255.0) as u8)
                .collect(),
        };
        let report = clf.classify(&FrameInput {
            observed: &obs,
            expected_lo: &base_exp,
            expected_hi: &base_exp,
            reach: &reach,
            gain: 1.0,
            offset: 0.0,
            t_secs: t,
            person_mask: None,
        });
        assert!(
            report.people_mask.data.iter().all(|&p| p == 0),
            "false shadow during sunset at t={t}"
        );
    }

    // Sudden lamp (+60 across whole wall): light_changed immediately, zero shadows after 2 s.
    let mut lamp_clf = WallClassifier::new(&white, &black);
    let lamp_obs = Gray {
        width: w,
        height: h,
        data: base_exp
            .iter()
            .map(|&e| e.saturating_add(60))
            .collect(),
    };
    let r0 = lamp_clf.classify(&FrameInput {
        observed: &lamp_obs,
        expected_lo: &base_exp,
        expected_hi: &base_exp,
        reach: &reach,
        gain: 1.0,
        offset: 0.0,
        t_secs: 0.0,
        person_mask: None,
    });
    assert!(r0.shares.light_changed);
    assert!(r0.people_mask.data.iter().all(|&p| p == 0));

    let r1 = lamp_clf.classify(&FrameInput {
        observed: &lamp_obs,
        expected_lo: &base_exp,
        expected_hi: &base_exp,
        reach: &reach,
        gain: 1.0,
        offset: 0.0,
        t_secs: 1.1,
        person_mask: None,
    });
    assert!(!r1.shares.light_changed);
    let r2 = lamp_clf.classify(&FrameInput {
        observed: &lamp_obs,
        expected_lo: &base_exp,
        expected_hi: &base_exp,
        reach: &reach,
        gain: 1.0,
        offset: 0.0,
        t_secs: 2.0,
        person_mask: None,
    });
    assert!(!r2.shares.light_changed);
    assert!(r2.people_mask.data.iter().all(|&p| p == 0));
}

#[test]
fn dark_content_is_unknown_torch_is_other_light_and_sleeping_person_never_ages_in() {
    let (w, h) = (GRID_W, GRID_H);
    let (white, black) = textured_wall(w, h);
    let reach = vec![true; (w * h) as usize];
    let mut clf = WallClassifier::new(&white, &black);

    // Dark content (E - B = 10 < 18) -> Unknown.
    let dark_exp: Vec<u8> = black.data.iter().map(|&b| b + 10).collect();
    let dark_obs = Gray {
        width: w,
        height: h,
        data: dark_exp.clone(),
    };
    let dark_report = clf.classify(&FrameInput {
        observed: &dark_obs,
        expected_lo: &dark_exp,
        expected_hi: &dark_exp,
        reach: &reach,
        gain: 1.0,
        offset: 0.0,
        t_secs: 0.0,
        person_mask: None,
    });
    assert!(dark_report.shares.too_dark);
    assert!(dark_report.labels.iter().all(|&l| l == CellLabel::Unknown));

    // Bright torch above white -> OtherLight.
    let lit_exp: Vec<u8> = black.data.iter().map(|&b| b + 100).collect();
    let mut torch_obs = Gray {
        width: w,
        height: h,
        data: lit_exp.clone(),
    };
    torch_obs.data[10 * w as usize + 10] = 255;
    let torch_report = clf.classify(&FrameInput {
        observed: &torch_obs,
        expected_lo: &lit_exp,
        expected_hi: &lit_exp,
        reach: &reach,
        gain: 1.0,
        offset: 0.0,
        t_secs: 0.1,
        person_mask: None,
    });
    assert_eq!(torch_report.labels[10 * w as usize + 10], CellLabel::OtherLight);

    // Person asleep in the beam for 15 minutes never becomes furniture.
    let mut person_obs = Gray {
        width: w,
        height: h,
        data: lit_exp.clone(),
    };
    let mut person_mask = Gray::new(w, h);
    for y in 20..50 {
        for x in 40..60 {
            let i = y as usize * w as usize + x as usize;
            person_obs.data[i] = black.data[i];
            person_mask.data[i] = 255;
        }
    }
    for t in [1.0, 300.0, 650.0, 900.0] {
        let rep = clf.classify(&FrameInput {
            observed: &person_obs,
            expected_lo: &lit_exp,
            expected_hi: &lit_exp,
            reach: &reach,
            gain: 1.0,
            offset: 0.0,
            t_secs: t,
            person_mask: Some(&person_mask),
        });
        assert!(rep.furniture_added.is_none(), "person aged in at t={t}");
    }

    // Non-person chair left for 10+ minutes becomes furniture and can be undone.
    let mut chair_clf = WallClassifier::new(&white, &black);
    let _ = chair_clf.classify(&FrameInput {
        observed: &person_obs,
        expected_lo: &lit_exp,
        expected_hi: &lit_exp,
        reach: &reach,
        gain: 1.0,
        offset: 0.0,
        t_secs: 1.0,
        person_mask: None,
    });
    let Some(added) = chair_clf
        .classify(&FrameInput {
            observed: &person_obs,
            expected_lo: &lit_exp,
            expected_hi: &lit_exp,
            reach: &reach,
            gain: 1.0,
            offset: 0.0,
            t_secs: 605.0,
            person_mask: None,
        })
        .furniture_added
    else {
        panic!("static non-person chair becomes furniture after 10 minutes");
    };
    assert!(added.message.contains("furniture"));
    assert!(chair_clf.undo_furniture(added.id));
    assert!(!chair_clf.undo_furniture(added.id));
}
