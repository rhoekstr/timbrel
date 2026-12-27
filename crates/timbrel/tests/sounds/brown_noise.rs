use timbrel::{Command, Setting, Sound};

use crate::{SECOND, brightness, listen, loudness, peak, start};

/// The sound with its lows cut away, a little more for each octave down.
fn steps(heard: &[[f32; 2]], apart: usize) -> f32 {
    let steps: Vec<_> = heard
        .windows(apart + 1)
        .map(|frames| [frames[apart][0] - frames[0][0], frames[apart][1] - frames[0][1]])
        .collect();
    loudness(&steps)
}

#[test]
fn it_falls_by_half_for_every_octave() {
    let (_, heard) = start(Sound::BrownNoise { brightness: 0.0, swell: 0.0 }, 20);
    // Brown noise is a random walk, so four times as long goes twice as far, or 6 dB.
    assert!((steps(&heard, 32) - steps(&heard, 8) - 6.0).abs() < 0.5);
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
    assert!(steps(&during, 1) < steps(&after, 1) + 1.0);
    let expected = start(Sound::BrownNoise { brightness: 1.0, swell: 0.0 }, 5).1;
    assert!((loudness(&after) - loudness(&expected)).abs() < 1.0);
}

#[test]
fn it_swells_in_uneven_waves() {
    let heard = start(Sound::BrownNoise { brightness: 0.3, swell: 1.0 }, 120).1;
    let halves: Vec<_> = heard.chunks(SECOND / 2).map(loudness).collect();
    let smooth: Vec<_> = halves.windows(4).map(|four| four.iter().sum::<f32>() / 4.0).collect();
    let middle = smooth.iter().sum::<f32>() / smooth.len() as f32;
    let crossings: Vec<_> = (1..smooth.len())
        .filter(|&index| smooth[index - 1] < middle && smooth[index] >= middle)
        .collect();
    // A wave takes 7 to 13 seconds, so there are 9 to 17 in two minutes.
    assert!((8..=18).contains(&crossings.len()), "{}", crossings.len());
    let lengths = crossings.windows(2).map(|pair| pair[1] - pair[0]);
    assert!(lengths.clone().max().unwrap() >= lengths.min().unwrap() + 4);
    let steady = start(Sound::BrownNoise { brightness: 0.3, swell: 0.0 }, 20).1;
    assert!(steady.chunks(SECOND).all(|second| (loudness(second) - loudness(&steady)).abs() < 3.0));
}
