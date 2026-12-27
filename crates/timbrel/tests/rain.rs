//! What rain promises. Whether it sounds like rain is for people to judge.

use timbrel::{BLOCK_FRAMES, Command, Engine, SAMPLE_RATE, Setting, Sound};

const SECOND: usize = SAMPLE_RATE as usize;

/// Rain at full level, without its fade-in.
fn rain(intensity: f32, distance: f32, seconds: usize) -> (Engine, Vec<[f32; 2]>) {
    let mut engine = Engine::new(7);
    let sound = Sound::Rain { intensity, distance };
    engine.schedule(0, Command::Start { layer: 0, sound, level: 1.0 }).unwrap();
    listen(&mut engine, 2);
    let heard = listen(&mut engine, seconds);
    (engine, heard)
}

fn listen(engine: &mut Engine, seconds: usize) -> Vec<[f32; 2]> {
    let (mut left, mut right) = ([0.0; BLOCK_FRAMES], [0.0; BLOCK_FRAMES]);
    let mut heard = Vec::new();
    while heard.len() < seconds * SECOND {
        engine.render(&mut left, &mut right);
        heard.extend(left.into_iter().zip(right).map(|(left, right)| [left, right]));
    }
    heard
}

fn loudness(heard: &[[f32; 2]]) -> f32 {
    let power: f64 = heard.iter().flatten().map(|&sample| f64::from(sample).powi(2)).sum();
    10.0 * (power / (heard.len() * 2) as f64).log10() as f32
}

fn peak(heard: &[[f32; 2]]) -> f32 {
    heard.iter().flatten().fold(0.0, |peak, sample| peak.max(sample.abs()))
}

/// How much of the sound is high, from the size of its steps against its own size.
fn brightness(heard: &[[f32; 2]]) -> f32 {
    let steps: Vec<_> =
        heard.windows(2).map(|pair| [pair[1][0] - pair[0][0], pair[1][1] - pair[0][1]]).collect();
    loudness(&steps) - loudness(heard)
}

/// How far the peaks stand above the average. Separate drops raise it, and a
/// steady wash alone gives about 13.
fn spikiness(heard: &[[f32; 2]]) -> f32 {
    20.0 * peak(heard).log10() - loudness(heard)
}

#[test]
fn harder_rain_is_louder_and_closes_the_gaps_between_drops() {
    let [light, medium, heavy] = [0.0, 0.5, 1.0].map(|intensity| rain(intensity, 0.0, 20).1);
    assert!(loudness(&light) + 6.0 < loudness(&medium));
    assert!(loudness(&medium) + 6.0 < loudness(&heavy));
    assert!(spikiness(&light) > 24.0);
    assert!(spikiness(&light) > spikiness(&heavy) + 4.0);
    // Without close drops of its own, a downpour is just static.
    assert!(spikiness(&heavy) > 16.0);
    // And its wash is farther off, so duller.
    assert!(brightness(&heavy) + 2.0 < brightness(&medium));
}

#[test]
fn far_rain_is_softer_and_duller_with_no_single_drops() {
    let [near, far] = [0.0, 1.0].map(|distance| rain(0.5, distance, 20).1);
    assert!(loudness(&far) + 6.0 < loudness(&near));
    assert!(brightness(&far) + 6.0 < brightness(&near));
    assert!(spikiness(&far) < 16.0);
}

#[test]
fn a_setting_changes_gently_and_ends_up_where_it_was_sent() {
    // From far away, so that no single drop can upset the first moment.
    let (mut engine, before) = rain(0.2, 1.0, 10);
    let set = |setting, value| Command::Set { layer: 0, setting, value };
    engine.schedule(0, set(Setting::Intensity, 1.0)).unwrap();
    let first_moment = &listen(&mut engine, 1)[..SECOND / 100];
    assert!(loudness(first_moment) < loudness(&before) + 6.0, "it does not jump");
    let after = listen(&mut engine, 10);
    assert!((loudness(&after) - loudness(&rain(1.0, 1.0, 10).1)).abs() < 1.0);
    engine.schedule(0, set(Setting::Distance, 0.0)).unwrap();
    listen(&mut engine, 1);
    // Even close by, a downpour has a dull roar behind it.
    assert!(brightness(&after) + 4.0 < brightness(&listen(&mut engine, 10)));
}

#[test]
fn starting_rain_again_moves_it_to_the_new_settings() {
    let (mut engine, _) = rain(1.0, 0.0, 1);
    engine.schedule(0, Command::Stop { layer: 0 }).unwrap();
    let sound = Sound::Rain { intensity: 1.0, distance: 1.0 };
    engine.schedule(0, Command::Start { layer: 0, sound, level: 1.0 }).unwrap();
    listen(&mut engine, 2);
    let heard = listen(&mut engine, 10);
    assert_eq!(engine.refused_starts(), 0);
    assert!((loudness(&heard) - loudness(&rain(1.0, 1.0, 10).1)).abs() < 1.0);
}

#[test]
fn rain_never_reaches_the_ceiling_or_wanders_off() {
    // The engine cuts anything past 1, so rain must stay below it by itself.
    let (mut engine, _) = rain(1.0, 0.0, 0);
    let minutes: Vec<_> = (0..10).map(|_| listen(&mut engine, 60)).collect();
    for minute in &minutes {
        assert!(peak(minute) < 1.0);
        assert!((loudness(minute) + 22.5).abs() < 3.0, "{}", loudness(minute));
    }
}

#[test]
fn rain_does_not_repeat() {
    let (_, heard) = rain(0.5, 0.0, 60);
    // Each stretch of eight samples, as raw bits. Two the same would mean a loop.
    let (stretches, _) = heard.as_chunks::<8>();
    let mut stretches: Vec<_> =
        stretches.iter().map(|stretch| stretch.map(|frame| frame[0].to_bits())).collect();
    let count = stretches.len();
    stretches.sort_unstable();
    stretches.dedup();
    assert_eq!(stretches.len(), count);
}

#[test]
fn rain_falls_all_around() {
    let (_, near) = rain(0.0, 0.0, 20);
    let loud = peak(&near) / 2.0;
    let lopsided = |a: f32, b: f32| a.abs() > loud && b.abs() < a.abs() / 4.0;
    assert!(near.iter().any(|&[left, right]| lopsided(left, right)));
    assert!(near.iter().any(|&[left, right]| lopsided(right, left)));
    let (_, far) = rain(0.5, 1.0, 1);
    assert!(far.iter().any(|[left, right]| left != right));
}
