//! One Window's results as its UI holds them after the last patch, and the patches that
//! change them in place: a re-scan's entries, and the drop of what a narrower plan leaves
//! out. No Tauri: tests drive it directly.

use std::collections::{BTreeMap, HashSet};

use super::engine::{NAMES, Plan, Rescanned, TOTAL_HITS};
use super::{Op, SearchEntry, Status};

pub struct Held {
    pub run: u32,
    pub seq: u32,
    pub entries: BTreeMap<String, SearchEntry>,
    pub status: Status,
}

impl Default for Held {
    fn default() -> Self {
        Self {
            run: 0,
            seq: 0,
            entries: BTreeMap::new(),
            status: Status::Idle,
        }
    }
}

impl Held {
    pub fn apply(&mut self, ops: &[Op]) {
        for op in ops {
            match op {
                Op::Upsert { entry } => {
                    self.entries.insert(entry.key().to_owned(), entry.clone());
                }
                Op::Remove { key } => {
                    self.entries.remove(key);
                }
                Op::Status { status } => self.status = status.clone(),
            }
        }
    }

    /// The ops that put `rescanned` in place of the entries it covers, within the run's caps
    /// (past one, the new entries are cut and the status says `capped`). Not applied.
    pub fn replace(&self, rescanned: Rescanned) -> Vec<Op> {
        let fresh: HashSet<&str> = rescanned.entries.iter().map(SearchEntry::key).collect();
        let stale = (self.entries.values())
            .filter(|entry| rescanned.covers(entry) && !fresh.contains(entry.key()))
            .map(|entry| Op::Remove {
                key: entry.key().to_owned(),
            });
        let mut ops: Vec<Op> = stale.collect();
        ops.extend(
            (rescanned.entries.into_iter())
                .filter(|entry| self.changes(entry))
                .map(|entry| Op::Upsert { entry }),
        );
        self.within_caps(ops)
    }

    /// The ops that drop what `plan` no longer searches: entries of a Project it left out,
    /// and the copies (and `unlisted` entries) of a Worktree it left out. `plan` searches the
    /// same query over fewer Worktrees than the run that made these entries.
    pub fn retain(&self, plan: &Plan) -> Vec<Op> {
        let kept = |project: &std::path::Path, worktree: &std::path::Path| {
            (plan.projects.iter()).any(|scoped| {
                scoped.project == project && scoped.worktrees.iter().any(|w| w == worktree)
            })
        };
        let mut ops = Vec::new();
        for entry in self.entries.values() {
            let mut entry = entry.clone();
            let gone = match &mut entry {
                SearchEntry::Name {
                    project, worktrees, ..
                }
                | SearchEntry::Content {
                    project, worktrees, ..
                } => {
                    let before = worktrees.len();
                    worktrees.retain(|worktree| kept(project, worktree));
                    if worktrees.len() == before {
                        continue;
                    }
                    worktrees.is_empty()
                }
                SearchEntry::Unlisted {
                    project, worktree, ..
                } => {
                    if kept(project, worktree) {
                        continue;
                    }
                    true
                }
            };
            ops.push(match gone {
                true => Op::Remove {
                    key: entry.key().to_owned(),
                },
                false => Op::Upsert { entry },
            });
        }
        ops
    }

    /// Whether `entry` differs from the one held under its key: a re-scan of an unchanged
    /// file sends nothing.
    fn changes(&self, entry: &SearchEntry) -> bool {
        self.entries.get(entry.key()) != Some(entry)
    }

    /// `ops` with each upsert cut to what the caps leave: hits past `TOTAL_HITS` and names
    /// past `NAMES` are left out, and a `done` status turns `capped` when any was.
    fn within_caps(&self, ops: Vec<Op>) -> Vec<Op> {
        let hits = |entry: Option<&SearchEntry>| match entry {
            Some(SearchEntry::Content { hits, .. }) => hits.len(),
            _ => 0,
        };
        let is_name = |entry: Option<&SearchEntry>| matches!(entry, Some(SearchEntry::Name { .. }));
        let mut total: usize = self.entries.values().map(|entry| hits(Some(entry))).sum();
        let mut names = self.entries.values().filter(|e| is_name(Some(e))).count();
        let mut capped = false;
        let mut kept = Vec::new();
        for op in ops {
            let key = match &op {
                Op::Upsert { entry } => entry.key(),
                Op::Remove { key } => key.as_str(),
                Op::Status { .. } => {
                    kept.push(op);
                    continue;
                }
            };
            let before = self.entries.get(key);
            total -= hits(before);
            names -= usize::from(is_name(before));
            let Op::Upsert { mut entry } = op else {
                kept.push(op);
                continue;
            };
            match &mut entry {
                SearchEntry::Content { hits, .. } if total + hits.len() > TOTAL_HITS => {
                    capped = true;
                    hits.truncate(TOTAL_HITS - total);
                }
                SearchEntry::Name { .. } if names >= NAMES => {
                    capped = true;
                    if before.is_some() {
                        kept.push(Op::Remove {
                            key: entry.key().to_owned(),
                        });
                    }
                    continue;
                }
                _ => {}
            }
            let empty = matches!(&entry, SearchEntry::Content { hits, .. } if hits.is_empty());
            if empty {
                if before.is_some() {
                    kept.push(Op::Remove {
                        key: entry.key().to_owned(),
                    });
                }
                continue;
            }
            total += hits(Some(&entry));
            names += usize::from(is_name(Some(&entry)));
            kept.push(Op::Upsert { entry });
        }
        if capped && matches!(self.status, Status::Done { capped: false }) {
            kept.push(Op::Status {
                status: Status::Done { capped: true },
            });
        }
        kept
    }
}
