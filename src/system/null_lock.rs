/// Since this OS is single threaded, to satisfy Rust's requirements
/// around static variables and threads as well as imports from
/// other crates we implement a RawNullLock and NullLock that do
/// nothing when locked or unlocked, thus removing any issues around
/// reentrancy as well as runtime costs when compared to normal locks.
use embassy_sync::blocking_mutex::raw;
use lock_api::{GuardSend, Mutex};

pub struct RawNullLock;
unsafe impl Sync for RawNullLock {}

unsafe impl raw::RawMutex for RawNullLock {
    const INIT: Self = RawNullLock;

    fn lock<R>(&self, f: impl FnOnce() -> R) -> R {
        f()
    }
}

unsafe impl lock_api::RawMutex for RawNullLock {
    const INIT: Self = RawNullLock;

    type GuardMarker = GuardSend;

    fn lock(&self) {}

    fn try_lock(&self) -> bool {
        true
    }

    unsafe fn unlock(&self) {}
}

pub type NullLock<T> = Mutex<RawNullLock, T>;
