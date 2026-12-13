use std::{
    collections::{HashMap, VecDeque},
    path::{Path, PathBuf},
};

use super::GitStatus;

/// Most Worktrees computing at once.
const RUNS: usize = 4;

/// Which Worktrees compute when, and their last statuses. Pure bookkeeping: the caller runs
/// what `start` hands out and reports each result to `finish`.
#[derive(Default)]
pub struct Schedule {
    /// Worktree → its Project, for every Worktree of a present Project.
    known: HashMap<PathBuf, PathBuf>,
    cache: HashMap<PathBuf, GitStatus>,
    /// Worktrees waiting for a run, in request order, each at most once.
    waiting: VecDeque<PathBuf>,
    /// Worktrees computing now → whether a change arrived meanwhile.
    running: HashMap<PathBuf, bool>,
}

impl Schedule {
    pub fn cached(&self) -> Vec<GitStatus> {
        self.cache.values().cloned().collect()
    }

    pub fn known(&self) -> Vec<PathBuf> {
        self.known.keys().cloned().collect()
    }

    /// Replaces the known Worktrees (Worktree → Project). Those that left lose their status
    /// and any waiting run; returns those that are new.
    pub fn reconcile(&mut self, known: HashMap<PathBuf, PathBuf>) -> Vec<PathBuf> {
        let new = (known.keys())
            .filter(|worktree| !self.known.contains_key(*worktree))
            .cloned()
            .collect();
        self.known = known;
        self.cache
            .retain(|worktree, _| self.known.contains_key(worktree));
        self.waiting
            .retain(|worktree| self.known.contains_key(worktree));
        new
    }

    /// Asks for one more run of `worktree`. One already waiting absorbs it; one computing
    /// runs exactly once more after it finishes. An unknown Worktree is ignored.
    pub fn request(&mut self, worktree: PathBuf) {
        if !self.known.contains_key(&worktree) {
            return;
        }
        if let Some(again) = self.running.get_mut(&worktree) {
            *again = true;
        } else if !self.waiting.contains(&worktree) {
            self.waiting.push_back(worktree);
        }
    }

    /// The (Project, Worktree) runs to start now, keeping at most `RUNS` in flight.
    pub fn start(&mut self) -> Vec<(PathBuf, PathBuf)> {
        let mut started = Vec::new();
        while self.running.len() < RUNS {
            let Some(worktree) = self.waiting.pop_front() else {
                break;
            };
            let Some(project) = self.known.get(&worktree) else {
                continue;
            };
            started.push((project.clone(), worktree.clone()));
            self.running.insert(worktree, false);
        }
        started
    }

    /// Ends the run of `worktree`. A status computed for a Worktree still known is cached
    /// and returned, to be sent; a failed run keeps the last status. Queues the rerun a
    /// change during the run asked for.
    pub fn finish(&mut self, worktree: &Path, computed: Option<GitStatus>) -> Option<GitStatus> {
        let again = self.running.remove(worktree).unwrap_or(false);
        if !self.known.contains_key(worktree) {
            return None;
        }
        if again {
            self.waiting.push_back(worktree.to_owned());
        }
        let status = computed?;
        self.cache.insert(worktree.to_owned(), status.clone());
        Some(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROJECT: &str = "/code/app";

    fn worktree(n: usize) -> PathBuf {
        PathBuf::from(format!("/code/app-{n}"))
    }

    fn known(worktrees: impl IntoIterator<Item = PathBuf>) -> HashMap<PathBuf, PathBuf> {
        (worktrees.into_iter())
            .map(|worktree| (worktree, PathBuf::from(PROJECT)))
            .collect()
    }

    fn status_of(worktree: &Path) -> GitStatus {
        serde_json::from_value(serde_json::json!({
            "project": PROJECT,
            "worktree": worktree,
            "revision": 1,
            "checked": 0.0,
            "status": {
                "head": { "kind": "branch", "name": "main" },
                "upstream": null,
                "changes": [],
                "total": 0,
            },
            "operation": null,
            "commits": [],
        }))
        .unwrap()
    }

    fn started(schedule: &mut Schedule) -> Vec<PathBuf> {
        (schedule.start().into_iter())
            .map(|(_, worktree)| worktree)
            .collect()
    }

    #[test]
    fn at_most_four_worktrees_compute_at_once_and_the_next_starts_when_one_finishes() {
        let mut schedule = Schedule::default();
        let new = schedule.reconcile(known((0..6).map(worktree)));
        assert_eq!(new.len(), 6);
        for n in 0..6 {
            schedule.request(worktree(n));
        }

        assert_eq!(
            started(&mut schedule),
            (0..4).map(worktree).collect::<Vec<_>>()
        );
        assert!(started(&mut schedule).is_empty());

        schedule.finish(&worktree(0), Some(status_of(&worktree(0))));
        assert_eq!(started(&mut schedule), [worktree(4)]);
    }

    #[test]
    fn changes_during_a_run_queue_exactly_one_rerun() {
        let mut schedule = Schedule::default();
        schedule.reconcile(known([worktree(0)]));
        schedule.request(worktree(0));
        assert_eq!(started(&mut schedule), [worktree(0)]);

        for _ in 0..5 {
            schedule.request(worktree(0));
        }
        assert!(
            started(&mut schedule).is_empty(),
            "two runs of one Worktree"
        );

        let sent = schedule.finish(&worktree(0), Some(status_of(&worktree(0))));
        assert!(sent.is_some());
        assert_eq!(started(&mut schedule), [worktree(0)]);
        schedule.finish(&worktree(0), Some(status_of(&worktree(0))));
        assert!(started(&mut schedule).is_empty(), "more than one rerun");
    }

    #[test]
    fn a_worktree_that_left_the_registry_loses_its_status_and_is_not_rerun() {
        let mut schedule = Schedule::default();
        schedule.reconcile(known([worktree(0), worktree(1)]));
        schedule.request(worktree(0));
        schedule.request(worktree(1));
        started(&mut schedule);
        schedule.finish(&worktree(1), Some(status_of(&worktree(1))));
        schedule.request(worktree(0));

        schedule.reconcile(known([worktree(0)]));
        schedule.reconcile(known([]));

        let sent = schedule.finish(&worktree(0), Some(status_of(&worktree(0))));
        assert!(sent.is_none());
        assert!(schedule.cached().is_empty());
        assert!(started(&mut schedule).is_empty());
        schedule.request(worktree(0));
        assert!(started(&mut schedule).is_empty());
    }
}
