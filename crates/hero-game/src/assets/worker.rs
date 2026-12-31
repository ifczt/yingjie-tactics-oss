//! CPU work only. File lookup (including the thread-local pack), graphics
//! and asset slots stay on the game thread. Media::pump limits outstanding jobs.
use super::BoxFuture;
use std::sync::{mpsc, Arc, Mutex, OnceLock};

type Task = Box<dyn FnOnce() + Send>;

fn workers() -> &'static mpsc::Sender<Task> {
    static QUEUE: OnceLock<mpsc::Sender<Task>> = OnceLock::new();
    QUEUE.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Task>();
        let rx = Arc::new(Mutex::new(rx));
        let count = std::thread::available_parallelism().map_or(2, usize::from);
        for i in 0..count.saturating_sub(1).clamp(1, 3) {
            let inbox = rx.clone();
            std::thread::Builder::new()
                .name(format!("media-{i}"))
                .spawn(move || loop {
                    let task = inbox.lock().unwrap().recv();
                    let Ok(task) = task else { break };
                    // A broken asset must not take a decoder out of service.
                    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(task));
                })
                .expect("media worker");
        }
        tx
    })
}

/// The game polls once per frame. Dropping the job discards its reply, even
/// when the next pack requests an asset under the same name.
pub(super) fn submit<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> BoxFuture<Result<T, String>> {
    let (tx, rx) = mpsc::channel();
    let _ = workers().send(Box::new(move || {
        let _ = tx.send(task());
    }));
    Box::pin(async move { super::receive(rx).await? })
}
