//! Maps whose changes during a run can be taken back, entry by entry
//! (`packages/engine/services/src/shared/journaledMap.ts`).
//!
//! Upstream shares one `MapJournal` between several maps; here each map
//! keeps its own log, and the sync tracker begins, keeps and takes back all
//! of them together. A run that is taken back costs what it changed, not
//! the size of the maps. The maps keep a JavaScript `Map`'s order: a set of
//! a key already there keeps its place, a delete closes the gap, and taking
//! back a delete appends the key again, as `Map.prototype.set` does.

use std::collections::HashSet;
use std::hash::Hash;

use indexmap::IndexMap;

/// What one run changed in one map: each entry's value before the run
/// first changed it (`MapJournal.before`).
#[derive(Debug, Clone)]
pub(crate) struct MapLog<K, V> {
    before: Vec<(K, Option<V>)>,
    noted: HashSet<K>,
}

impl<K: Clone + Eq + Hash, V: Clone> Default for MapLog<K, V> {
    fn default() -> Self {
        Self { before: Vec::new(), noted: HashSet::new() }
    }
}

impl<K: Clone + Eq + Hash, V: Clone> MapLog<K, V> {
    /// `map` is about to change `key`: keep what it holds now, the first
    /// time in the run (`note`).
    pub fn note(&mut self, map: &IndexMap<K, V>, key: &K) {
        if self.noted.contains(key) {
            return;
        }
        self.noted.insert(key.clone());
        self.before.push((key.clone(), map.get(key).cloned()));
    }

    /// Put back every entry the run changed, last first (`takeBack`).
    pub fn take_back(&mut self, map: &mut IndexMap<K, V>) {
        for (key, value) in self.before.drain(..).rev() {
            match value {
                Some(value) => {
                    map.insert(key, value);
                }
                None => {
                    map.shift_remove(&key);
                }
            }
        }
        self.noted.clear();
    }

    /// Each entry the run touched, its value before the run and now, in
    /// first-write order (`MapJournal.changesOf`). Read before the run is
    /// kept or taken back, which forget it.
    pub fn changes<'a>(
        &'a self,
        map: &'a IndexMap<K, V>,
    ) -> impl Iterator<Item = (&'a K, Option<&'a V>, Option<&'a V>)> + 'a {
        self.before.iter().map(move |(key, before)| (key, before.as_ref(), map.get(key)))
    }

    /// Forget the run (`forget`).
    pub fn clear(&mut self) {
        self.before.clear();
        self.noted.clear();
    }

    /// How many entries the run noted: what taking it back costs.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.before.len()
    }
}

/// A map whose changes during a run can be taken back (`JournaledMap`).
/// Made empty: entries come in through [`JournaledMap::set`].
#[derive(Debug, Clone)]
pub(crate) struct JournaledMap<K, V> {
    map: IndexMap<K, V>,
    log: MapLog<K, V>,
    /// A run is open: each entry's first change is noted.
    open: bool,
}

impl<K: Clone + Eq + Hash, V: Clone> Default for JournaledMap<K, V> {
    fn default() -> Self {
        Self { map: IndexMap::new(), log: MapLog::default(), open: false }
    }
}

impl<K: Clone + Eq + Hash, V: Clone> JournaledMap<K, V> {
    /// Start a run (`begin`).
    pub fn begin(&mut self) {
        self.log.clear();
        self.open = true;
    }

    /// The run stands (`keep`).
    pub fn keep(&mut self) {
        self.log.clear();
        self.open = false;
    }

    /// Take the run back (`takeBack`).
    pub fn take_back(&mut self) {
        self.log.take_back(&mut self.map);
        self.open = false;
    }

    /// Run `body` without notes: what it changes stays, also when the run is
    /// taken back (`unnoted`).
    pub fn unnoted<T>(&mut self, body: impl FnOnce(&mut Self) -> T) -> T {
        let open = self.open;
        self.open = false;
        let answer = body(self);
        self.open = open;
        answer
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.map.get(key)
    }

    pub fn contains_key(&self, key: &K) -> bool {
        self.map.contains_key(key)
    }

    pub fn set(&mut self, key: K, value: V) {
        if self.open {
            self.log.note(&self.map, &key);
        }
        self.map.insert(key, value);
    }

    pub fn delete(&mut self, key: &K) -> bool {
        if !self.map.contains_key(key) {
            return false;
        }
        if self.open {
            self.log.note(&self.map, key);
        }
        self.map.shift_remove(key);
        true
    }

    pub fn clear(&mut self) {
        if self.open {
            let keys: Vec<K> = self.map.keys().cloned().collect();
            for key in &keys {
                self.log.note(&self.map, key);
            }
        }
        self.map.clear();
    }

    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.map.keys()
    }

    pub fn values(&self) -> impl Iterator<Item = &V> {
        self.map.values()
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Each entry the open run touched, its value before the run and now,
    /// in first-write order (`MapJournal.changesOf`).
    pub fn changes(&self) -> impl Iterator<Item = (&K, Option<&V>, Option<&V>)> {
        self.log.changes(&self.map)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_run_taken_back_puts_every_entry_back_and_costs_what_it_changed() {
        let mut map: JournaledMap<String, i32> = JournaledMap::default();
        for (key, value) in [("a", 1), ("b", 2), ("c", 3)] {
            map.set(key.into(), value);
        }
        map.begin();
        map.set("b".into(), 20);
        map.set("b".into(), 21);
        map.delete(&"a".into());
        map.set("d".into(), 4);
        assert_eq!(map.log.len(), 3, "one note per entry changed");
        map.take_back();
        let entries: Vec<(&String, &i32)> = map.map.iter().collect();
        // `a` comes back at the end, as `Map.prototype.set` appends it.
        assert_eq!(entries, [(&"b".into(), &2), (&"c".into(), &3), (&"a".into(), &1)]);
    }

    #[test]
    fn the_changes_of_a_run_are_each_entry_before_and_after_in_first_write_order() {
        let mut map: JournaledMap<String, i32> = JournaledMap::default();
        map.set("a".into(), 1);
        map.set("b".into(), 2);
        map.begin();
        map.set("b".into(), 20);
        map.delete(&"a".into());
        map.set("c".into(), 3);
        map.set("b".into(), 21);
        let changes: Vec<(String, Option<i32>, Option<i32>)> = map
            .changes()
            .map(|(key, before, after)| (key.clone(), before.copied(), after.copied()))
            .collect();
        assert_eq!(
            changes,
            [
                ("b".into(), Some(2), Some(21)),
                ("a".into(), Some(1), None),
                ("c".into(), None, Some(3)),
            ]
        );
        map.keep();
        assert_eq!(map.changes().count(), 0, "a kept run is forgotten");
    }

    #[test]
    fn what_runs_unnoted_stays_when_the_run_is_taken_back() {
        let mut map: JournaledMap<String, i32> = JournaledMap::default();
        map.begin();
        map.unnoted(|map| map.set("read".into(), 1));
        map.set("written".into(), 2);
        map.take_back();
        assert_eq!(map.get(&"read".into()), Some(&1));
        assert_eq!(map.get(&"written".into()), None);
    }
}
