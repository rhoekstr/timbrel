use crate::common::sound;

use crate::{SECOND, brightness, loudness, raw_peak, rises, spread, start, unevenness};

#[test]
fn stronger_is_louder_and_higher() {
    let [breeze, usual, gale] = [0.0, 0.5, 1.0].map(|strength| {
        // Long enough for the slow changes to even out.
        start(sound("wind", &[("strength", strength), ("gustiness", 0.0)]), 60).1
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
        let gale = sound("wind", &[("strength", 1.0), ("gustiness", gustiness)]);
        assert!(raw_peak(gale, 600) < 1.0);
        let heard = start(gale, 120).1;
        heard.chunks(SECOND).map(loudness).collect::<Vec<_>>()
    });
    assert!(spread(&steady) < 4.0, "{}", spread(&steady));
    assert!(spread(&gusty) > 7.0, "{}", spread(&gusty));
    let arrivals = rises(&gusty);
    assert!(unevenness(&arrivals) >= 3, "{arrivals:?}");
}
