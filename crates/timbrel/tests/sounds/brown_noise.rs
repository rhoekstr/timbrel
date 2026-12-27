use timbrel::{Command, Setting, Sound};

use crate::{SECOND, brightness, listen, loudness, peak, start, step_loudness};

#[test]
fn it_falls_by_half_for_every_octave() {
    let (_, heard) = start(Sound::BrownNoise { brightness: 0.0, swell: 0.0 }, 20);
    // Brown noise is a random walk, so four times as long goes twice as far, or 6 dB.
    assert!((step_loudness(&heard, 32) - step_loudness(&heard, 8) - 6.0).abs() < 0.5);
}

#[test]
fn brighter_is_higher_and_about_as_loud() {
    let [deep, bright] =
        [0.0, 1.0].map(|brightness| start(Sound::BrownNoise { brightness, swell: 0.0 }, 20).1);
    assert!(brightness(&deep) + 8.0 < brightness(&bright));
    assert!((loudness(&deep) - loudness(&bright)).abs() < 5.0);
    // The peaks of steady noise stay below about 7 times its average, or 17 dB.
    assert!(loudness(&deep) < -18.0 && peak(&deep) < 0.8);
    assert!(deep.iter().any(|[left, right]| left != right));
}

#[test]
fn a_change_of_brightness_is_smooth() {
    let (mut engine, before) = start(Sound::BrownNoise { brightness: 0.0, swell: 0.0 }, 5);
    let brighter = Command::Set { layer: 0, setting: Setting::Brightness, value: 1.0 };
    engine.schedule(0, brighter).unwrap();
    let during = listen(&mut engine, 1);
    let after = listen(&mut engine, 5);
    assert!(brightness(&during[..SECOND / 100]) < brightness(&before) + 6.0);
    assert!(step_loudness(&during, 1) < step_loudness(&after, 1) + 1.0);
    let expected = start(Sound::BrownNoise { brightness: 1.0, swell: 0.0 }, 5).1;
    assert!((loudness(&after) - loudness(&expected)).abs() < 1.0);
}

#[test]
fn a_change_of_swell_is_gentle() {
    let sound = Sound::BrownNoise { brightness: 0.3, swell: 0.0 };
    let [(mut changed, _), (mut same, _)] = [start(sound, 0), start(sound, 0)];
    let waves = Command::Set { layer: 0, setting: Setting::Swell, value: 1.0 };
    changed.schedule(0, waves).unwrap();
    let [changed, same] = [&mut changed, &mut same].map(|engine| listen(engine, 1));
    let quieter = |from: usize, to: usize| loudness(&same[from..to]) - loudness(&changed[from..to]);
    assert!(quieter(0, SECOND / 100) < 1.0);
    assert!(quieter(SECOND / 4, SECOND / 2) > 3.0);
}

#[test]
fn it_swells_in_uneven_waves() {
    let heard = start(Sound::BrownNoise { brightness: 0.3, swell: 1.0 }, 120).1;
    let seconds: Vec<_> = heard.chunks(SECOND).map(loudness).collect();
    let middle = seconds.iter().sum::<f32>() / seconds.len() as f32;
    let rises: Vec<_> = (1..seconds.len())
        .filter(|&index| seconds[index - 1] < middle && seconds[index] >= middle)
        .collect();
    // A wave takes 7 to 13 seconds, so there are 9 to 17 in two minutes, give or take one
    // cut short at either end.
    assert!((8..=18).contains(&rises.len()), "{}", rises.len());
    let lengths = rises.windows(2).map(|pair| pair[1] - pair[0]);
    assert!(lengths.clone().max().unwrap() >= lengths.min().unwrap() + 2);
    let steady = start(Sound::BrownNoise { brightness: 0.3, swell: 0.0 }, 20).1;
    assert!(steady.chunks(SECOND).all(|second| (loudness(second) - loudness(&steady)).abs() < 3.0));
}
