use crate::api::RelatedFetchError;
use anyhow::Result;
use futures::{StreamExt, stream};
use std::collections::{HashMap, HashSet};
use std::future::Future;

const MAX_IN_FLIGHT: usize = 4;

pub(super) async fn fetch<'a, T, F>(
    goals: &[&'a str],
    kind: &'static str,
    request: impl Fn(&'a str) -> F,
) -> (HashMap<String, T>, Vec<RelatedFetchError>)
where
    F: Future<Output = Result<T>>,
{
    let mut seen = HashSet::new();
    let ids = goals.iter().copied().filter(|id| seen.insert(*id));
    let mut pending = stream::iter(ids)
        .map(|id| {
            let response = request(id);
            async move { (id, response.await) }
        })
        .buffered(MAX_IN_FLIGHT);
    let mut values = HashMap::new();
    let mut errors = Vec::new();
    while let Some((id, result)) = pending.next().await {
        match result {
            Ok(value) => {
                values.insert(id.to_owned(), value);
            }
            Err(error) => errors.push(RelatedFetchError {
                kind,
                goal_id: id.to_owned(),
                message: error.to_string(),
            }),
        }
    }
    (values, errors)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[tokio::test]
    async fn bounds_parallel_reads_and_keeps_successes_after_failure() {
        let active = &Cell::new(0);
        let peak = &Cell::new(0);
        let calls = &Cell::new(0);
        let (ok, errors) = fetch(
            &["a", "b", "c", "d", "e", "b", "f"],
            "comments",
            |id| async move {
                calls.set(calls.get() + 1);
                active.set(active.get() + 1);
                peak.set(peak.get().max(active.get()));
                tokio::task::yield_now().await;
                active.set(active.get() - 1);
                anyhow::ensure!(id != "b", "unavailable");
                Ok(id)
            },
        )
        .await;
        assert_eq!((calls.get(), peak.get()), (6, 4));
        assert_eq!(ok.len(), 5);
        assert_eq!(ok["f"], "f");
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].goal_id, "b");
    }
}
