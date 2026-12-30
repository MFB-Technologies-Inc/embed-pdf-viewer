//! `shared-by-key.ts`: one object per key, for as long as anyone holds it.

use std::borrow::Borrow;
use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::Hash;
use std::rc::{Rc, Weak};

/// `sharedByKey`: whoever asks for a key again while someone holds its object
/// gets the same one, so readers can compare it with `Rc::ptr_eq`. Once
/// nobody has it, it is freed. Nothing tells the map when that happens, so
/// the freed keys go the next time it makes an object: it never has more keys
/// than objects were held then, and that one.
///
/// A key that refers to its own object would keep it from being freed.
pub struct SharedByKey<Key, Value: ?Sized> {
    shared: RefCell<HashMap<Key, Weak<Value>>>,
}

impl<Key, Value: ?Sized> Default for SharedByKey<Key, Value> {
    fn default() -> Self {
        SharedByKey { shared: RefCell::default() }
    }
}

impl<Key: Eq + Hash, Value: ?Sized> SharedByKey<Key, Value> {
    /// The object of `key`, which `create` makes when nobody holds one.
    pub fn get<Q>(&self, key: &Q, create: impl FnOnce(&Q) -> Rc<Value>) -> Rc<Value>
    where
        Key: Borrow<Q>,
        Q: Eq + Hash + ToOwned<Owned = Key> + ?Sized,
    {
        if let Some(held) = self.shared.borrow().get(key).and_then(Weak::upgrade) {
            return held;
        }
        // Not under a borrow: `create` may ask for another key.
        let value = create(key);
        let mut shared = self.shared.borrow_mut();
        shared.retain(|_, held| held.strong_count() > 0);
        shared.insert(key.to_owned(), Rc::downgrade(&value));
        value
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // ts: packages/core/main/test/shared-by-key.test.ts:7
    #[test]
    fn gives_the_same_object_for_a_key_while_someone_holds_it_and_another_for_each_key() {
        let created = RefCell::new(Vec::new());
        let shared = SharedByKey::<String, String>::default();
        let get = |key: &str| {
            shared.get(key, |key| {
                created.borrow_mut().push(key.to_owned());
                Rc::new(key.to_owned())
            })
        };
        let a = get("a");
        assert!(Rc::ptr_eq(&get("a"), &a));
        assert!(!Rc::ptr_eq(&get("b"), &a));
        assert_eq!(*created.borrow(), ["a", "b"]);
    }

    // ts: packages/core/main/test/shared-by-key.test.ts:16
    #[test]
    fn frees_an_object_nobody_holds_and_makes_a_new_one_when_its_key_is_asked_for_again() {
        let created = RefCell::new(0);
        let shared = SharedByKey::<String, String>::default();
        let get = |key: &str| {
            shared.get(key, |key| {
                *created.borrow_mut() += 1;
                Rc::new(key.to_owned())
            })
        };
        let freed = Rc::downgrade(&get("a"));
        assert!(freed.upgrade().is_none());
        assert_eq!(created.replace(0), 1);
        let again = get("a");
        assert_eq!(*created.borrow(), 1);
        assert!(Rc::ptr_eq(&get("a"), &again));
    }

    /// The TypeScript's `FinalizationRegistry`: keys come and go without end.
    #[test]
    fn the_keys_of_freed_objects_go_too() {
        let shared = SharedByKey::<String, String>::default();
        let get = |key: &str| shared.get(key, |key| Rc::new(key.to_owned()));
        let held = get("held");
        for n in 0..100 {
            get(&n.to_string());
        }
        assert_eq!(shared.shared.borrow().len(), 2);
        assert!(Rc::ptr_eq(&get("held"), &held));
    }
}
