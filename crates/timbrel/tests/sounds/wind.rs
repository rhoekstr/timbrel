use timbrel::{Command, Setting, Sound};

use crate::{SECOND, brightness, listen, loudness, peak, start, step_loudness};

#[test]
fn stronger_is_louder_and_higher() {
    let [breeze, usual, gale] = [0.0, 0.5, 1.0].map(|strength| {
        // Long enough for the slow changes to even out.
        start(Sound::Wind { strength, gustiness: 0.0 }, 60).1
    });
    assert!(loudness(&breeze) + 6.0 < loudness(&usual));
    assert!(loudness(&usual) + 6.0 < loudness(&gale));
    // The highs grow faster than the rest.
    assert!(brightness(&breeze) < brightness(&gale));
    // Even a breeze can be heard.
    assert!(loudness(&breeze) > -50.0);
    assert!(gale.iter().any(|[left, right]| left != right));
}

#[test]
fn gusts_come_and_go_unevenly() {
    let [steady, gusty] = [0.0, 1.0].map(|gustiness| {
        let heard = start(Sound::Wind { strength: 1.0, gustiness }, 120).1;
        assert!(peak(&heard) < 1.0);
        heard.chunks(SECOND).map(loudness).collect::<Vec<_>>()
    });
    let spread = |seconds: &[f32]| {
        let mut sorted = seconds.to_vec();
        sorted.sort_by(f32::total_cmp);
        sorted[sorted.len() * 9 / 10] - sorted[sorted.len() / 10]
    };
    assert!(spread(&steady) < 4.0, "{}", spread(&steady));
    assert!(spread(&gusty) > 7.0, "{}", spread(&gusty));

    let middle = gusty.iter().sum::<f32>() / gusty.len() as f32;
    let arrivals: Vec<_> = (1..gusty.len())
        .filter(|&index| gusty[index - 1] < middle && gusty[index] >= middle)
        .collect();
    let gaps = arrivals.windows(2).map(|pair| pair[1] - pair[0]);
    assert!(gaps.clone().max().unwrap() >= gaps.min().unwrap() + 3, "{arrivals:?}");
}

#[test]
fn a_change_of_strength_is_smooth() {
    let (mut engine, _) = start(Sound::Wind { strength: 0.0, gustiness: 0.0 }, 5);
    let gale = Command::Set { layer: 0, setting: Setting::Strength, value: 1.0 };
    engine.schedule(0, gale).unwrap();
    let during = listen(&mut engine, 1);
    let after = listen(&mut engine, 5);
    // It has hardly begun after a hundredth of a second, and it is over in a second.
    assert!(loudness(&during[..SECOND / 100]) + 15.0 < loudness(&after));
    assert!(step_loudness(&during, 1) < step_loudness(&after, 1) + 2.0);
}
