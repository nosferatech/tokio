//! A task spawned from outside the runtime while a worker
//! that is not searching goes to park must not stay queued while that worker sleeps.
//!
//! Task `blocker` holds its worker until task `unblocker` has run (it blocks the thread, like a task that never
//! yields). If the other worker parks without seeing `unblocker`, nobody runs it and the model deadlocks.
use crate::runtime::tests::loom_oneshot as oneshot;
use crate::runtime::{self, Runtime};

#[test]
fn a_task_spawned_while_a_worker_parks_is_run() {
    loom::model(|| {
        let pool = mk_pool(2);
        let (go_tx, go_rx) = oneshot::channel::<()>();
        let (done_tx, done_rx) = oneshot::channel::<()>();

        // A first task, so that one worker runs and wakes the other as it stops searching.
        pool.spawn(async {});
        pool.spawn(async move {
            go_rx.recv();
            done_tx.send(());
        });
        pool.spawn(async move {
            go_tx.send(());
        });

        done_rx.recv();
    });
}

/// The same lost wakeup for a task pushed into a worker's own run queue: inside the runtime, `blocker` spawns
/// `unblocker` (into the LIFO slot, no notify), then a dummy task (which moves `unblocker` into the run queue, with a
/// notify), then holds its worker until `unblocker` has run. Only another worker can take `unblocker`, by stealing it.
#[test]
fn a_task_pushed_into_the_run_queue_while_a_worker_parks_is_run() {
    loom::model(|| {
        let pool = mk_pool(2);
        let (go_tx, go_rx) = oneshot::channel::<()>();
        let (done_tx, done_rx) = oneshot::channel::<()>();

        pool.spawn(async move {
            crate::spawn(async move {
                go_tx.send(());
            });
            crate::spawn(async {});
            go_rx.recv();
            done_tx.send(());
        });

        done_rx.recv();
    });
}

fn mk_pool(num_threads: usize) -> Runtime {
    runtime::Builder::new_multi_thread()
        .worker_threads(num_threads)
        .event_interval(2)
        .build()
        .unwrap()
}
