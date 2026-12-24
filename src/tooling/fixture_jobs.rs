//! Bounded concurrency for corpus and diagnostic checks.

/// Returns results in input order so parallel runs report failures consistently.
pub fn run<T: Sync, R: Send>(jobs: &[T], job: impl Fn(&T) -> R + Sync) -> Vec<R> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = std::env::var("CPPBOLT_JOBS")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|&count| count > 0)
        .unwrap_or(4)
        .min(available)
        .min(jobs.len());
    if workers <= 1 {
        return jobs.iter().map(job).collect();
    }

    let next = AtomicUsize::new(0);
    let mut results = std::thread::scope(|scope| {
        let mut workers_results = Vec::with_capacity(workers);
        for _ in 0..workers {
            let (next, job) = (&next, &job);
            workers_results.push(scope.spawn(move || {
                let mut results = Vec::new();
                loop {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let Some(input) = jobs.get(index) else { break };
                    results.push((index, job(input)));
                }
                results
            }));
        }
        let mut results = Vec::with_capacity(jobs.len());
        for worker in workers_results {
            match worker.join() {
                Ok(items) => results.extend(items),
                Err(payload) => std::panic::resume_unwind(payload),
            }
        }
        results
    });
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}
