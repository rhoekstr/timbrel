//! Keeps count of what one file says and the other cannot.

use std::collections::BTreeMap;

/// Each thing once, with how often it came and where first.
#[derive(Default)]
pub(crate) struct LeftOut {
    found: BTreeMap<String, (usize, String)>,
    /// What needs no count, in the order in which it came.
    remarks: Vec<String>,
}

impl LeftOut {
    pub(crate) fn add(&mut self, what: &str, place: impl FnOnce() -> String) {
        self.found.entry(what.to_owned()).or_insert_with(|| (0, place())).0 += 1;
    }

    pub(crate) fn remark(&mut self, remark: String) {
        if !self.remarks.contains(&remark) {
            self.remarks.push(remark);
        }
    }

    pub(crate) fn into_lines(self) -> Vec<String> {
        let counted = self.found.into_iter().map(|(what, (count, place))| match count {
            1 => format!("{place}: {what}"),
            _ => format!("{place}: {what}, and {} more", count - 1),
        });
        self.remarks.into_iter().chain(counted).collect()
    }
}
