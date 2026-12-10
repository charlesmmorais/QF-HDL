//! Effect system (manuscript §6.2).

use serde::{Deserialize, Serialize};
use std::fmt;

/// One computational effect.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Effect {
    /// U — unitary evolution.
    Unitary,
    /// A — allocation / preparation.
    Allocate,
    /// M — measurement.
    Measure,
    /// D — discard or reset.
    DiscardOrReset,
    /// C — classical control, classical communication or wait.
    ClassicalControlOrWait,
    /// Q — distribution of pairs or quantum transfer.
    QuantumCommunication,
    /// R — reconfiguration.
    Reconfigure,
    /// O — simulator-only observation.
    SimulatorObserve,
}

impl Effect {
    pub const ALL: [Effect; 8] = [
        Effect::Unitary,
        Effect::Allocate,
        Effect::Measure,
        Effect::DiscardOrReset,
        Effect::ClassicalControlOrWait,
        Effect::QuantumCommunication,
        Effect::Reconfigure,
        Effect::SimulatorObserve,
    ];

    /// Short letter used in the manuscript tables (`U`, `A`, ...).
    pub fn letter(self) -> char {
        match self {
            Effect::Unitary => 'U',
            Effect::Allocate => 'A',
            Effect::Measure => 'M',
            Effect::DiscardOrReset => 'D',
            Effect::ClassicalControlOrWait => 'C',
            Effect::QuantumCommunication => 'Q',
            Effect::Reconfigure => 'R',
            Effect::SimulatorObserve => 'O',
        }
    }

    /// Long identifier used by the API (manuscript §6.2).
    pub fn api_name(self) -> &'static str {
        match self {
            Effect::Unitary => "unitary",
            Effect::Allocate => "allocate",
            Effect::Measure => "measure",
            Effect::DiscardOrReset => "discard_or_reset",
            Effect::ClassicalControlOrWait => "classical_control_or_wait",
            Effect::QuantumCommunication => "quantum_communication",
            Effect::Reconfigure => "reconfigure",
            Effect::SimulatorObserve => "simulator_observe",
        }
    }

    fn bit(self) -> u8 {
        1 << (self as u8)
    }
}

/// A set of effects, stored as a bit set.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct EffectSet(u8);

impl EffectSet {
    pub const EMPTY: EffectSet = EffectSet(0);

    pub fn single(e: Effect) -> Self {
        EffectSet(e.bit())
    }
    pub fn insert(&mut self, e: Effect) {
        self.0 |= e.bit();
    }
    pub fn contains(self, e: Effect) -> bool {
        self.0 & e.bit() != 0
    }
    pub fn union(self, other: EffectSet) -> EffectSet {
        EffectSet(self.0 | other.0)
    }
    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
    pub fn iter(self) -> impl Iterator<Item = Effect> {
        Effect::ALL.into_iter().filter(move |e| self.contains(*e))
    }
    /// Effects that a `unitary` block may not perform (manuscript §6.2).
    pub fn forbidden_in_unitary(self) -> EffectSet {
        let mut out = EffectSet::EMPTY;
        for e in self.iter() {
            if e != Effect::Unitary {
                out.insert(e);
            }
        }
        out
    }
    pub fn letters(self) -> String {
        self.iter().map(Effect::letter).collect()
    }
}

impl fmt::Display for EffectSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{{{}}}", self.letters())
    }
}

impl FromIterator<Effect> for EffectSet {
    fn from_iter<T: IntoIterator<Item = Effect>>(iter: T) -> Self {
        let mut s = EffectSet::EMPTY;
        for e in iter {
            s.insert(e);
        }
        s
    }
}

impl Serialize for EffectSet {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let names: Vec<&str> = self.iter().map(Effect::api_name).collect();
        names.serialize(s)
    }
}

impl<'de> Deserialize<'de> for EffectSet {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v: Vec<Effect> = Vec::deserialize(d)?;
        Ok(v.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_api_names() {
        let s: EffectSet = [Effect::Measure, Effect::Unitary, Effect::Allocate]
            .into_iter()
            .collect();
        assert_eq!(s.letters(), "UAM");
        let json = serde_json::to_string(&s).unwrap();
        assert_eq!(json, r#"["unitary","allocate","measure"]"#);
        let back: EffectSet = serde_json::from_str(&json).unwrap();
        assert_eq!(back, s);
        assert_eq!(s.forbidden_in_unitary().letters(), "AM");
    }
}
