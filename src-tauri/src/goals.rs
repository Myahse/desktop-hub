//! Your goals for the year: each with its steps, or something to count ("read 12 books"), and the
//! month it should be there. Kept in the settings on this PC, like the to-do list (`todo.rs`).

use crate::todo::Item;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

const KEY: &str = "goals";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goal {
    pub id: String,
    pub text: String,
    pub year: i32,
    /// 1 to 12; 0: some time this year
    pub month: u32,
    pub steps: Vec<Item>,
    /// how many there are to be (0: nothing to count), and how many there are
    pub target: u32,
    pub count: u32,
    pub done: bool,
}

impl Goal {
    pub fn new(text: &str, year: i32) -> Self {
        let text = text.trim().to_string();
        Self { id: format!("g{}", chrono::Local::now().timestamp_micros()), target: counts(&text), text, year, ..Default::default() }
    }

    /// How far it is, from 0 to 1: reached, counted, or its steps.
    pub fn part(&self) -> f32 {
        let steps = self.steps.iter().filter(|s| s.done).count();
        match () {
            _ if self.done => 1.0,
            _ if self.target > 0 => (self.count as f32 / self.target as f32).min(1.0),
            _ if !self.steps.is_empty() => steps as f32 / self.steps.len() as f32,
            _ => 0.0,
        }
    }

    /// Something in it was ticked or counted: all there means reached, and no longer all means not yet.
    pub fn settle(&mut self) {
        self.done = false;
        self.done = self.part() >= 1.0;
    }

    /// Its month is over, and it is not there.
    pub fn late(&self, year: i32, month: u32) -> bool {
        !self.done && (self.year < year || self.year == year && self.month > 0 && self.month < month)
    }
}

/// "Read 12 books" is something to count: 12. Only a number right after the first word, with a
/// word after it ("Run 10 km" is counted too; "Be 10" or "In 2027, move" is not).
fn counts(text: &str) -> u32 {
    let mut w = text.split_whitespace().skip(1);
    let n = w.next().and_then(|n| n.parse::<u32>().ok()).unwrap_or(0);
    let unit = w.next().is_some_and(|u| u.chars().next().is_some_and(char::is_alphabetic));
    if unit && (2..=1000).contains(&n) { n } else { 0 }
}

/// The open ones first, by their month (those without one after them), then the reached ones.
pub fn order(goals: &[Goal], year: i32) -> Vec<usize> {
    let mut o: Vec<usize> = (0..goals.len()).filter(|i| goals[*i].year == year).collect();
    o.sort_by_key(|i| (goals[*i].done, if goals[*i].month == 0 { 13 } else { goals[*i].month }));
    o
}

/// None: they can't be read right now (never save over them then).
pub fn list(app: &AppHandle) -> Option<Vec<Goal>> {
    let db = app.try_state::<crate::db::DbState>()?;
    let raw = crate::db::get_setting(&db.lock(), KEY);
    match raw {
        Ok(raw) => serde_json::from_str(&raw).ok(),
        // (only "nothing saved yet" is an empty list)
        Err(e) if e == rusqlite::Error::QueryReturnedNoRows.to_string() => Some(Vec::new()),
        Err(_) => None,
    }
}

pub fn save(app: &AppHandle, goals: &[Goal]) {
    if let (Some(db), Ok(s)) = (app.try_state::<crate::db::DbState>(), serde_json::to_string(goals)) {
        let _ = crate::db::set_setting(&db.lock(), KEY, &s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counted_ones() {
        for (t, n) in [("Read 12 books", 12), ("Courir 10 km", 10), ("Learn Python", 0), ("Be 10", 0), ("Save 5000 euros", 0), ("Sleep 8h a night", 0), ("Top 10 2 win", 0)] {
            assert_eq!(counts(t), n, "{t}");
        }
    }

    #[test]
    fn how_far() {
        let step = |done| Item { done, ..Default::default() };
        let mut g = Goal::new("Move to a new flat", 2027);
        assert_eq!(g.part(), 0.0);
        g.steps = vec![step(true), step(false)];
        g.settle();
        assert!(!g.done && g.part() == 0.5);
        g.steps[1].done = true;
        g.settle();
        assert!(g.done && g.part() == 1.0);
        g.steps[0].done = false;
        g.settle();
        assert!(!g.done);
        let mut b = Goal::new("Read 2 books", 2027);
        b.count = 3;
        b.settle();
        assert!(b.done && b.part() == 1.0);
        // (ticked by hand, with nothing in it)
        let g = Goal { done: true, ..Goal::new("Learn to swim", 2027) };
        assert_eq!(g.part(), 1.0);
    }

    #[test]
    fn in_order_and_late() {
        let g = |month, done| Goal { month, done, year: 2027, ..Default::default() };
        let l = [g(0, false), g(9, false), g(1, true), g(3, false), Goal { year: 2026, ..g(1, false) }];
        assert_eq!(order(&l, 2027), [3, 1, 0, 2]);
        assert!(l[3].late(2027, 4) && !l[3].late(2027, 3) && !l[0].late(2027, 12) && !l[2].late(2027, 5) && l[4].late(2027, 1));
    }
}
