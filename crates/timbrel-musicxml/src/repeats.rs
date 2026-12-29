//! Finds the order in which measures are played.

use std::collections::BTreeSet;
use std::rc::Rc;

/// What a measure says about it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Signs {
    /// A repeat goes back to here.
    pub(crate) starts_repeat: bool,
    /// How often it is played up to here, if there is a repeat sign at its end.
    pub(crate) times: Option<usize>,
    /// Which times around it is played, if it is under a bracket.
    pub(crate) endings: Option<Rc<BTreeSet<usize>>>,
}

/// The measures in the order in which they are played, `most` at the most.
pub(crate) fn unfold(measures: &[Signs], most: usize) -> Vec<usize> {
    let mut order = Vec::new();
    let (mut start, mut round, mut index) = (0, 1, 0);
    while index < measures.len() && order.len() < most {
        let signs = &measures[index];
        if signs.starts_repeat && start != index {
            (start, round) = (index, 1);
        }
        if signs.endings.as_ref().is_some_and(|rounds| !rounds.contains(&round)) {
            index += 1;
            continue;
        }
        order.push(index);
        let goes_back = signs.times.is_some_and(|times| match signs.endings {
            Some(_) => has_ending(measures, start, round + 1),
            None => round < times,
        });
        if goes_back {
            (round, index) = (round + 1, start);
            continue;
        }
        let is_bracket_over = signs.endings.is_some()
            && measures.get(index + 1).is_none_or(|next| next.endings.is_none());
        index += 1;
        if signs.times.is_some() || is_bracket_over {
            (start, round) = (index, 1);
        }
    }
    order
}

/// Whether a repeat from `start` on has a bracket for this time around.
fn has_ending(measures: &[Signs], start: usize, round: usize) -> bool {
    let section = measures[start..].iter().enumerate();
    section
        .take_while(|(index, signs)| *index == 0 || !signs.starts_repeat)
        .filter_map(|(_, signs)| signs.endings.as_ref())
        .any(|rounds| rounds.contains(&round))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `|:` and `:|` around a measure, with a number for each bracket that it is under.
    fn played(measures: &[&str]) -> Vec<usize> {
        let signs = measures.iter().map(|text| {
            let numbers = text.trim_matches([':', '|', ' ']);
            Signs {
                starts_repeat: text.starts_with("|:"),
                times: text.ends_with(":|").then_some(2),
                endings: (!numbers.is_empty()).then(|| {
                    Rc::new(numbers.split(',').map(|number| number.parse().unwrap()).collect())
                }),
            }
        });
        unfold(&signs.collect::<Vec<_>>(), 100)
    }

    #[test]
    fn repeats_and_brackets_are_played_as_written() {
        assert_eq!(played(&["", "", ""]), [0, 1, 2]);
        assert_eq!(played(&["", ":|", ""]), [0, 1, 0, 1, 2]);
        assert_eq!(played(&["", "|:", ":|", ""]), [0, 1, 2, 1, 2, 3]);
        assert_eq!(played(&["|:", "1 :|", "2", ""]), [0, 1, 0, 2, 3]);
        assert_eq!(played(&["|:", "1 :|", "2 :|", ""]), [0, 1, 0, 2, 3]);
        assert_eq!(played(&["|:", "1,2 :|", "3", "|:", ":|"]), [0, 1, 0, 1, 0, 2, 3, 4, 3, 4]);
        assert_eq!(played(&["|: :|", "|: :|"]), [0, 0, 1, 1]);
    }

    #[test]
    fn it_never_goes_on_forever() {
        let signs = Signs { times: Some(usize::MAX), ..Signs::default() };
        assert_eq!(unfold(&[signs], 1_000).len(), 1_000);
    }
}
