//! Running GTK work from tests.
//!
//! GTK initialises once per process and only from one thread; a second
//! `gtk4::init()` on another thread panics with "Attempted to initialize GTK
//! from two different threads". `cargo test` gives every test its own thread,
//! so two GTK tests in the same binary collided as soon as both ran.
//!
//! This starts GTK once on a thread of its own and runs each test's closure
//! there. Widgets are not `Send`, so the widget is created, measured and
//! asserted inside the closure.
//!
//! A failing assertion is caught on the GTK thread and re-raised on the test's
//! own thread: an uncaught panic there would kill the thread that owns GTK, and
//! every later GTK test in the same run would hang waiting for it.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{mpsc, OnceLock};
use std::thread;

type Job = Box<dyn FnOnce() + Send>;
type Finished = Result<(), Box<dyn std::any::Any + Send>>;

/// Runs `work` on the thread that owns GTK, with any panic re-raised here.
pub fn with_gtk(work: impl FnOnce() + Send + 'static) {
    static JOBS: OnceLock<mpsc::Sender<(Job, mpsc::Sender<Finished>)>> = OnceLock::new();
    let jobs = JOBS.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<(Job, mpsc::Sender<Finished>)>();
        thread::spawn(move || {
            gtk4::init().expect("gtk init");
            for (job, done) in rx {
                let result = catch_unwind(AssertUnwindSafe(job));
                let _ = done.send(result);
            }
        });
        tx
    });

    let (done_tx, done_rx) = mpsc::channel();
    jobs.send((Box::new(work), done_tx))
        .expect("the GTK thread is alive");
    match done_rx.recv() {
        Ok(Ok(())) => {}
        // Re-raise the test's own panic, message and all.
        Ok(Err(payload)) => std::panic::resume_unwind(payload),
        Err(_) => panic!("the GTK thread stopped before finishing the work"),
    }
}
