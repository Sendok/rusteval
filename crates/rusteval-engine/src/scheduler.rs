use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Clone, Copy)]
pub struct AttemptKey {
    pub case_index: usize,
    pub target_index: usize,
    pub repeat_index: usize,
}

pub fn plan_attempts(cases: usize, targets: usize, repetitions: usize) -> Vec<AttemptKey> {
    let mut attempts = Vec::with_capacity(cases * targets * repetitions);
    for case_index in 0..cases {
        for target_index in 0..targets {
            for repeat_index in 0..repetitions {
                attempts.push(AttemptKey {
                    case_index,
                    target_index,
                    repeat_index,
                });
            }
        }
    }
    attempts
}

pub fn map_bounded<T, R, F>(
    tasks: &[T],
    concurrency: usize,
    cancelled: &AtomicBool,
    execute: F,
) -> Vec<Option<R>>
where
    T: Sync,
    R: Send,
    F: Fn(&T) -> R + Sync,
{
    if tasks.is_empty() {
        return Vec::new();
    }
    let worker_count = concurrency.max(1).min(tasks.len());
    let chunk_size = tasks.len().div_ceil(worker_count);
    let mut output: Vec<Option<R>> = std::iter::repeat_with(|| None).take(tasks.len()).collect();
    std::thread::scope(|scope| {
        let workers = tasks
            .chunks(chunk_size)
            .enumerate()
            .map(|(chunk_index, chunk)| {
                let execute = &execute;
                (
                    chunk_index,
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .map(|task| {
                                if cancelled.load(Ordering::Acquire) {
                                    None
                                } else {
                                    Some(execute(task))
                                }
                            })
                            .collect::<Vec<_>>()
                    }),
                )
            })
            .collect::<Vec<_>>();
        for (chunk_index, worker) in workers {
            let values = worker.join().expect("scheduler worker does not panic");
            for (offset, result) in values.into_iter().enumerate() {
                output[chunk_index * chunk_size + offset] = result;
            }
        }
    });
    output
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    #[test]
    fn bounded_workers_respect_limit_and_keep_task_order() {
        let tasks = 0..200;
        let cancelled = AtomicBool::new(false);
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let result = map_bounded(&tasks.collect::<Vec<_>>(), 4, &cancelled, |task| {
            let current = active.fetch_add(1, Ordering::SeqCst) + 1;
            peak.fetch_max(current, Ordering::SeqCst);
            std::thread::yield_now();
            active.fetch_sub(1, Ordering::SeqCst);
            task * 2
        });
        assert!(peak.load(Ordering::SeqCst) <= 4);
        assert_eq!(
            result.into_iter().flatten().collect::<Vec<_>>(),
            (0..200).map(|n| n * 2).collect::<Vec<_>>()
        );
    }

    #[test]
    fn cancellation_stops_queued_work() {
        let tasks = 0..20;
        let cancelled = AtomicBool::new(true);
        let results = map_bounded(&tasks.collect::<Vec<_>>(), 2, &cancelled, |task| task * 2);
        assert!(results.iter().all(Option::is_none));
    }
}
