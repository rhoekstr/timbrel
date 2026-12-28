use crate::common::sound;

use crate::{SECOND, loudness, raw_peak, spread, start};

#[test]
fn more_water_is_louder_and_steadier() {
    let [trickle, usual, rush] =
        [0.0, 0.5, 1.0].map(|flow| start(sound("stream", &[("flow", flow)]), 30).1);
    assert!(loudness(&trickle) + 4.0 < loudness(&usual));
    assert!(loudness(&usual) + 4.0 < loudness(&rush));
    assert!(raw_peak(sound("stream", &[("flow", 1.0)]), 600) < 0.85);

    // Single bubbles stand out in a trickle, and blur together in a rush.
    let [separate, blurred] = [&trickle, &rush]
        .map(|heard| spread(&heard.chunks(SECOND / 50).map(loudness).collect::<Vec<_>>()));
    assert!(separate > blurred + 4.0, "{separate} {blurred}");
    assert!(trickle.iter().any(|[left, right]| left != right));
}
