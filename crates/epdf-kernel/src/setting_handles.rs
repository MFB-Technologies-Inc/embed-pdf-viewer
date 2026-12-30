//! Values the settings hold beside their JSON: an app's function, a sync connection. The settings
//! are one JSON value, so such a value is stored there as `{"$member": n}`, into this table. The
//! same value reads back as the same handle, so giving the viewer the one it has changes nothing,
//! as the TypeScript's `Object.is` decides; another one is a change of its setting.

use std::cell::{Cell, RefCell};

use serde_json::Value;

use crate::settings::Settings;

pub(crate) struct SettingHandles<T> {
    /// The member that names a handle of this table.
    member: &'static str,
    entries: RefCell<Vec<(u64, T)>>,
    next: Cell<u64>,
    write_depth: Cell<usize>,
}

impl<T: Clone> SettingHandles<T> {
    pub fn new(member: &'static str) -> Self {
        SettingHandles {
            member,
            entries: RefCell::default(),
            next: Cell::new(0),
            write_depth: Cell::new(0),
        }
    }

    /// The handle of `value`: the one it has, by `is_same`, or a new one.
    pub fn handle_of(&self, value: &T, is_same: impl Fn(&T) -> bool) -> u64 {
        let found =
            self.entries.borrow().iter().find(|(_, held)| is_same(held)).map(|(handle, _)| *handle);
        found.unwrap_or_else(|| {
            let handle = self.next.get();
            self.next.set(handle + 1);
            self.entries.borrow_mut().push((handle, value.clone()));
            handle
        })
    }

    /// The value a setting names, if it names one of this table.
    pub fn get(&self, setting: &Value) -> Option<T> {
        let named = setting.get(self.member).and_then(Value::as_u64)?;
        let entries = self.entries.borrow();
        entries.iter().find(|(handle, _)| *handle == named).map(|(_, held)| held.clone())
    }

    /// Run a settings write, then drop the values neither the registered settings nor the current
    /// ones name. A write that a settings listener makes inside another waits for the outer one,
    /// so every listener of the outer event can still read its value.
    pub fn write(&self, settings: &Settings, write: impl FnOnce()) {
        self.write_depth.set(self.write_depth.get() + 1);
        write();
        let depth = self.write_depth.get() - 1;
        self.write_depth.set(depth);
        if depth == 0 {
            let named = settings.named_handles(self.member);
            // Dropping a value can release what it captured.
            let removed: Vec<_> = self
                .entries
                .borrow_mut()
                .extract_if(.., |(handle, _)| !named.contains(handle))
                .collect();
            drop(removed);
        }
    }
}
