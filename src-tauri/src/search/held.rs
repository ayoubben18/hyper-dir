//! One Window's results as its UI holds them after the last patch, and the patches that
//! change them in place: a re-scan's entries, and the drop of what a narrower plan leaves
//! out. No Tauri: tests drive it directly.

use std::collections::{BTreeMap, HashSet};

use super::engine::{NAMES, Plan, Rescanned, TOTAL_HITS, near_best};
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
    /// past `NAMES` are left out, and a `done` status turns `capped` when any was. A name not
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
        scan(source, plan, &AtomicBool::new(false), |ops| {
            held.apply(&ops)
        });
        held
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
        held.apply(&ops);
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
        assert!(matches!(held.status, Status::Done { capped: false }));

        let mut grown = files.clone();
        grown.push(("new.txt", "one more needle"));
        changed(
            &mut held,
            &MemSource::default().with(APP, &grown),
            &plan,
            &["new.txt"],
        );

        assert!(!held.entries.contains_key(&content("new.txt", 0)));
        assert!(matches!(held.status, Status::Done { capped: true }));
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
        held.apply(&ops);

        assert_eq!(copies(&held), [(content("a.rs", 0), vec![APP])]);
    }
}
