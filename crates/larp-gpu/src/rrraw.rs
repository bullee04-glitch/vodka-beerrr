//! Beer RR (raw reflections) — Phase 0 skeleton.
//!
//! Ported from larp-more-better v0.8.1 (GPL-3.0-or-later; Beer lineage via
//! Beer by Foxhound). This phase carries only the state/env layer: it parses
//! `LARP_RR_RAW` arming, never arms (no title-state owner yet) and is not
//! consumed by any pass. Phase 1 re-hosts the raw pipeline (shader emit,
//! pipeline siblings, draw tokens, DLSS guides) on Vodka's packed-RR model.

pub mod state;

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
