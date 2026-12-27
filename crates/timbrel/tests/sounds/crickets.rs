use timbrel::{Command, Setting, Sound};

use crate::{SECOND, listen, loudness, peak, start, steps};

fn crickets(count: f32, temperature: f32, seconds: usize) -> Vec<[f32; 2]> {
    start(Sound::Crickets { count, temperature }, seconds).1
}

/// Each stretch from the start of one chirp to the start of the next. A chirp is a loud
/// moment that follows at least a sixth of a second of quiet.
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
    let loud = peak(&heard) / 4.0;
    let leans = |a: f32, b: f32| a.abs() > loud && b.abs() < a.abs() / 2.0;
    assert!(heard.iter().any(|&[left, right]| leans(left, right)));
    assert!(heard.iter().any(|&[left, right]| leans(right, left)));
}

#[test]
fn settings_change_without_a_click() {
    let (mut engine, before) = start(Sound::Crickets { count: 24.0, temperature: 35.0 }, 10);
    // A click is a step far bigger than any the crickets take by themselves.
    let biggest_step = |heard: &[[f32; 2]]| peak(&steps(heard, 1));
    let usual = biggest_step(&before);
    for (setting, value) in [(Setting::Count, 1.0), (Setting::Temperature, 10.0)] {
        engine.schedule(0, Command::Set { layer: 0, setting, value }).unwrap();
        assert!(biggest_step(&listen(&mut engine, 2)) <= usual * 1.1);
    }
    // One cricket is left, and it is a cold night.
    assert!(seconds_per_chirp(&listen(&mut engine, 30)) > 1.2);
}
