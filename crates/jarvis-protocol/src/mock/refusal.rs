//! The failure switch the mock stores share: a store that refuses every call
//! once its test turns it on.

use parking_lot::Mutex;

use crate::traits::StoreError;

/// Whether a mock store refuses its calls, and the error it gives then.
#[derive(Debug, Default)]
pub(crate) struct Refusal(Mutex<bool>);

impl Refusal {
    /// Makes every call fail, or answers them again.
    pub(crate) fn set(&self, fail: bool) {
        *self.0.lock() = fail;
    }

    /// `Ok` until the test turns the failure on, then `error("the mock
    /// refuses")`.
    pub(crate) fn check(&self, error: fn(String) -> StoreError) -> Result<(), StoreError> {
        if *self.0.lock() {
            Err(error("the mock refuses".to_owned()))
        } else {
            Ok(())
        }
    }
}
