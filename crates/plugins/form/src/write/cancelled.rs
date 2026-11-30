//! `write/cancelled.ts`: a write that stops when its caller cancelled it:
//! checked before the write stages anything, so a call cancelled by then
//! leaves the document as it was.

use epdf_kernel::Error;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::signal::AbortSignal;

use crate::controller::CAPABILITY;

/// `throwIfCancelled(options)`: reject `operation-cancelled` when the call's
/// signal has fired.
pub(crate) fn throw_if_cancelled(signal: Option<&AbortSignal>) -> Result<(), Error> {
    match signal.filter(|s| s.aborted()) {
        Some(signal) => Err(plugin_error(
            code::OPERATION_CANCELLED,
            CAPABILITY,
            "operation cancelled",
            signal.reason().map(|e| e.to_canonical()),
            None,
        )),
        None => Ok(()),
    }
}
