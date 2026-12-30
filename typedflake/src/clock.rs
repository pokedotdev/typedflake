//! Wall-clock access, with a seam for deterministic tests.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

const NANOS_PER_MILLI: u32 = 1_000_000;

/// Milliseconds from `epoch`, itself in Unix milliseconds, to now. If the
/// clock is before `epoch`, the error is how many milliseconds before.
pub(crate) fn millis_since(epoch: u64) -> Result<u64, u64> {
    #[cfg(test)]
    if let Some(millis) = mock::get() {
        return elapsed(Ok(Duration::from_millis(millis)), epoch);
    }

    let since_unix_epoch = SystemTime::now().duration_since(UNIX_EPOCH);
    elapsed(since_unix_epoch.map_err(|error| error.duration()), epoch)
}

/// `now` is the time since the Unix epoch or, as an error, the time until it.
fn elapsed(now: Result<Duration, Duration>, epoch: u64) -> Result<u64, u64> {
    // Saturating keeps a clock beyond `u64` milliseconds failing as timestamp
    // exhaustion instead of wrapping.
    let saturate = |millis: u128| u64::try_from(millis).unwrap_or(u64::MAX);
    match now {
        Ok(after) => {
            let now = saturate(after.as_millis());
            now.checked_sub(epoch).ok_or_else(|| epoch - now)
        }
        // Rounded up, so a clock before the epoch is never "0 ms" before it.
        Err(before) => {
            let before = saturate(before.as_nanos().div_ceil(u128::from(NANOS_PER_MILLI)));
            Err(epoch.saturating_add(before))
        }
    }
}

/// Time left until the wall clock reaches its next millisecond.
pub(crate) fn until_next_milli() -> Duration {
    let into_milli = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since_epoch| {
            since_epoch.subsec_nanos() % NANOS_PER_MILLI
        });
    Duration::from_nanos(u64::from(NANOS_PER_MILLI - into_milli))
}

#[cfg(test)]
pub(crate) mod mock {
    use std::cell::Cell;

    thread_local! {
        static NOW: Cell<Option<u64>> = const { Cell::new(None) };
    }

    pub(crate) fn get() -> Option<u64> {
        NOW.get()
    }

    /// Freezes the clock for the current thread until the guard is dropped.
    pub(crate) fn freeze(unix_millis: u64) -> Frozen {
        NOW.set(Some(unix_millis));
        Frozen
    }

    pub(crate) struct Frozen;

    impl Frozen {
        pub(crate) fn set(&self, unix_millis: u64) {
            NOW.set(Some(unix_millis));
        }
    }

    impl Drop for Frozen {
        fn drop(&mut self) {
            NOW.set(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_covers_both_sides_of_both_epochs() {
        let after = |millis| Ok(Duration::from_millis(millis));

        assert_eq!(elapsed(after(5), 5), Ok(0));
        assert_eq!(elapsed(after(7), 5), Ok(2));
        assert_eq!(elapsed(after(3), 5), Err(2));
        assert_eq!(elapsed(Err(Duration::from_millis(3)), 5), Err(8));
        assert_eq!(elapsed(Err(Duration::from_nanos(1)), 0), Err(1));
        assert_eq!(elapsed(Ok(Duration::MAX), 0), Ok(u64::MAX));
        assert_eq!(elapsed(Err(Duration::MAX), 5), Err(u64::MAX));
    }
}
