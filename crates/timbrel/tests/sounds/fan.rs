use timbrel::Command;

use crate::common::sound;

use crate::{brightness, listen, loudness, start};

#[test]
fn a_faster_fan_is_louder_and_brighter() {
    let [low, high] = [0.0, 1.0].map(|speed| start(sound("fan", &[("speed", speed)]), 10).1);
    assert!(loudness(&low) + 8.0 < loudness(&high));
    assert!(brightness(&low) + 1.0 < brightness(&high));
}

#[test]
fn the_blades_take_seconds_to_follow() {
    let (mut engine, _) = start(sound("fan", &[("speed", 0.0)]), 1);
    let faster = Command::Set { layer: 0, setting: "speed", value: 1.0 };
    engine.schedule(0, faster).unwrap();
    let seconds: Vec<_> = (0..8).map(|_| loudness(&listen(&mut engine, 1))).collect();
    assert!(seconds[0] + 4.0 < seconds[7], "{seconds:?}");
    assert!(seconds[1] + 1.0 < seconds[7], "{seconds:?}");
    assert!((seconds[6] - seconds[7]).abs() < 0.5, "{seconds:?}");
}
