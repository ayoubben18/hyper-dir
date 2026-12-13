//! Revisions for reads that are not `Store` state (a folder listing, a file): each read
//! takes the next one, so the UI drops a slow old read that lands after a newer one.

use std::sync::atomic::{AtomicU32, Ordering};

static LAST: AtomicU32 = AtomicU32::new(0);

/// Core-wide and increasing for the life of the process; the first is 1.
#[expect(
    dead_code,
    reason = "first caller: file-reader's worktree_files module"
)]
pub fn next() -> u32 {
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}
