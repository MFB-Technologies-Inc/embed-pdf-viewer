//! A store that only sees each transaction's detached batch
//! (`packages/engine/main/test/helpers/CheckpointRows.ts`): it replays the
//! `checkpoint` of every committed reply and reads the generation back.
//!
//! It works on JSON as the reply envelope spells a batch (ordered `[key,
//! value]` pairs, `null` removing the entry; `resources` by id as the
//! payload holding the bytes; `released` a list of ids), so this crate needs
//! no engine types. Tables keep a JavaScript `Map`'s order: a key set again
//! keeps its place, a removed one closes the gap.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

/// A table in insertion order (`Map<string, T>`).
pub type Table = Vec<(String, Value)>;

/// One committed batch, its bytes resolved (`SyncCheckpointChanges`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct CheckpointBatch {
    pub effective: Vec<(String, Option<Value>)>,
    pub kept_aside: Vec<(String, Option<Value>)>,
    pub pending: Vec<(String, Option<Value>)>,
    pub resources: BTreeMap<String, Vec<u8>>,
    pub released: Vec<String>,
}

impl CheckpointBatch {
    /// The batch a reply's `checkpoint` spells, its bytes the reply's
    /// `payloads`. Panics on a batch that is not spelled so: a test reads
    /// only what the engine wrote.
    pub fn from_wire(batch: &Value, payloads: &[Vec<u8>]) -> Self {
        let pairs = |name: &str| -> Vec<(String, Option<Value>)> {
            batch[name]
                .as_array()
                .unwrap_or_else(|| panic!("checkpoint.{name} is not a list: {batch}"))
                .iter()
                .map(|pair| {
                    let key = pair[0].as_str().unwrap_or_else(|| panic!("no key in {pair}"));
                    (key.to_owned(), Some(pair[1].clone()).filter(|value| !value.is_null()))
                })
                .collect()
        };
        let resources = batch["resources"]
            .as_object()
            .unwrap_or_else(|| panic!("checkpoint.resources is not a map: {batch}"))
            .iter()
            .map(|(id, named)| {
                let index = named["payload"].as_u64().expect("a payload index") as usize;
                (id.clone(), payloads[index].clone())
            })
            .collect();
        let released = batch["released"]
            .as_array()
            .unwrap_or_else(|| panic!("checkpoint.released is not a list: {batch}"))
            .iter()
            .map(|id| id.as_str().expect("a resource id").to_owned())
            .collect();
        Self {
            effective: pairs("effective"),
            kept_aside: pairs("keptAside"),
            pending: pairs("pending"),
            resources,
            released,
        }
    }
}

fn install(table: &mut Table, changes: &[(String, Option<Value>)]) {
    for (key, value) in changes {
        match value {
            None => table.retain(|(held, _)| held != key),
            Some(value) => match table.iter_mut().find(|(held, _)| held == key) {
                Some((_, held)) => *held = value.clone(),
                None => table.push((key.clone(), value.clone())),
            },
        }
    }
}

/// The rows storage holds, rebuilt from the batches alone
/// (`CheckpointRows`).
#[derive(Debug, Clone, Default)]
pub struct CheckpointRows {
    pub effective: Table,
    pub held: Table,
    pub pending: Table,
    pub resources: BTreeMap<String, Vec<u8>>,
    pub changes: Vec<CheckpointBatch>,
}

impl CheckpointRows {
    /// Keep one committed batch (`commit`).
    pub fn commit(&mut self, batch: CheckpointBatch) {
        install(&mut self.effective, &batch.effective);
        install(&mut self.held, &batch.kept_aside);
        install(&mut self.pending, &batch.pending);
        for (id, bytes) in &batch.resources {
            self.resources.insert(id.clone(), bytes.clone());
        }
        for id in &batch.released {
            self.resources.remove(id);
        }
        self.changes.push(batch);
    }

    /// The generation `header` names (`format`, `version`, `base`,
    /// `userId`, `generation`): the checkpoint as JSON without its bytes,
    /// pending submissions in position order, and the bytes (`read`).
    pub fn read(&self, header: &Value) -> (Value, BTreeMap<String, Vec<u8>>) {
        let mut checkpoint = Map::new();
        for field in ["format", "version", "base", "userId", "generation"] {
            checkpoint.insert(field.into(), header[field].clone());
        }
        let values = |table: &Table| Value::Array(table.iter().map(|(_, v)| v.clone()).collect());
        let mut pending: Vec<&Value> = self.pending.iter().map(|(_, value)| value).collect();
        pending.sort_by_key(|stored| stored["position"].as_u64().expect("a position"));
        checkpoint.insert("effective".into(), values(&self.effective));
        checkpoint.insert("keptAside".into(), values(&self.held));
        checkpoint.insert("pending".into(), Value::Array(pending.into_iter().cloned().collect()));
        (Value::Object(checkpoint), self.resources.clone())
    }
}
