//! The JavaScript promise shapes the plugin chains, each costing the turns
//! its TypeScript does.

use epdf_kernel::Error;
use epdf_kernel::rt::{self, Promise};
use epdf_kernel::signal::AbortSignal;

/// `return promise` from an `async` function: the resolve-thenable job,
/// then the reaction.
pub async fn adopt<T: Clone + 'static>(promise: Promise<T>) -> Result<T, Error> {
    rt::tick().await;
    promise.reaction().await
}

/// `task`, which upstream awaits before the call writes anything. A caller
/// that cancels right after the call is heard at that await; here every step
/// up to the write would run inside the call. So with the caller's `signal`
/// this gives the turn up too. Ask the signal again before writing.
///
/// It costs a call with a signal one more turn than a call without: what the
/// host queued before that turn runs before the write.
pub fn in_later_turn<T: Clone + 'static>(
    signal: Option<&AbortSignal>,
    task: Promise<T>,
) -> Promise<T> {
    if signal.is_none() {
        return task;
    }
    Promise::spawn(async move {
        let value = task.await?;
        rt::host_turn().await;
        Ok(value)
    })
}

/// `void promise.catch(onError)`: `on_error` runs one turn after `promise`
/// rejects.
pub fn catch(promise: Promise<impl Clone + 'static>, on_error: impl FnOnce(Error) + 'static) {
    rt::spawn(async move {
        if let Err(error) = promise.reaction().await {
            on_error(error);
        }
    });
}
