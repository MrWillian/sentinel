//! SIGINT, SIGTERM and SIGHUP only raise a flag (UPD-32): the flow reads it between blocks and
//! steps, finishes the reconciliation, removes the working folder and exits with 130.

use std::sync::atomic::{AtomicBool, Ordering};

static RAISED: AtomicBool = AtomicBool::new(false);

extern "C" fn on_signal(_signal: libc::c_int) {
    // An atomic store is async-signal-safe.
    RAISED.store(true, Ordering::SeqCst);
}

/// Installs the handler (without `SA_RESTART`, so a blocked read returns and sees the flag)
/// and returns the flag. Called by `main`, never by the tests.
pub fn install() -> &'static AtomicBool {
    // SAFETY: `sigaction` with a zeroed struct, an empty mask and a handler that only stores
    // into an atomic.
    unsafe {
        let mut action: libc::sigaction = std::mem::zeroed();
        action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
        libc::sigemptyset(&mut action.sa_mask);
        action.sa_flags = 0;
        for signal in [libc::SIGINT, libc::SIGTERM, libc::SIGHUP] {
            libc::sigaction(signal, &action, std::ptr::null_mut());
        }
    }
    &RAISED
}
