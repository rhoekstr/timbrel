use timbrel::{Command, Setting, Sound};

use crate::{SECOND, listen, loudness, peak, start, step_loudness};

/// The seconds at which a wave breaks: louder than the five seconds around it, and well
/// above the usual sea.
fn breaks(heard: &[[f32; 2]]) -> Vec<usize> {
    let seconds: Vec<_> = heard.chunks(SECOND).map(loudness).collect();
    let mut sorted = seconds.clone();
    sorted.sort_by(f32::total_cmp);
    let calm = sorted[sorted.len() / 5];
    (2..seconds.len() - 2)
        .filter(|&index| {
            let around = &seconds[index - 2..=index + 2];
            seconds[index] > calm + 4.0 && around.iter().all(|&other| other <= seconds[index])
        })
        .collect()
}

#[test]
fn bigger_waves_are_louder_and_farther_apart() {
    let [small, big] = [0.0, 1.0].map(|size| start(Sound::Surf { size }, 240).1);
    assert!(loudness(&small) + 8.0 < loudness(&big));
    assert!(peak(&big) < 1.4, "{}", peak(&big));
    let [small, big] = [breaks(&small), breaks(&big)];
    // Every 4.4 to 7.7 seconds, and every 8 to 14.
    assert!((30..=54).contains(&small.len()), "{small:?}");
    assert!((16..=30).contains(&big.len()), "{big:?}");
    let gaps = big.windows(2).map(|pair| pair[1] - pair[0]);
    assert!(gaps.clone().max().unwrap() >= gaps.min().unwrap() + 3, "{big:?}");
}

#[test]
fn a_change_of_size_is_smooth() {
    let (mut engine, _) = start(Sound::Surf { size: 0.0 }, 5);
    let bigger = Command::Set { layer: 0, setting: Setting::Size, value: 1.0 };
    engine.schedule(0, bigger).unwrap();
    let during = listen(&mut engine, 1);
    let after = listen(&mut engine, 30);
    assert!(step_loudness(&during, 1) < step_loudness(&after, 1) + 2.0);
}
