use std::collections::{HashMap, HashSet};

use crate::features::mapping::{KeyAction, KeyCode};

type Layer = HashMap<KeyCode, KeyAction>;

#[derive(Debug, Default)]
pub struct Bindings {
    pub standard: Layer,
    pub hypershift: Layer,
    pub hypershift_keys: HashSet<KeyCode>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Pass,
    Swallow,
    Press(Vec<KeyCode>),
    Repeat(KeyCode),
    Release(Vec<KeyCode>),
    Run(KeyAction),
}

#[derive(Debug)]
enum Held {
    Passed,
    Layer,
    Keys(Vec<KeyCode>),
}

/// Turns the keys pressed on the keyboard into what the system should receive
/// What a held key does is decided when it goes down, so that its release always matches, even when the layer or the
/// bindings changed in between
#[derive(Debug, Default)]
pub struct KeyEngine {
    bindings: Bindings,
    held: HashMap<KeyCode, Held>,
}

impl KeyEngine {
    pub fn set_bindings(&mut self, bindings: Bindings) {
        self.bindings = bindings;
    }

    pub fn on_key(&mut self, key: &KeyCode, pressed: bool) -> Step {
        if !pressed {
            return match self.held.remove(key) {
                None | Some(Held::Passed) => Step::Pass,
                Some(Held::Keys(keys)) if !keys.is_empty() => Step::Release(keys),
                Some(_) => Step::Swallow,
            };
        }
        match self.held.get(key) {
            Some(Held::Passed) => return Step::Pass,
            Some(Held::Layer) => return Step::Swallow,
            Some(Held::Keys(keys)) => {
                return keys.last().cloned().map_or(Step::Swallow, Step::Repeat)
            }
            None => {}
        }
        let (held, step) = self.press(key);
        self.held.insert(key.clone(), held);
        step
    }

    fn press(&self, key: &KeyCode) -> (Held, Step) {
        if self.is_layer_key(key) {
            return (Held::Layer, Step::Swallow);
        }
        let layered = self.held.values().any(|h| matches!(h, Held::Layer));
        let action = layered
            .then(|| self.bindings.hypershift.get(key))
            .flatten()
            .or_else(|| self.bindings.standard.get(key));
        let keys = match action {
            None => return (Held::Passed, Step::Pass),
            Some(KeyAction::Disable) => Vec::new(),
            Some(KeyAction::Keystroke(target)) => vec![target.clone()],
            Some(KeyAction::Shortcut(targets)) => targets.clone(),
            Some(action) => return (Held::Keys(Vec::new()), Step::Run(action.clone())),
        };
        let step = if keys.is_empty() {
            Step::Swallow
        } else {
            Step::Press(keys.clone())
        };
        (Held::Keys(keys), step)
    }

    /// Forget a key whose release was never seen, such as one released in a password field
    #[cfg(target_os = "macos")]
    pub fn forget(&mut self, key: &KeyCode) {
        self.held.remove(key);
    }

    pub fn is_layer_key(&self, key: &KeyCode) -> bool {
        self.bindings.hypershift_keys.contains(key)
    }

    #[cfg(target_os = "macos")]
    pub fn is_bound(&self, key: &KeyCode) -> bool {
        self.is_layer_key(key)
            || self.bindings.standard.contains_key(key)
            || self.bindings.hypershift.contains_key(key)
    }

    /// Held keys the system does not know about
    #[cfg(target_os = "macos")]
    pub fn swallowed(&self) -> impl Iterator<Item = &KeyCode> {
        self.held
            .iter()
            .filter(|(_, held)| !matches!(held, Held::Passed))
            .map(|(key, _)| key)
    }

    /// Keys the system sees as held in place of the swallowed ones
    #[cfg(any(target_os = "macos", test))]
    pub fn emitted(&self) -> impl Iterator<Item = &KeyCode> {
        self.held.values().flat_map(|held| match held {
            Held::Keys(keys) => keys.as_slice(),
            _ => &[],
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> KeyCode {
        KeyCode(name.to_string())
    }

    fn keys(names: &[&str]) -> Vec<KeyCode> {
        names.iter().map(|n| key(n)).collect()
    }

    fn bindings(standard: &[(&str, &str)], hypershift: &[(&str, &str)]) -> Bindings {
        let layer = |pairs: &[(&str, &str)]| {
            pairs
                .iter()
                .map(|(from, to)| (key(from), KeyAction::Keystroke(key(to))))
                .collect()
        };
        Bindings {
            standard: layer(standard),
            hypershift: layer(hypershift),
            hypershift_keys: [key("hold")].into_iter().collect(),
        }
    }

    fn engine(standard: &[(&str, &str)], hypershift: &[(&str, &str)]) -> KeyEngine {
        let mut engine = KeyEngine::default();
        engine.set_bindings(bindings(standard, hypershift));
        engine
    }

    #[test]
    fn a_target_stays_down_as_long_as_its_source() {
        let mut e = engine(&[("a", "ctrl")], &[]);
        assert_eq!(e.on_key(&key("a"), true), Step::Press(keys(&["ctrl"])));
        assert_eq!(e.emitted().collect::<Vec<_>>(), [&key("ctrl")]);
        assert_eq!(e.on_key(&key("c"), true), Step::Pass);
        assert_eq!(e.on_key(&key("a"), true), Step::Repeat(key("ctrl")));
        assert_eq!(e.on_key(&key("a"), false), Step::Release(keys(&["ctrl"])));
        assert_eq!(e.emitted().count(), 0);
    }

    #[test]
    fn unbound_keys_pass_both_ways() {
        let mut e = engine(&[("a", "b")], &[]);
        assert_eq!(e.on_key(&key("z"), true), Step::Pass);
        assert_eq!(e.on_key(&key("z"), false), Step::Pass);
    }

    #[test]
    fn the_layer_key_picks_hypershift_first_then_standard() {
        let mut e = engine(&[("a", "b"), ("c", "d")], &[("a", "up")]);
        assert_eq!(e.on_key(&key("hold"), true), Step::Swallow);
        assert_eq!(e.on_key(&key("hold"), true), Step::Swallow);
        assert_eq!(e.on_key(&key("a"), true), Step::Press(keys(&["up"])));
        assert_eq!(e.on_key(&key("c"), true), Step::Press(keys(&["d"])));
        e.on_key(&key("a"), false);
        assert_eq!(e.on_key(&key("hold"), false), Step::Swallow);
        assert_eq!(e.on_key(&key("a"), true), Step::Press(keys(&["b"])));
    }

    #[test]
    fn releasing_the_layer_key_first_still_releases_the_target() {
        let mut e = engine(&[("a", "b")], &[("a", "up")]);
        e.on_key(&key("hold"), true);
        e.on_key(&key("a"), true);
        e.on_key(&key("hold"), false);
        assert_eq!(e.on_key(&key("a"), true), Step::Repeat(key("up")));
        assert_eq!(e.on_key(&key("a"), false), Step::Release(keys(&["up"])));
    }

    #[test]
    fn a_key_held_before_the_layer_keeps_passing() {
        let mut e = engine(&[], &[("a", "up")]);
        e.on_key(&key("a"), true);
        e.on_key(&key("hold"), true);
        assert_eq!(e.on_key(&key("a"), true), Step::Pass);
        assert_eq!(e.on_key(&key("a"), false), Step::Pass);
    }

    #[test]
    fn new_bindings_do_not_strand_a_held_target() {
        let mut e = engine(&[("a", "ctrl")], &[]);
        e.on_key(&key("a"), true);
        e.set_bindings(Bindings::default());
        assert_eq!(e.on_key(&key("a"), false), Step::Release(keys(&["ctrl"])));
        assert_eq!(e.on_key(&key("a"), true), Step::Pass);
    }

    #[test]
    fn a_disabled_key_is_swallowed_both_ways() {
        let mut e = KeyEngine::default();
        e.set_bindings(Bindings {
            standard: [(key("a"), KeyAction::Disable)].into_iter().collect(),
            ..Bindings::default()
        });
        assert_eq!(e.on_key(&key("a"), true), Step::Swallow);
        assert_eq!(e.on_key(&key("a"), false), Step::Swallow);
    }

    #[test]
    fn holding_a_key_runs_its_action_once() {
        let launch = KeyAction::LaunchApp("app".to_string());
        let mut e = KeyEngine::default();
        e.set_bindings(Bindings {
            standard: [(key("a"), launch.clone())].into_iter().collect(),
            ..Bindings::default()
        });
        assert_eq!(e.on_key(&key("a"), true), Step::Run(launch));
        assert_eq!(e.on_key(&key("a"), true), Step::Swallow);
        assert_eq!(e.on_key(&key("a"), false), Step::Swallow);
    }
}
