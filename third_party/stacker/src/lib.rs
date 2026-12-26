//! Stand-in for the `stacker` crate, which only Typst uses.
//!
//! The real crate depends on `psm`, whose assembly needs a C compiler for the target. There is none for
//! Apple on Windows, where the Rust code of the iPhone app is built. Instead of growing the stack on
//! demand, `dayleaf-typst` typesets on a thread with a large stack (`dayleaf_typst::STACK`), on which
//! Typst's own limits on nesting are reached first.

/// Runs `callback` on the current stack.
pub fn maybe_grow<R, F: FnOnce() -> R>(_red_zone: usize, _stack_size: usize, callback: F) -> R {
    callback()
}
