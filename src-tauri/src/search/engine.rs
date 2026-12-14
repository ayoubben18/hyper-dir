//! One scan: list the planned Worktrees, match names, then search contents on a few threads,
//! sending what it finds in ~50 ms batches. No Tauri: tests drive it with `MemSource`.

use grep_regex::RegexMatcher;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed},
        mpsc::{self, RecvTimeoutError},
    },
    thread,
    time::{Duration, Instant},
};
use xxhash_rust::xxh3::xxh3_128;

use super::matcher::{self, Names};
use super::source::Source;
use super::{Cap, Hit, Op, Query, SearchEntry, Status};

/// Most hits a run shows, and most name results.
pub const TOTAL_HITS: usize = 20_000;
pub const NAMES: usize = 500;

/// Whether a name scoring `score` is close enough to the run's `best` to show: at least 45%
/// of it. Fuzzy matching finds letters scattered anywhere in a path. Measured on a real
/// Registry, "apiroutes" scored 468 for a file named `apiRoutes`, 230 for `api/routes.ts`
/// (no file name bonus) and a long tail near 150 for paths that merely hold the letters;
/// a plain half would drop `api/routes.ts`.
pub fn near_best(score: u32, best: u32) -> bool {
    u64::from(score) * 20 >= u64::from(best) * 9
}
const BATCH: Duration = Duration::from_millis(50);
const WORKERS: usize = 8;

/// What one run searches.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub query: Query,
    pub names_only: bool,
    /// In rail order, each with its shown Worktrees, Main worktree first.
    pub projects: Vec<Scoped>,
}

impl Plan {
    /// Whether this plan searches the same query as `wider` over some of its Worktrees only.
    pub fn narrows(&self, wider: &Plan) -> bool {
        self.query == wider.query
            && self.names_only == wider.names_only
            && (self.projects.iter()).all(|scoped| {
                (wider.projects.iter()).any(|wide| {
                    wide.project == scoped.project
                        && (scoped.worktrees.iter()).all(|w| wide.worktrees.contains(w))
                })
            })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Scoped {
    pub project: PathBuf,
    pub worktrees: Vec<PathBuf>,
}

/// One relative path of one Project, with its copy in each Worktree that lists it, in the
/// plan's Worktree order: the unit a scan and a re-scan search.
pub struct Unit<F> {
    pub project: PathBuf,
    pub path: PathBuf,
    pub copies: Vec<WorktreeCopy<F>>,
}

pub struct WorktreeCopy<F> {
    pub worktree: PathBuf,
    pub file: F,
}

/// Runs `plan` until done or `cancel` is set, calling `emit` with each batch of ops, the
/// last ending in `done` (never after a cancel). A bad pattern emits only `invalidQuery`.
pub fn scan<S: Source>(
    source: &S,
    plan: &Plan,
    cancel: &AtomicBool,
    mut emit: impl FnMut(Vec<Op>),
) {
    let contents = match plan.names_only {
        true => None,
        false => match matcher::content(&plan.query) {
            Ok(matcher) => Some(matcher),
            Err(message) => {
                return emit(vec![Op::Status {
                    status: Status::InvalidQuery { message },
                }]);
            }
        },
    };
    let (units, mut ops) = list(source, plan);
    if cancel.load(Relaxed) {
        return;
    }
    let mut capped: Vec<Cap> = names(&plan.query.text, &units, &mut ops)
        .into_iter()
        .collect();
    if let Some(matcher) = contents {
        capped.extend(search(
            source, &units, &matcher, cancel, &mut ops, &mut emit,
        ));
    }
    if !cancel.load(Relaxed) {
        ops.push(Op::Status {
            status: Status::Done { capped },
        });
        emit(ops);
    }
}

/// Lists every planned Worktree at once and gathers the copies of each path. A Worktree that
/// cannot be listed becomes an `unlisted` entry.
fn list<S: Source>(source: &S, plan: &Plan) -> (Vec<Unit<S::File>>, Vec<Op>) {
    let listings = thread::scope(|scope| {
        let listing = (plan.projects.iter().enumerate())
            .flat_map(|(order, scoped)| scoped.worktrees.iter().map(move |w| (order, scoped, w)))
            .map(|(order, scoped, worktree)| {
                (
                    order,
                    scoped,
                    worktree,
                    scope.spawn(|| source.list(worktree)),
                )
            })
            .collect::<Vec<_>>();
        (listing.into_iter())
            .map(|(order, scoped, worktree, listed)| {
                let listed = listed
                    .join()
                    .unwrap_or_else(|_| Err("listing failed".into()));
                (order, scoped, worktree, listed)
            })
            .collect::<Vec<_>>()
    });
    let mut ops = Vec::new();
    let mut units: BTreeMap<(usize, PathBuf), Unit<S::File>> = BTreeMap::new();
    for (order, scoped, worktree, listed) in listings {
        let files = match listed {
            Ok(files) => files,
            Err(message) => {
                let entry = SearchEntry::Unlisted {
                    key: unlisted_key(worktree),
                    project: scoped.project.clone(),
                    worktree: worktree.clone(),
                    message,
                };
                ops.push(Op::Upsert { entry });
                continue;
            }
        };
        for listed in files {
            let unit = units
                .entry((order, listed.path.clone()))
                .or_insert_with(|| Unit {
                    project: scoped.project.clone(),
                    path: listed.path,
                    copies: Vec::new(),
                });
            unit.copies.push(WorktreeCopy {
                worktree: worktree.clone(),
                file: listed.file,
            });
        }
    }
    (units.into_values().collect(), ops)
}

/// Adds the best `NAMES` name results across every Project, leaving out those not
/// `near_best`; the names cap when more matched.
fn names<F>(query: &str, units: &[Unit<F>], ops: &mut Vec<Op>) -> Option<Cap> {
    let mut names = Names::new(query);
    let mut found: Vec<(u32, SearchEntry)> = (units.iter())
        .filter_map(|unit| name_entry(&mut names, unit))
        .collect();
    // Stable: equal scores keep rail and path order.
    found.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let best = found.first().map_or(0, |(score, _)| *score);
    found.retain(|(score, _)| near_best(*score, best));
    let capped = found.len() > NAMES;
    found.truncate(NAMES);
    ops.extend(found.into_iter().map(|(_, entry)| Op::Upsert { entry }));
    capped.then(Cap::names)
}

/// The unit's name entry and its score, when its path matches.
fn name_entry<F>(names: &mut Names, unit: &Unit<F>) -> Option<(u32, SearchEntry)> {
    let found = names.find(&unit.path.to_string_lossy())?;
    let entry = SearchEntry::Name {
        key: name_key(&unit.project, &unit.path),
        project: unit.project.clone(),
        path: unit.path.clone(),
        worktrees: (unit.copies.iter())
            .map(|copy| copy.worktree.clone())
            .collect(),
        positions: found.positions,
        score: found.score,
    };
    Some((found.score, entry))
}

struct Searched {
    files: u32,
    entries: Vec<SearchEntry>,
}

/// Searches every unit's contents on up to `WORKERS` threads, emitting a batch every
/// `BATCH`; the hits cap when it cut results.
fn search<S: Source>(
    source: &S,
    units: &[Unit<S::File>],
    matcher: &RegexMatcher,
    cancel: &AtomicBool,
    ops: &mut Vec<Op>,
    emit: &mut impl FnMut(Vec<Op>),
) -> Option<Cap> {
    let next = &AtomicUsize::new(0);
    let total = &AtomicUsize::new(0);
    let capped = &AtomicBool::new(false);
    let workers = thread::available_parallelism().map_or(4, |n| n.get().min(WORKERS));
    let (send, receive) = mpsc::channel::<Searched>();
    thread::scope(|scope| {
        for _ in 0..workers {
            let send = send.clone();
            scope.spawn(move || {
                while !cancel.load(Relaxed) && !capped.load(Relaxed) {
                    let Some(unit) = units.get(next.fetch_add(1, Relaxed)) else {
                        break;
                    };
                    let entries = (search_unit(source, unit, matcher).into_iter())
                        .filter_map(|entry| within_cap(entry, total, capped))
                        .collect();
                    let searched = Searched {
                        files: unit.copies.len() as u32,
                        entries,
                    };
                    if send.send(searched).is_err() {
                        break;
                    }
                }
            });
        }
        drop(send);
        let mut files = 0;
        let mut due = Instant::now() + BATCH;
        loop {
            match receive.recv_timeout(due.saturating_duration_since(Instant::now())) {
                Ok(searched) => {
                    files += searched.files;
                    let entries = searched.entries.into_iter();
                    ops.extend(entries.map(|entry| Op::Upsert { entry }));
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            if cancel.load(Relaxed) {
                break;
            }
            if Instant::now() >= due {
                ops.push(Op::Status {
                    status: Status::Running { files },
                });
                emit(std::mem::take(ops));
                due = Instant::now() + BATCH;
            }
        }
    });
    capped.load(Relaxed).then(Cap::hits)
}

/// The copies of one path, grouped by identical bytes, each group with hits one entry.
pub fn search_unit<S: Source>(
    source: &S,
    unit: &Unit<S::File>,
    matcher: &RegexMatcher,
) -> Vec<SearchEntry> {
    struct Group {
        hash: u128,
        worktrees: Vec<PathBuf>,
        hits: Vec<Hit>,
    }
    let mut groups: Vec<Group> = Vec::new();
    for copy in &unit.copies {
        let mut bytes = Vec::new();
        let read = source
            .open(&copy.file)
            .map(|mut file| file.read_to_end(&mut bytes));
        if !matches!(read, Some(Ok(_))) {
            continue;
        }
        // The whole file, even past the hit cap: copies group only when every byte matches.
        let hash = xxh3_128(&bytes);
        match groups.iter_mut().find(|group| group.hash == hash) {
            Some(group) => group.worktrees.push(copy.worktree.clone()),
            None => groups.push(Group {
                hash,
                worktrees: vec![copy.worktree.clone()],
                hits: matcher::search(matcher, &bytes).unwrap_or_default(),
            }),
        }
    }
    (groups.into_iter())
        .filter(|group| !group.hits.is_empty())
        .enumerate()
        .map(|(n, group)| SearchEntry::Content {
            key: content_key(&unit.project, &unit.path, n),
            project: unit.project.clone(),
            path: unit.path.clone(),
            worktrees: group.worktrees,
            hits: group.hits,
        })
        .collect()
}

/// The entry with its hits cut to what is left of `TOTAL_HITS`; `None` once none is left.
fn within_cap(
    mut entry: SearchEntry,
    total: &AtomicUsize,
    capped: &AtomicBool,
) -> Option<SearchEntry> {
    let SearchEntry::Content { hits, .. } = &mut entry else {
        return Some(entry);
    };
    let before = total.fetch_add(hits.len(), Relaxed);
    let left = TOTAL_HITS.saturating_sub(before);
    if left < hits.len() {
        capped.store(true, Relaxed);
        hits.truncate(left);
    }
    (!hits.is_empty()).then_some(entry)
}

/// A Worktree's files by relative path, or why they could not be listed.
pub type Listing<F> = Result<BTreeMap<PathBuf, F>, String>;

pub fn listing<S: Source>(source: &S, worktree: &Path) -> Listing<S::File> {
    let files = source.list(worktree)?;
    Ok((files.into_iter())
        .map(|listed| (listed.path, listed.file))
        .collect())
}

/// What a re-scan of some paths of one Project found: the entries that replace those it
/// `covers`.
pub struct Rescanned {
    pub project: PathBuf,
    /// Relative paths, each a file or a folder.
    pub changed: Vec<PathBuf>,
    /// The Worktrees listed again.
    pub listed: Vec<PathBuf>,
    pub entries: Vec<SearchEntry>,
}

impl Rescanned {
    /// Whether `entry` is one this re-scan stands for: of its Project, under a changed path,
    /// or the `unlisted` entry of a Worktree listed again.
    pub fn covers(&self, entry: &SearchEntry) -> bool {
        match entry {
            SearchEntry::Name { project, path, .. }
            | SearchEntry::Content { project, path, .. } => {
                project == &self.project && self.changed.iter().any(|c| path.starts_with(c))
            }
            SearchEntry::Unlisted { worktree, .. } => self.listed.contains(worktree),
        }
    }
}

/// Searches `changed` (relative paths in `scoped`'s Worktrees) again as `plan` would: each
/// changed file, and every listed file under a changed folder, gets its name and content
/// entries, grouped across the Worktrees whose copies `listings` holds (by Worktree; one it
/// lacks has none). `listed` names the Worktrees listed again: each that failed gets its
/// `unlisted` entry. Caps are the caller's. A bad pattern is an error.
pub fn rescan<S: Source>(
    source: &S,
    plan: &Plan,
    scoped: &Scoped,
    listings: &BTreeMap<PathBuf, Listing<S::File>>,
    listed: Vec<PathBuf>,
    changed: Vec<PathBuf>,
) -> Result<Rescanned, String>
where
    S::File: Clone,
{
    let contents = match plan.names_only {
        true => None,
        false => Some(matcher::content(&plan.query)?),
    };
    let present = || {
        (scoped.worktrees.iter())
            .filter_map(|worktree| Some((worktree, listings.get(worktree)?.as_ref().ok()?)))
    };
    let mut paths = BTreeSet::new();
    for path in &changed {
        paths.insert(path.clone());
        for (_, files) in present() {
            let under = (files.range(path.clone()..)).take_while(|(p, _)| p.starts_with(path));
            paths.extend(under.map(|(p, _)| p.clone()));
        }
    }
    let mut names = Names::new(&plan.query.text);
    let mut entries = Vec::new();
    for path in paths {
        let copies: Vec<WorktreeCopy<S::File>> = present()
            .filter_map(|(worktree, files)| {
                Some(WorktreeCopy {
                    worktree: worktree.clone(),
                    file: files.get(&path)?.clone(),
                })
            })
            .collect();
        if copies.is_empty() {
            continue;
        }
        let unit = Unit {
            project: scoped.project.clone(),
            path,
            copies,
        };
        entries.extend(name_entry(&mut names, &unit).map(|(_, entry)| entry));
        if let Some(matcher) = &contents {
            entries.extend(search_unit(source, &unit, matcher));
        }
    }
    for worktree in &listed {
        if let Some(Err(message)) = listings.get(worktree) {
            entries.push(SearchEntry::Unlisted {
                key: unlisted_key(worktree),
                project: scoped.project.clone(),
                worktree: worktree.clone(),
                message: message.clone(),
            });
        }
    }
    Ok(Rescanned {
        project: scoped.project.clone(),
        changed,
        listed,
        entries,
    })
}

/// Entry keys: one name entry per Project and path; content entries numbered per path, in
/// Worktree order of their first copy; one `unlisted` per Worktree.
pub fn name_key(project: &Path, path: &Path) -> String {
    format!("n\n{}\n{}", project.display(), path.display())
}

pub fn content_key(project: &Path, path: &Path, n: usize) -> String {
    format!("c\n{}\n{}\n{n}", project.display(), path.display())
}

pub fn unlisted_key(worktree: &Path) -> String {
    format!("u\n{}", worktree.display())
}

#[cfg(test)]
mod tests {
    use super::super::source::MemSource;
    use super::*;

    const APP: &str = "/code/app";
    const FEAT: &str = "/code/app-feat";

    fn plan(text: &str, names_only: bool) -> Plan {
        Plan {
            query: Query {
                text: text.into(),
                regex: false,
                match_case: false,
                whole_word: false,
            },
            names_only,
            projects: vec![Scoped {
                project: APP.into(),
                worktrees: vec![APP.into(), FEAT.into()],
            }],
        }
    }

    fn run(source: &MemSource, plan: &Plan) -> Vec<Op> {
        let mut ops = Vec::new();
        scan(source, plan, &AtomicBool::new(false), |batch| {
            ops.extend(batch)
        });
        ops
    }

    fn entries(ops: &[Op]) -> Vec<&SearchEntry> {
        let mut entries: Vec<&SearchEntry> = (ops.iter())
            .filter_map(|op| match op {
                Op::Upsert { entry } => Some(entry),
                _ => None,
            })
            .collect();
        entries.sort_by_key(|entry| entry.key());
        entries
    }

    fn worktrees(entry: &SearchEntry) -> Vec<&str> {
        let (SearchEntry::Name { worktrees, .. } | SearchEntry::Content { worktrees, .. }) = entry
        else {
            return Vec::new();
        };
        worktrees.iter().map(|w| w.to_str().unwrap()).collect()
    }

    #[test]
    fn identical_copies_group_and_a_differing_copy_is_its_own_entry() {
        let source = MemSource::default()
            .with(APP, &[("a.rs", "let needle = 1;"), ("b.rs", "needle")])
            .with(FEAT, &[("a.rs", "let needle = 1;"), ("b.rs", "needle!")]);
        let ops = run(&source, &plan("needle", false));
        let found = entries(&ops);
        let contents: Vec<_> = (found.iter())
            .filter(|entry| matches!(entry, SearchEntry::Content { .. }))
            .map(|entry| (entry.key().to_owned(), worktrees(entry)))
            .collect();
        assert_eq!(
            contents,
            [
                (
                    content_key(APP.as_ref(), "a.rs".as_ref(), 0),
                    vec![APP, FEAT]
                ),
                (content_key(APP.as_ref(), "b.rs".as_ref(), 0), vec![APP]),
                (content_key(APP.as_ref(), "b.rs".as_ref(), 1), vec![FEAT]),
            ]
        );
        assert!(matches!(
            ops.last(),
            Some(Op::Status {
                status: Status::Done { capped }
            }) if capped.is_empty()
        ));
    }

    #[test]
    fn names_group_worktrees_by_path_and_names_only_skips_contents() {
        let source = MemSource::default()
            .with(APP, &[("src/needle.rs", "needle")])
            .with(FEAT, &[("src/needle.rs", "other")]);
        let ops = run(&source, &plan("needle", true));
        let found = entries(&ops);
        assert_eq!(found.len(), 1);
        assert!(matches!(found[0], SearchEntry::Name { .. }));
        assert_eq!(worktrees(found[0]), [APP, FEAT]);
    }

    #[test]
    fn names_rank_across_projects_and_drop_scattered_matches_far_below_the_best() {
        const OTHER: &str = "/code/other";
        let source = MemSource::default()
            .with(
                APP,
                &[
                    ("src/app/api/routes.ts", ""),
                    ("src/app/(marketing)/pricing/routes-and-utils/index.tsx", ""),
                    ("README.md", ""),
                ],
            )
            .with(OTHER, &[("src/apiRoutes.ts", "")]);
        let mut plan = plan("apiroutes", true);
        plan.projects = vec![
            Scoped {
                project: APP.into(),
                worktrees: vec![APP.into()],
            },
            Scoped {
                project: OTHER.into(),
                worktrees: vec![OTHER.into()],
            },
        ];
        let ops = run(&source, &plan);
        let ranked: Vec<(&str, u32)> = (ops.iter())
            .filter_map(|op| match op {
                Op::Upsert {
                    entry: SearchEntry::Name { path, score, .. },
                } => Some((path.to_str()?, *score)),
                _ => None,
            })
            .collect();
        // The scattered match scores 200: under 45% of 468.
        assert_eq!(
            ranked,
            [("src/apiRoutes.ts", 468), ("src/app/api/routes.ts", 231)]
        );
    }

    #[test]
    fn a_bad_pattern_is_a_status_and_an_unlisted_worktree_is_one_entry() {
        let source = MemSource::default().with(APP, &[("a.rs", "x")]);
        let bad = Plan {
            query: Query {
                regex: true,
                ..plan("(", false).query
            },
            ..plan("(", false)
        };
        let ops = run(&source, &bad);
        assert!(matches!(
            ops.as_slice(),
            [Op::Status {
                status: Status::InvalidQuery { .. }
            }]
        ));

        let ops = run(&source, &plan("x", false));
        let unlisted: Vec<_> = (entries(&ops).into_iter())
            .filter(|entry| matches!(entry, SearchEntry::Unlisted { .. }))
            .map(SearchEntry::key)
            .collect();
        assert_eq!(unlisted, [unlisted_key(FEAT.as_ref())]);
    }

    #[test]
    fn the_total_hit_cap_cuts_results_and_says_so() {
        let lines = "needle\n".repeat(900);
        let files: Vec<(String, &str)> = (0..30)
            .map(|n| (format!("{n}.txt"), lines.as_str()))
            .collect();
        let files: Vec<(&str, &str)> = files.iter().map(|(p, t)| (p.as_str(), *t)).collect();
        let source = MemSource::default().with(APP, &files).with(FEAT, &[]);
        let ops = run(&source, &plan("needle", false));
        let hits: usize = (entries(&ops).iter())
            .map(|entry| match entry {
                SearchEntry::Content { hits, .. } => hits.len(),
                _ => 0,
            })
            .sum();
        assert_eq!(hits, TOTAL_HITS);
        assert!(matches!(
            ops.last(),
            Some(Op::Status {
                status: Status::Done { capped }
            }) if *capped == [Cap::Hits { limit: TOTAL_HITS as u32 }]
        ));
    }

    #[test]
    fn the_names_cap_keeps_the_best_names_and_names_itself() {
        let paths: Vec<String> = (0..=NAMES).map(|n| format!("needle{n}.txt")).collect();
        let files: Vec<(&str, &str)> = paths.iter().map(|p| (p.as_str(), "")).collect();
        let source = MemSource::default().with(APP, &files).with(FEAT, &[]);
        let ops = run(&source, &plan("needle", true));
        let names = (entries(&ops).iter())
            .filter(|entry| matches!(entry, SearchEntry::Name { .. }))
            .count();
        assert_eq!(names, NAMES);
        assert!(matches!(
            ops.last(),
            Some(Op::Status {
                status: Status::Done { capped }
            }) if *capped == [Cap::Names { limit: NAMES as u32 }]
        ));
    }
}
