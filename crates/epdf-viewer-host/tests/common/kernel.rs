//! A kernel thread on the test's own thread: the engine's replies arrive
//! through a channel, and the virtual clock moves only when a test advances
//! it, so a deadline fires exactly when the test says.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use epdf_ffi::KernelPost;
use epdf_kernel::engine::{DocumentHandle, Engine};
use epdf_kernel::{Error, Promise, rt};
use epdf_viewer_host::engine_worker::EngineWorker;
use epdf_viewer_host::host_table::HostTable;
use epdf_viewer_host::native_engine::NativeEngine;
use serde_json::{Value, json};

type Job = Box<dyn FnOnce() + Send>;

pub struct Kernel {
    jobs: Receiver<Job>,
    post: KernelPost,
    workers: RefCell<Vec<EngineWorker>>,
}

impl Default for Kernel {
    fn default() -> Self {
        Self::new()
    }
}

impl Kernel {
    pub fn new() -> Kernel {
        let (tx, jobs): (Sender<Job>, Receiver<Job>) = channel();
        let tx = Arc::new(Mutex::new(tx));
        let post: KernelPost = Arc::new(move |job| tx.lock().unwrap().send(job).is_ok());
        Kernel { jobs, post, workers: RefCell::new(Vec::new()) }
    }

    /// An engine on its own worker, opening as `identity` with `scope`.
    pub fn engine(&self, identity: Value, scope: Option<Vec<String>>) -> Rc<NativeEngine> {
        let worker = EngineWorker::spawn();
        self.workers.borrow_mut().push(worker.clone());
        Rc::new(NativeEngine::new(worker, self.post.clone(), scope).identified(Some(identity)))
    }

    /// Another engine on the worker of the last one, counting its document
    /// ids from the start again: what the first engine left open is in its
    /// way.
    pub fn twin(&self, identity: Value, scope: Option<Vec<String>>) -> Rc<NativeEngine> {
        let worker = self.workers.borrow().last().cloned().expect("an engine to share with");
        Rc::new(NativeEngine::new(worker, self.post.clone(), scope).identified(Some(identity)))
    }

    /// Run every reply that arrived and everything it lets run.
    pub fn run(&self) {
        loop {
            rt::run_until_stalled();
            match self.jobs.try_recv() {
                Ok(job) => job(),
                Err(_) => {
                    rt::run_until_stalled();
                    if let Ok(job) = self.jobs.try_recv() {
                        job();
                        continue;
                    }
                    return;
                }
            }
        }
    }

    /// How `promise` settles, waiting for the worker as long as it takes.
    /// The clock does not move.
    pub fn settle<T: Clone + 'static>(&self, promise: &Promise<T>) -> Result<T, Error> {
        loop {
            self.run();
            if let Some(result) = promise.peek() {
                return result;
            }
            match self.jobs.recv_timeout(Duration::from_secs(60)) {
                Ok(job) => job(),
                Err(_) => panic!("nothing settled the promise"),
            }
        }
    }

    /// Run until `done` holds, waiting for the worker as long as it takes.
    /// The clock does not move.
    pub fn until(&self, done: impl Fn() -> bool) {
        loop {
            self.run();
            if done() {
                return;
            }
            match self.jobs.recv_timeout(Duration::from_secs(60)) {
                Ok(job) => job(),
                Err(_) => panic!("the condition never held"),
            }
        }
    }

    /// What `promise` resolves with.
    pub fn wait<T: Clone + 'static>(&self, promise: &Promise<T>) -> T {
        self.settle(promise).unwrap_or_else(|error| panic!("refused: {error:?}"))
    }

    /// Why `promise` rejects.
    pub fn refusal<T: Clone + 'static>(&self, promise: &Promise<T>) -> Error {
        match self.settle(promise) {
            Ok(_) => panic!("expected a refusal"),
            Err(error) => error,
        }
    }

    /// Run until nothing is left for a while: every reply already asked
    /// for has come and been read. For a check that something did not
    /// happen.
    pub fn idle(&self) {
        loop {
            self.run();
            match self.jobs.recv_timeout(Duration::from_millis(150)) {
                Ok(job) => job(),
                Err(_) => return,
            }
        }
    }

    /// Move the clock `ms` on, firing what falls due, then run what that
    /// lets run.
    pub fn advance(&self, ms: f64) {
        self.run();
        rt::advance(ms);
        self.run();
    }

    /// Open `bytes` with `options`.
    pub fn open(
        &self,
        engine: &NativeEngine,
        bytes: Vec<u8>,
        options: Value,
    ) -> Promise<Rc<dyn DocumentHandle>> {
        engine.open(json!({ "$host": HostTable::put(bytes) }), Some(options))
    }
}

impl Drop for Kernel {
    fn drop(&mut self) {
        for worker in self.workers.borrow().iter() {
            worker.shutdown();
        }
    }
}

/// `hello_world.pdf`, upstream's fixture.
pub fn hello_world() -> Vec<u8> {
    test_support::fixture("packages/engine/main/test/fixtures/hello_world.pdf")
}

/// An upstream test fixture by name.
pub fn upstream_fixture(name: &str) -> Vec<u8> {
    test_support::fixture(&format!("packages/engine/main/test/fixtures/{name}"))
}

/// `a` and `b` as `toEqual` compares them: a whole number and the same
/// number as a float are equal.
pub fn same_json(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(a), Value::Number(b)) => a.as_f64() == b.as_f64(),
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| same_json(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len() && a.iter().all(|(k, v)| b.get(k).is_some_and(|w| same_json(v, w)))
        }
        _ => a == b,
    }
}

/// The code of an engine error, or the name of any other.
pub fn code(error: &Error) -> String {
    error.code().map(str::to_owned).unwrap_or_else(|| error.name.clone())
}

/// `details.reason` of an error.
pub fn reason(error: &Error) -> Option<String> {
    error.member("details")?.get("reason")?.as_str().map(str::to_owned)
}

/// `details.outcome` of an error.
pub fn outcome(error: &Error) -> Option<String> {
    error.member("details")?.get("outcome")?.as_str().map(str::to_owned)
}
