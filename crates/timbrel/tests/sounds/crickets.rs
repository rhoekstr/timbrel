use timbrel::{Command, Setting, Sound};

use crate::{SECOND, listen, loudness, peak, start};

fn crickets(count: f32, temperature: f32, seconds: usize) -> Vec<[f32; 2]> {
    start(Sound::Crickets { count, temperature }, seconds).1
}

/// How many chirps there are: loud moments that follow at least a sixth of a second of quiet.
fn chirps(heard: &[[f32; 2]]) -> usize {
    let threshold = peak(heard) / 3.0;
    let (mut chirps, mut quiet) = (0, SECOND);
    for [left, right] in heard {
        if left.abs().max(right.abs()) > threshold {
            chirps += usize::from(quiet > SECOND / 6);
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    chirps
}

#[test]
fn chirps_follow_the_temperature() {
    // Dolbear's law gives 40 a minute at 10 degrees and 110 at 20. Each cricket has its own
    // pace, within a tenth of that, and stops for a rest now and then.
    for (temperature, expected) in [(10.0, 40.0), (20.0, 110.0)] {
        let counted = chirps(&crickets(1.0, temperature, 60)) as f32;
        assert!((expected * 0.7..expected * 1.15).contains(&counted), "{counted}");
    }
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
    let biggest_step = |heard: &[[f32; 2]]| {
        heard.windows(2).fold(0.0_f32, |most, pair| most.max((pair[1][0] - pair[0][0]).abs()))
    };
    let usual = biggest_step(&before);
    for (setting, value) in [(Setting::Count, 1.0), (Setting::Temperature, 10.0)] {
        engine.schedule(0, Command::Set { layer: 0, setting, value }).unwrap();
        assert!(biggest_step(&listen(&mut engine, 2)) <= usual * 1.1);
    }
    // One cricket is left, and it is a cold night.
    assert!(chirps(&listen(&mut engine, 30)) <= 23);
}
