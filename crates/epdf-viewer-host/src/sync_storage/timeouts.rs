//! The three deadlines of a storage-backed document
//! (`packages/engine/main/src/storage/storageTimeouts.ts`).

use epdf_kernel::Error;

/// `storageTimeoutMs`'s default: 30 seconds for each storage call.
pub const STORAGE_TIMEOUT_MS: f64 = 30_000.0;
/// `workerTimeoutMs`'s default: 120 seconds for each worker write, unlock
/// check, restore or recovery copy.
pub const WORKER_TIMEOUT_MS: f64 = 120_000.0;
/// `retryDecisionTimeoutMs`'s default: 5 minutes to start a retry after
/// `onFailure`.
pub const RETRY_DECISION_TIMEOUT_MS: f64 = 300_000.0;

/// Each operation, worker reply and user decision gets its own deadline, in
/// milliseconds (`storageTimeouts`). The fields are JavaScript numbers, so a
/// storage can name one the binding refuses.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StorageTimeouts {
    /// `storageTimeoutMs`: each storage call, each retry included.
    pub storage_timeout_ms: f64,
    /// `workerTimeoutMs`: each worker write, unlock check, restore or
    /// recovery copy.
    pub worker_timeout_ms: f64,
    /// `retryDecisionTimeoutMs`: how long a failed write waits for
    /// `retry()` after `onFailure`.
    pub retry_decision_timeout_ms: f64,
}

impl Default for StorageTimeouts {
    fn default() -> Self {
        StorageTimeouts {
            storage_timeout_ms: STORAGE_TIMEOUT_MS,
            worker_timeout_ms: WORKER_TIMEOUT_MS,
            retry_decision_timeout_ms: RETRY_DECISION_TIMEOUT_MS,
        }
    }
}

/// `timeouts` checked as `storageTimeouts` checks them: each a whole number
/// from 1 to 2,147,483,647, the longest delay a timer takes. Anything else
/// is `InvalidArg` "sync: invalid recovery timeout".
pub fn storage_timeouts(timeouts: StorageTimeouts) -> Result<StorageTimeouts, Error> {
    for ms in [
        timeouts.storage_timeout_ms,
        timeouts.worker_timeout_ms,
        timeouts.retry_decision_timeout_ms,
    ] {
        // `Number.isSafeInteger(ms) && 1 <= ms <= 2_147_483_647`.
        if !ms.is_finite() || ms.fract() != 0.0 || !(1.0..=2_147_483_647.0).contains(&ms) {
            return Err(Error::engine("InvalidArg", "sync: invalid recovery timeout"));
        }
    }
    Ok(timeouts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_upstreams() {
        let defaults = storage_timeouts(StorageTimeouts::default()).unwrap();
        assert_eq!(defaults.storage_timeout_ms, 30_000.0);
        assert_eq!(defaults.worker_timeout_ms, 120_000.0);
        assert_eq!(defaults.retry_decision_timeout_ms, 300_000.0);
    }

    #[test]
    fn each_deadline_is_a_whole_number_of_milliseconds_a_timer_takes() {
        for bad in [0.0, -1.0, 0.1, f64::INFINITY, f64::NAN, 2_147_483_648.0] {
            for field in 0..3 {
                let mut timeouts = StorageTimeouts::default();
                match field {
                    0 => timeouts.storage_timeout_ms = bad,
                    1 => timeouts.worker_timeout_ms = bad,
                    _ => timeouts.retry_decision_timeout_ms = bad,
                }
                let error = storage_timeouts(timeouts).unwrap_err();
                assert_eq!(error.code(), Some("InvalidArg"));
                assert_eq!(error.message, "sync: invalid recovery timeout");
            }
        }
        let edge = StorageTimeouts {
            storage_timeout_ms: 1.0,
            worker_timeout_ms: 2_147_483_647.0,
            retry_decision_timeout_ms: 150.0,
        };
        assert_eq!(storage_timeouts(edge).unwrap(), edge);
    }
}
