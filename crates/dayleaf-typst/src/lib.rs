//! Typst documents for Dayleaf: typesetting, page pictures, places in the source, and export.
//!
//! This crate knows neither an editor nor a user interface, so that all apps show the same pages. A host
//! makes one [`Fonts`] with the fonts it brings, and one [`Engine`] for each open document. It calls
//! [`Engine::typeset`] with the whole text after a change, away from the thread of its user interface,
//! and draws the pages that are visible with [`Engine::picture`]. [`Engine::click`] and
//! [`Engine::find`] connect the pages with the text. [`excerpt()`] is the start of a document for lists, and
//! [`format()`] writes markup for the keys of an editor.
//!
//! Places in a text are bytes of its UTF-8 form, lengths on a page are points (1/72 inch).

mod engine;
mod excerpt;
mod fonts;
mod format;
mod world;

use std::cell::Cell;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::Path;
use std::sync::OnceLock;

use rayon::ThreadPool;

pub use engine::{Engine, Link, Message, Outcome, Page, Picture, Reason, Spot, Target, carry};
pub use excerpt::{Excerpt, excerpt, strings};
pub use fonts::Fonts;
pub use format::{Edit, Format, format};
pub use world::Place;

/// Whether the name of `path` is that of a Typst document.
pub fn is_typst(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("typ"))
}

/// Typst nests as deeply as the document does and stops at its own limits. The stack has to be large
/// enough for these, because it does not grow (see `third_party/stacker`). Memory is only used for the
/// part that was needed.
const STACK: usize = 64 << 20;
/// Threads that typeset at the same time. Pages with different settings are typeset side by side.
const THREADS: usize = 4;

thread_local! {
    /// Whether this is a thread of the pool.
    static OURS: Cell<bool> = const { Cell::new(false) };
}

/// Whether a panic on this thread is caught by this crate. A panic hook that ends the process must not
/// do so here: a bug in Typst costs the pages of one document, not the work in all others.
#[must_use]
pub fn catches_panics() -> bool {
    OURS.get()
}

/// Runs `job` on a thread with a large stack; `None` if it panicked. The threads are made when the first
/// document is opened.
///
/// Typst hands parts of its work to other threads of the same pool, so these have a large stack too. What
/// `job` changes must be replaced or still be usable after a panic.
fn on_large_stack<T: Send>(job: impl FnOnce() -> T + Send) -> Option<T> {
    static POOL: OnceLock<Option<ThreadPool>> = OnceLock::new();
    let pool = POOL.get_or_init(|| {
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        rayon::ThreadPoolBuilder::new()
            .num_threads(cores.min(THREADS))
            .stack_size(STACK)
            .thread_name(|i| format!("dayleaf-typst-{i}"))
            .start_handler(|_| OURS.set(true))
            .build()
            .ok()
    });
    let run = || match pool {
        Some(pool) => pool.install(job),
        // No threads can be made: better a small stack than no pages.
        None => job(),
    };
    catch_unwind(AssertUnwindSafe(run)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_panic_stays_in_its_job() {
        assert!(!catches_panics());
        assert_eq!(on_large_stack(catches_panics), Some(true));
        let failed = on_large_stack(|| {
            // Also on the other threads of the pool.
            rayon::join(|| 1, || panic!("a bug in Typst"))
        });
        assert_eq!(failed, None::<(i32, ())>);
        assert_eq!(on_large_stack(|| 2), Some(2));
    }
}
