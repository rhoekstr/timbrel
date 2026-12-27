use timbrel::{Command, Setting, Sound};

use crate::{SECOND, listen, loudness, peak, start, step_loudness};

#[test]
fn more_water_is_louder_and_steadier() {
    let [trickle, usual, rush] = [0.0, 0.5, 1.0].map(|flow| start(Sound::Stream { flow }, 30).1);
    assert!(loudness(&trickle) + 4.0 < loudness(&usual));
    assert!(loudness(&usual) + 4.0 < loudness(&rush));
    assert!(peak(&rush) < 0.8, "{}", peak(&rush));

    // Single bubbles stand out in a trickle, and blur together in a rush.
    let spread = |heard: &[[f32; 2]]| {
        let mut moments: Vec<_> = heard.chunks(SECOND / 50).map(loudness).collect();
        moments.sort_by(f32::total_cmp);
        moments[moments.len() * 9 / 10] - moments[moments.len() / 10]
    };
    assert!(spread(&trickle) > spread(&rush) + 4.0, "{} {}", spread(&trickle), spread(&rush));
    assert!(trickle.iter().any(|[left, right]| left != right));
}

#[test]
fn a_change_of_flow_is_smooth() {
    let (mut engine, _) = start(Sound::Stream { flow: 0.0 }, 5);
    let rush = Command::Set { layer: 0, setting: Setting::Flow, value: 1.0 };
    engine.schedule(0, rush).unwrap();
    let during = listen(&mut engine, 1);
    let after = listen(&mut engine, 5);
    assert!(step_loudness(&during, 1) < step_loudness(&after, 1) + 2.0);
}
