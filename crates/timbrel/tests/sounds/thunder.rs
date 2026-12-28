use crate::common::sound;

use crate::{SECOND, brightness, loudness, raw_peak, spread, start};

fn thunder(nearness: f32) -> Vec<[f32; 2]> {
    start(sound("thunder", &[("pace", 1.0), ("nearness", nearness)]), 60).1
}

#[test]
fn near_thunder_is_louder_and_sharper() {
    let [far, near] = [0.0, 1.0].map(thunder);
    assert!(loudness(&far) + 5.0 < loudness(&near));
    assert!(brightness(&far) + 10.0 < brightness(&near));
    assert!(raw_peak(sound("thunder", &[("pace", 1.0), ("nearness", 1.0)]), 600) < 1.5);
}

#[test]
fn it_rolls_in_surges() {
    let steps: Vec<_> = thunder(0.4).chunks(SECOND / 5).map(loudness).collect();
    assert!(spread(&steps) > 4.0, "{}", spread(&steps));
}
