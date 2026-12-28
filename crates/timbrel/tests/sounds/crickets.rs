use timbrel::Command;

use crate::common::sound;

use crate::{SECOND, listen, loudness, peak, start};

fn crickets(count: f32, temperature: f32, seconds: usize) -> Vec<[f32; 2]> {
    start(sound("crickets", &[("count", count), ("temperature", temperature)]), seconds).1
}

/// Each chirp of a lone cricket and the silence after it. A chirp starts at a loud moment
/// that follows at least a sixth of a second of quiet.
fn chirps(heard: &[[f32; 2]]) -> Vec<&[[f32; 2]]> {
    let threshold = peak(heard) / 5.0;
    let (mut starts, mut quiet) = (Vec::new(), SECOND);
    for (frame, [left, right]) in heard.iter().enumerate() {
        if left.abs().max(right.abs()) > threshold {
            if quiet > SECOND / 6 {
                starts.push(frame);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    starts.windows(2).map(|pair| &heard[pair[0]..pair[1]]).collect()
}

/// The usual number of seconds from the start of one chirp to the next.
fn seconds_per_chirp(heard: &[[f32; 2]]) -> f32 {
    let mut lengths: Vec<_> = chirps(heard).iter().map(|chirp| chirp.len()).collect();
    lengths.sort_unstable();
    lengths[lengths.len() / 2] as f32 / SECOND as f32
}

#[test]
fn chirps_follow_the_temperature() {
    // Dolbear's law gives 40 a minute at 10 degrees and 110 at 20. Each cricket has its own
    // pace, up to a quarter slower or a seventh faster than that.
    for (temperature, expected) in [(10.0, 60.0 / 40.0), (20.0, 60.0 / 110.0)] {
        let measured = seconds_per_chirp(&crickets(1.0, temperature, 60));
        assert!((expected * 0.8..expected * 1.35).contains(&measured), "{measured}");
    }
}

#[test]
fn chirps_do_not_repeat_like_a_machine() {
    let heard = crickets(1.0, 20.0, 60);
    let mut chirps = chirps(&heard);
    let count = chirps.len();
    chirps.sort_by(|a, b| peak(a).total_cmp(&peak(b)));
    assert!(peak(chirps[count / 4]) < 0.85 * peak(chirps[count * 3 / 4]));
    chirps.sort_by_key(|chirp| chirp.len());
    assert!((chirps[count / 4].len() as f32) < 0.95 * chirps[count * 3 / 4].len() as f32);
}

#[test]
fn more_crickets_are_louder_but_stay_under_the_ceiling() {
    let [one, dozen, all] = [1.0, 12.0, 24.0].map(|count| crickets(count, 20.0, 60));
    assert!(loudness(&one) + 2.0 < loudness(&dozen));
    assert!(loudness(&dozen) < loudness(&all));
    assert!(peak(&all) < 0.8);
}

#[test]
fn each_cricket_has_a_place() {
    let heard = crickets(12.0, 20.0, 20);
    // Over a whole moment, so that the shimmer, which differs in each ear, cannot pass for
    // a cricket on one side.
    let leans: Vec<_> = heard
        .chunks(SECOND / 50)
        .filter(|moment| loudness(moment) > loudness(&heard))
        .map(|moment| {
            let ear = |ear: usize| moment.iter().map(|frame| frame[ear].powi(2)).sum::<f32>();
            ear(0) / ear(1)
        })
        .collect();
    assert!(leans.iter().any(|&lean| lean > 2.0) && leans.iter().any(|&lean| lean < 0.5));
}

#[test]
fn a_change_never_jumps() {
    let sound = sound("crickets", &[("count", 24.0), ("temperature", 35.0)]);
    for (setting, value) in [("count", 1.0), ("temperature", 10.0)] {
        let [(mut changed, before), (mut same, _)] = [start(sound, 1), start(sound, 1)];
        changed.schedule(0, Command::Set { layer: 0, setting, value }).unwrap();
        let [changed, same] = [&mut changed, &mut same].map(|engine| listen(engine, 1));
        // For the first thousandth of a second, nobody could tell the two apart.
        let mut moment = changed.iter().zip(&same).take(SECOND / 1_000);
        let limit = peak(&before) / 50.0;
        assert!(moment.all(|(a, b)| (a[0] - b[0]).abs().max((a[1] - b[1]).abs()) < limit));
        assert_ne!(changed, same);
    }
}

#[test]
fn a_change_ends_up_where_it_was_sent() {
    let (mut engine, before) =
        start(sound("crickets", &[("count", 24.0), ("temperature", 35.0)]), 10);
    for (setting, value) in [("count", 1.0), ("temperature", 10.0)] {
        engine.schedule(0, Command::Set { layer: 0, setting, value }).unwrap();
    }
    listen(&mut engine, 2);
    let after = listen(&mut engine, 30);
    assert!(loudness(&after) + 2.0 < loudness(&before));
    assert!(seconds_per_chirp(&after) > 1.2);
}
