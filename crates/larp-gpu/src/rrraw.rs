//! Beer RR (raw reflections) — Phase 0 skeleton.
//!
//! Ported from larp-more-better v0.8.1 (GPL-3.0-or-later; Beer lineage via
//! Beer by Foxhound). This phase carries only the state/env layer: it parses
//! `LARP_RR_RAW` arming, never arms (no title-state owner yet) and is not
//! consumed by any pass. Phase 1 re-hosts the raw pipeline (shader emit,
//! pipeline siblings, draw tokens, DLSS guides) on Vodka's packed-RR model.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};

use crate::resource::HostTexture;

/// Why a raw sibling could not be made (larp-more-better v0.8.1,
/// GPL-3.0-or-later).
pub(crate) const SIBLING_ABSENT: &str = "sibling_absent";

/// How many stamp readbacks one present drains.
const STAMP_POLLS: usize = 16;

/// Says why the raw chain is blocked, a few times only.
fn blocked(why: &'static str) {
    static BLOCKS: AtomicU64 = AtomicU64::new(0);
    let n = BLOCKS.fetch_add(1, Relaxed) + 1;
    if n.is_power_of_two() {
        tracing::warn!("LARP_RR_RAW_BLOCKED n={n} why=\"{why}\"");
    }
}

fn drain_stamps(
    mut poll: impl FnMut() -> Result<Option<(u64, hit::Stamp)>, (u64, &'static str)>,
    mut report: impl FnMut(u64, bool, Option<&'static str>),
) {
    for _ in 0..STAMP_POLLS {
        match poll() {
            Ok(None) => return,
            Ok(Some((serial, stamp))) => report(serial, stamp == hit::Stamp::Matched, None),
            Err((serial, why)) => report(serial, false, Some(why)),
        }
    }
}

/// Drains the stamp readbacks and the boot reports (larp-more-better v0.8.1,
/// GPL-3.0-or-later).
pub(crate) fn poll_stamps() {
    state::poll_boot_reports();
    drain_stamps(hit::poll_stamp, |serial, matched, lost| {
        if let Some(why) = lost {
            blocked(why);
        }
        state::stamped(serial, matched);
    });
}

pub(crate) mod distance;
pub(crate) mod energy;
pub(crate) mod guides;
pub(crate) mod hit;
pub(crate) mod indirect;
pub(crate) mod layers;
pub mod state;

pub use state::{ArmReport, TitleMode, armed};

/// A raw reflection binding lies in shared pool memory (larp-more-better
/// v0.8.1, GPL-3.0-or-later).
pub(super) const SHARED_BINDING: &str = "a raw reflection binding lies in shared pool memory";

/// Refuses a binding whose host copy lies in the alias pool's shared heap.
pub(super) fn require_own(copy: &HostTexture) -> Result<(), &'static str> {
    if copy.pooled() { Err(SHARED_BINDING) } else { Ok(()) }
}

/// Set when the evaluate being recorded reads raw colour (larp-more-better
/// v0.8.1, GPL-3.0-or-later); the Chain port drives it.
static EVAL_RAW: AtomicBool = AtomicBool::new(false);

/// Whether the evaluate being recorded takes its hit distance from the raw
/// chain instead of the resolve snapshot (larp-more-better v0.8.1,
/// GPL-3.0-or-later).
pub(crate) fn replaces_hit() -> bool {
    armed() && (state::boot_mode() || EVAL_RAW.load(Relaxed))
}

/// Whether the resolve snapshot of the stock hit distance has no reader this
/// frame. VODKA GAP: the token ring is not ported, so this is
/// [`replaces_hit`] without the token's `raw` check.
pub(crate) fn replaces_snapshot() -> bool {
    replaces_hit()
}

/// Whether `LARP_RR_RAW` asks for an armed boot (`1` or `arm`).
pub fn requested() -> bool {
    state::requested()
}

/// Whether raw programs and passes are to be made. Phase 0 has no arming
/// decision and no consumer: with `LARP_RR_RAW=1`/`arm` set this returns true
/// (LMB's pre-arming value) and otherwise false, with no behavioral effect
/// either way until Phase 1 adds call sites.
pub fn preparing() -> bool {
    state::preparing()
}

/// The boot arm status in LMB's `LARP_RR_RAW_ARM` log format.
pub fn arm_status_line() -> String {
    state::arm_status_line()
}

/// Arms the raw state for this boot from the title-state owner's report
/// (Phase 1a: only the arm decision and its log line; the chain/ledger
/// siblings follow in Phase 1b+).
pub fn arm(report: ArmReport) -> bool {
    state::arm(report)
}

/// Whether this boot armed in Beer mode (raw on every frame, never asks).
pub fn beer_boot() -> bool {
    state::beer_boot()
}
