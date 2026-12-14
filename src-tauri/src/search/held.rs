//! One Window's results as its UI holds them after the last patch, and the patches that
//! change them: `restart` begins a run with its reset, `commit` folds ops in and numbers the
//! patch that carries them, so patches go out in `seq` order, reset first. `replace` and
//! `retain` work out the ops of a re-scan and of a narrower plan. No Tauri: tests drive it
//! directly.

use std::collections::{BTreeMap, HashSet};

use super::engine::{NAMES, Plan, Rescanned, TOTAL_HITS, near_best};
use super::{Cap, Op, SearchEntry, SearchPatch, SearchResults, Status};
use crate::revision;

pub struct Held {
    run: u32,
    seq: u32,
    entries: BTreeMap<String, SearchEntry>,
    status: Status,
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
    /// Starts the next run: clears the entries and returns the reset patch (`seq` 0) that
    /// says so, with `status`. Its `run` is the one later `is_run` checks name.
    pub fn restart(&mut self, status: Status) -> SearchPatch {
        self.run += 1;
        self.seq = 0;
        self.entries.clear();
        let ops = vec![Op::Status { status }];
        self.apply(&ops);
        self.patch(true, ops)
    }

    /// Folds `ops` into the results and returns the patch that carries them, numbered after
    /// the last one; none when there are no ops. Send it before the lock is released.
    pub fn commit(&mut self, ops: Vec<Op>) -> Option<SearchPatch> {
        if ops.is_empty() {
            return None;
        }
        self.seq += 1;
        self.apply(&ops);
        Some(self.patch(false, ops))
    }

    /// Whether the results still belong to run `number`, as `restart` returned it.
    pub fn is_run(&self, number: u32) -> bool {
        self.run == number
    }

    pub fn run(&self) -> u32 {
        self.run
    }

    pub fn status(&self) -> &Status {
        &self.status
    }

    /// The snapshot a UI builds on: every entry, and the last patch it includes.
    pub fn results(&self) -> SearchResults {
        SearchResults {
            revision: revision::next(),
            run: self.run,
            seq: self.seq,
            entries: self.entries.values().cloned().collect(),
            status: self.status.clone(),
        }
    }

    fn patch(&self, reset: bool, ops: Vec<Op>) -> SearchPatch {
        SearchPatch {
            revision: revision::next(),
            run: self.run,
            seq: self.seq,
            reset,
            ops,
        }
    }

    fn apply(&mut self, ops: &[Op]) {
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
    /// past `NAMES` are left out, and a `done` status names each cap that left any out. A name not
    /// `near_best` the best one left after `ops` is dropped too, new or held, as a scan
    /// leaves it out.
    fn within_caps(&self, ops: Vec<Op>) -> Vec<Op> {
        let score = |entry: &SearchEntry| match entry {
            SearchEntry::Name { score, .. } => *score,
            _ => 0,
        };
        let touched: HashSet<&str> = (ops.iter())
            .filter_map(|op| match op {
                Op::Upsert { entry } => Some(entry.key()),
                Op::Remove { key } => Some(key.as_str()),
                Op::Status { .. } => None,
            })
            .collect();
        let untouched = || (self.entries.values()).filter(|entry| !touched.contains(entry.key()));
        let fresh = ops.iter().filter_map(|op| match op {
            Op::Upsert { entry } => Some(entry),
            _ => None,
        });
        let best = (untouched().chain(fresh)).map(score).max().unwrap_or(0);
        let outranked: Vec<Op> = untouched()
            .filter(|entry| matches!(entry, SearchEntry::Name { score, .. } if !near_best(*score, best)))
            .map(|entry| Op::Remove {
                key: entry.key().to_owned(),
            })
            .collect();
        let ops = outranked.into_iter().chain(ops);
        let hits = |entry: Option<&SearchEntry>| match entry {
            Some(SearchEntry::Content { hits, .. }) => hits.len(),
            _ => 0,
        };
        let is_name = |entry: Option<&SearchEntry>| matches!(entry, Some(SearchEntry::Name { .. }));
        let mut total: usize = self.entries.values().map(|entry| hits(Some(entry))).sum();
        let mut names = self.entries.values().filter(|e| is_name(Some(e))).count();
        let (mut hits_cut, mut names_cut) = (false, false);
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
            let far = matches!(&entry, SearchEntry::Name { score, .. } if !near_best(*score, best));
            if far {
                if before.is_some() {
                    kept.push(Op::Remove {
                        key: entry.key().to_owned(),
                    });
                }
                continue;
            }
            match &mut entry {
                SearchEntry::Content { hits, .. } if total + hits.len() > TOTAL_HITS => {
                    hits_cut = true;
                    hits.truncate(TOTAL_HITS - total);
                }
                SearchEntry::Name { .. } if names >= NAMES => {
                    names_cut = true;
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
        if let Status::Done { capped: before } = &self.status {
            let cut = |cap: &Cap| match cap {
                Cap::Names { .. } => names_cut,
                Cap::Hits { .. } => hits_cut,
            };
            let capped: Vec<Cap> = (Cap::all().into_iter())
                .filter(|cap| before.contains(cap) || cut(cap))
                .collect();
            if capped != *before {
                kept.push(Op::Status {
                    status: Status::Done { capped },
                });
            }
        }
        kept
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;
    use std::sync::atomic::AtomicBool;

    use super::super::Query;
    use super::super::engine::{Plan, Scoped, content_key, listing, rescan, scan};
    use super::super::source::MemSource;
    use super::*;

    const APP: &str = "/code/app";
    const FEAT: &str = "/code/app-feat";

    fn plan(worktrees: &[&str]) -> Plan {
        Plan {
            query: Query {
                text: "needle".into(),
                regex: false,
                match_case: false,
                whole_word: false,
            },
            names_only: false,
            projects: vec![Scoped {
                project: APP.into(),
                worktrees: worktrees.iter().map(PathBuf::from).collect(),
            }],
        }
    }

    fn scanned(source: &MemSource, plan: &Plan) -> Held {
        let mut held = Held::default();
        held.restart(Status::Running { files: 0 });
        scan(source, plan, &AtomicBool::new(false), |ops| {
            held.commit(ops);
        });
        held
    }

    /// The Window's view of the results: the patches applied as the UI applies them.
    fn received(patches: &[SearchPatch]) -> (u32, u32, Vec<String>) {
        let (mut run, mut seq) = (0, 0);
        let mut keys = BTreeMap::new();
        for patch in patches {
            assert!(
                (patch.run, patch.seq) > (run, seq) || patch.reset,
                "patch {}.{} after {run}.{seq}",
                patch.run,
                patch.seq
            );
            assert_eq!(
                patch.reset,
                patch.seq == 0,
                "only a run's first patch resets"
            );
            if patch.reset {
                keys.clear();
            }
            (run, seq) = (patch.run, patch.seq);
            for op in &patch.ops {
                match op {
                    Op::Upsert { entry } => {
                        keys.insert(entry.key().to_owned(), ());
                    }
                    Op::Remove { key } => {
                        keys.remove(key);
                    }
                    Op::Status { .. } => {}
                }
            }
        }
        (run, seq, keys.into_keys().collect())
    }

    /// What a Window sees after the live re-scan of `changed` paths in every planned Worktree.
    fn changed(held: &mut Held, source: &MemSource, plan: &Plan, changed: &[&str]) {
        let scoped = &plan.projects[0];
        let listings = (scoped.worktrees.iter())
            .map(|worktree| (worktree.clone(), listing(source, worktree)))
            .collect();
        let changed = changed.iter().map(PathBuf::from).collect();
        let rescanned = rescan(
            source,
            plan,
            scoped,
            &listings,
            scoped.worktrees.clone(),
            changed,
        )
        .unwrap();
        let ops = held.replace(rescanned);
        held.commit(ops);
    }

    /// Each entry's key with the Worktrees it stands for.
    fn copies(held: &Held) -> Vec<(String, Vec<&str>)> {
        (held.entries.values())
            .map(|entry| {
                let worktrees = match entry {
                    SearchEntry::Name { worktrees, .. }
                    | SearchEntry::Content { worktrees, .. } => {
                        worktrees.iter().map(|w| w.to_str().unwrap()).collect()
                    }
                    SearchEntry::Unlisted { worktree, .. } => vec![worktree.to_str().unwrap()],
                };
                (entry.key().to_owned(), worktrees)
            })
            .collect()
    }

    /// The held names' paths, in key order.
    fn name_paths(held: &Held) -> Vec<&str> {
        (held.entries.values())
            .filter_map(|entry| match entry {
                SearchEntry::Name { path, .. } => path.to_str(),
                _ => None,
            })
            .collect()
    }

    fn content(path: &str, n: usize) -> String {
        content_key(APP.as_ref(), path.as_ref(), n)
    }

    #[test]
    fn a_live_change_splits_an_identical_group_drops_a_deleted_file_and_adds_a_new_one() {
        let mut source = MemSource::default()
            .with(APP, &[("a.rs", "needle"), ("gone.rs", "needle")])
            .with(FEAT, &[("a.rs", "needle")]);
        let plan = plan(&[APP, FEAT]);
        let mut held = scanned(&source, &plan);
        assert_eq!(
            copies(&held),
            [
                (content("a.rs", 0), vec![APP, FEAT]),
                (content("gone.rs", 0), vec![APP]),
            ]
        );

        source = MemSource::default()
            .with(APP, &[("a.rs", "needle"), ("new.txt", "a needle")])
            .with(FEAT, &[("a.rs", "needle, edited")]);
        changed(&mut held, &source, &plan, &["a.rs", "gone.rs", "new.txt"]);

        assert_eq!(
            copies(&held),
            [
                (content("a.rs", 0), vec![APP]),
                (content("a.rs", 1), vec![FEAT]),
                (content("new.txt", 0), vec![APP]),
            ]
        );
    }

    #[test]
    fn a_live_file_past_the_total_hit_cap_is_left_out_and_the_run_says_capped() {
        let full = "needle\n".repeat(1000);
        let paths: Vec<String> = (0..TOTAL_HITS / 1000).map(|n| format!("{n}.txt")).collect();
        let files: Vec<(&str, &str)> = (paths.iter())
            .map(|p| (p.as_str(), full.as_str()))
            .collect();
        let plan = plan(&[APP]);
        let mut held = scanned(&MemSource::default().with(APP, &files), &plan);
        assert_eq!(held.status, Status::Done { capped: vec![] });

        let mut grown = files.clone();
        grown.push(("new.txt", "one more needle"));
        changed(
            &mut held,
            &MemSource::default().with(APP, &grown),
            &plan,
            &["new.txt"],
        );

        assert!(!held.entries.contains_key(&content("new.txt", 0)));
        assert_eq!(
            held.status,
            Status::Done {
                capped: vec![Cap::Hits {
                    limit: TOTAL_HITS as u32
                }]
            }
        );
    }

    #[test]
    fn a_live_name_far_below_the_best_is_left_out_as_a_scan_leaves_it_out() {
        let names = Plan {
            query: Query {
                text: "apiroutes".into(),
                ..plan(&[]).query
            },
            names_only: true,
            ..plan(&[APP])
        };
        let mut files = vec![("src/apiRoutes.ts", "")];
        let mut held = scanned(&MemSource::default().with(APP, &files), &names);
        files.push(("src/app/api/routes.ts", ""));
        files.push(("src/app/(marketing)/pricing/routes-and-utils/index.tsx", ""));
        changed(
            &mut held,
            &MemSource::default().with(APP, &files),
            &names,
            &["src/app"],
        );

        assert_eq!(
            name_paths(&held),
            ["src/apiRoutes.ts", "src/app/api/routes.ts"]
        );
    }

    #[test]
    fn a_held_name_far_below_a_better_live_name_is_removed() {
        let names = Plan {
            query: Query {
                text: "apiroutes".into(),
                ..plan(&[]).query
            },
            names_only: true,
            ..plan(&[APP])
        };
        let mut files = vec![
            ("src/app/api/routes.ts", ""),
            ("src/app/(marketing)/pricing/routes-and-utils/index.tsx", ""),
        ];
        let mut held = scanned(&MemSource::default().with(APP, &files), &names);
        assert_eq!(name_paths(&held).len(), 2);

        files.push(("src/apiRoutes.ts", ""));
        changed(
            &mut held,
            &MemSource::default().with(APP, &files),
            &names,
            &["src/apiRoutes.ts"],
        );

        assert_eq!(
            name_paths(&held),
            ["src/apiRoutes.ts", "src/app/api/routes.ts"]
        );
    }

    #[test]
    fn hiding_a_worktree_drops_its_copies_in_place() {
        let source = MemSource::default()
            .with(APP, &[("a.rs", "needle")])
            .with(FEAT, &[("a.rs", "needle"), ("feat.rs", "needle")]);
        let wide = plan(&[APP, FEAT]);
        let mut held = scanned(&source, &wide);
        let narrow = plan(&[APP]);
        assert!(narrow.narrows(&wide));

        let ops = held.retain(&narrow);
        held.commit(ops);

        assert_eq!(copies(&held), [(content("a.rs", 0), vec![APP])]);
    }

    #[test]
    fn patches_go_out_in_seq_order_reset_first_and_the_snapshot_names_the_last() {
        let source = MemSource::default().with(APP, &[("a.rs", "needle"), ("b.rs", "needle")]);
        let plan = plan(&[APP]);
        let mut held = Held::default();
        let mut patches = vec![held.restart(Status::Running { files: 0 })];
        scan(&source, &plan, &AtomicBool::new(false), |ops| {
            patches.extend(held.commit(ops));
        });
        patches.extend(held.commit(vec![Op::Remove {
            key: content("b.rs", 0),
        }]));

        let (run, seq, keys) = received(&patches);
        let snapshot = held.results();
        assert_eq!((snapshot.run, snapshot.seq), (run, seq));
        let held_keys: Vec<&str> = snapshot.entries.iter().map(SearchEntry::key).collect();
        assert_eq!(keys, held_keys);
        assert_eq!(keys, [content("a.rs", 0)]);
    }

    #[test]
    fn a_restart_clears_the_results_and_starts_a_newer_run() {
        let plan = plan(&[APP]);
        let mut held = scanned(
            &MemSource::default().with(APP, &[("a.rs", "needle")]),
            &plan,
        );
        let before = held.run();

        let reset = held.restart(Status::Idle);

        assert!((reset.run, reset.seq, reset.reset) == (before + 1, 0, true));
        assert!(held.is_run(reset.run) && !held.is_run(before));
        assert!(held.results().entries.is_empty());
        assert_eq!(held.status(), &Status::Idle);
    }

    #[test]
    fn no_ops_make_no_patch_and_keep_the_seq() {
        let mut held = Held::default();
        let reset = held.restart(Status::Idle);

        assert!(held.commit(Vec::new()).is_none());
        assert_eq!(held.results().seq, reset.seq);
    }

    #[test]
    fn a_live_cap_adds_to_the_caps_a_done_status_names() {
        let names = Cap::Names {
            limit: NAMES as u32,
        };
        let mut held = Held::default();
        held.restart(Status::Running { files: 0 });
        held.commit(vec![Op::Status {
            status: Status::Done {
                capped: vec![names.clone()],
            },
        }]);
        let full = SearchEntry::Content {
            key: content("full.txt", 0),
            project: APP.into(),
            path: "full.txt".into(),
            worktrees: vec![APP.into()],
            hits: vec![
                crate::search::Hit {
                    line: 1,
                    text: "needle".into(),
                    ranges: Vec::new(),
                };
                TOTAL_HITS + 1
            ],
        };

        let ops = held.within_caps(vec![Op::Upsert { entry: full }]);
        held.commit(ops);

        let hits = Cap::Hits {
            limit: TOTAL_HITS as u32,
        };
        assert_eq!(
            held.status,
            Status::Done {
                capped: vec![names, hits]
            }
        );
    }
}
