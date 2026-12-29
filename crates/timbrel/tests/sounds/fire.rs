use timbrel::Command;

use crate::common::sound;

use crate::{SECOND, listen, loudness, raw_peak, start, step_loudness};

/// How many crackles start in each second: moments when the highs jump far above usual.
fn crackles(heard: &[[f32; 2]]) -> Vec<usize> {
    let moments: Vec<_> =
        heard.chunks(SECOND / 500).map(|moment| step_loudness(moment, 1)).collect();
    let mut sorted = moments.clone();
    sorted.sort_by(f32::total_cmp);
    let clear = sorted[sorted.len() / 2] + 10.0;
    let starts: Vec<_> =
        moments.windows(2).map(|pair| pair[0] <= clear && pair[1] > clear).collect();
    starts.chunks(500).map(|second| second.iter().filter(|&&starts| starts).count()).collect()
}

#[test]
fn a_bigger_fire_is_louder() {
    let [embers, usual, bonfire] = [0.0, 0.5, 1.0]
        .map(|size| loudness(&start(sound("fire", &[("size", size), ("crackle", 0.0)]), 30).1));
    assert!(embers + 3.0 < usual && usual + 3.0 < bonfire);
}

#[test]
fn it_crackles_in_clusters() {
    let [none, some, lots] = [0.0, 0.5, 1.0].map(|crackle| {
        let fire = sound("fire", &[("size", 0.5), ("crackle", crackle)]);
        assert!(raw_peak(fire, 600) < 1.2);
        crackles(&start(fire, 60).1)
    });
    let total = |seconds: &[usize]| seconds.iter().sum::<usize>();
    assert_eq!(total(&none), 0, "{none:?}");
    // Nor a single pop, which is too deep to count as a crackle. The roar alone stays under 0.3,
    // and pops reach 0.5.
    assert!(raw_peak(sound("fire", &[("size", 0.5), ("crackle", 0.0)]), 120) < 0.35);
    assert!(total(&some) > 60 && total(&lots) > 2 * total(&some), "{some:?} {lots:?}");
    // If each came by itself, a second would vary by about the square root of the average.
    let average = total(&some) as f32 / some.len() as f32;
    let variance =
        some.iter().map(|&count| (count as f32 - average).powi(2)).sum::<f32>() / some.len() as f32;
    assert!(variance > 1.5 * average, "{variance} {average}");
}

#[test]
fn quiet_wood_can_start_to_crackle() {
    let (mut engine, before) = start(sound("fire", &[("size", 0.5), ("crackle", 0.0)]), 10);
    let more = Command::Set { layer: 0, setting: "crackle", value: 1.0 };
    engine.schedule(0, more).unwrap();
    let after = listen(&mut engine, 10);
    assert_eq!(crackles(&before).iter().sum::<usize>(), 0);
    assert!(crackles(&after).iter().sum::<usize>() > 20);
}
