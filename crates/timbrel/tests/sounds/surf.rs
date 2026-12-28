use crate::common::sound;

use crate::{SECOND, loudness, raw_peak, start, unevenness};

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
    let [small, big] = [0.0, 1.0].map(|size| start(sound("surf", &[("size", size)]), 240).1);
    assert!(loudness(&small) + 8.0 < loudness(&big));
    // The limiter turns the biggest few down.
    assert!(raw_peak(sound("surf", &[("size", 1.0)]), 600) < 1.4);
    let [small, big] = [breaks(&small), breaks(&big)];
    // They start every 4.4 to 7.7 seconds, and every 8 to 14.
    assert!((30..=54).contains(&small.len()), "{small:?}");
    assert!((16..=30).contains(&big.len()), "{big:?}");
    assert!(unevenness(&big) >= 3, "{big:?}");
}
