//! Does the same job for many things, a few at a time.

use std::sync::Mutex;

/// `most` is how many run at the same time. The results are in the order of `things`.
pub fn at_once<S: Sync, T: Send>(
    most: usize,
    things: &[S],
    job: impl Fn(&S) -> T + Sync,
) -> Vec<T> {
    let next = Mutex::new(things.iter().enumerate());
    let done = Mutex::new(Vec::with_capacity(things.len()));
    std::thread::scope(|scope| {
        for _ in 0..most.min(things.len()) {
            scope.spawn(|| {
                loop {
                    // Its own statement, so that the lock is not held during the job.
                    let taken = next.lock().unwrap().next();
                    let Some((place, thing)) = taken else { break };
                    let result = job(thing);
                    done.lock().unwrap().push((place, result));
                }
            });
        }
    });
    let mut done = done.into_inner().unwrap();
    done.sort_by_key(|(place, _)| *place);
    done.into_iter().map(|(_, result)| result).collect()
}
