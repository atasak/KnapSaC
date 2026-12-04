//! Running jobs that depend on each other, up to `--jobs` at once, each in
//! its own thread, for [`build_all`](super::compile::build_all).

use std::collections::{BTreeMap, BTreeSet};
use std::num::NonZeroUsize;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;

/// Runs `job` for every node of `dependencies`, each only after the nodes
/// that it depends on, which `dependencies` gives, are done, and up to
/// `jobs` at once, each in its own thread. When a job fails, no new job
/// starts, and the error of the first failure is returned once the running
/// jobs have ended. Nodes are started in their order when several are
/// ready, so one job at a time runs them in a fixed order.
///
/// A dependency that is not a node of `dependencies` counts as done.
pub(super) fn run_jobs<N, E>(
    dependencies: &BTreeMap<N, BTreeSet<N>>,
    jobs: NonZeroUsize,
    job: impl Fn(&N) -> Result<(), E> + Sync,
) -> Result<(), E>
where
    N: Ord + Sync,
    E: Send,
{
    let mut waiting: BTreeMap<&N, usize> = BTreeMap::new();
    let mut dependents: BTreeMap<&N, Vec<&N>> = BTreeMap::new();
    let mut ready: BTreeSet<&N> = BTreeSet::new();
    for (node, needs) in dependencies {
        let needs: Vec<&N> = needs
            .iter()
            .filter(|need| dependencies.contains_key(*need))
            .collect();
        for &need in &needs {
            dependents.entry(need).or_default().push(node);
        }
        if needs.is_empty() {
            ready.insert(node);
        } else {
            waiting.insert(node, needs.len());
        }
    }
    thread::scope(|scope| {
        let (sender, receiver) = mpsc::channel();
        let mut running = 0;
        let mut failure = None;
        loop {
            while failure.is_none() && running < jobs.get() {
                let Some(node) = ready.pop_first() else {
                    break;
                };
                let sender = sender.clone();
                let job = &job;
                scope.spawn(move || {
                    let result = panic::catch_unwind(AssertUnwindSafe(|| job(node)));
                    // The receiver lives until every job has ended.
                    let _ = sender.send((node, result));
                });
                running += 1;
            }
            if running == 0 {
                break;
            }
            let (node, result) = receiver
                .recv()
                .expect("the loop holds a sender, so the channel stays open");
            running -= 1;
            match result {
                Ok(Ok(())) => {
                    for &dependent in dependents.get(node).into_iter().flatten() {
                        let count = waiting
                            .get_mut(dependent)
                            .expect("a dependent waits for its dependencies");
                        *count -= 1;
                        if *count == 0 {
                            waiting.remove(dependent);
                            ready.insert(dependent);
                        }
                    }
                }
                Ok(Err(error)) => {
                    if failure.is_none() {
                        failure = Some(error);
                    }
                }
                Err(payload) => panic::resume_unwind(payload),
            }
        }
        failure.map_or(Ok(()), Err)
    })
}

/// Locks `mutex`, also after a panic of a job, which [`run_jobs`] passes on.
pub(super) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
