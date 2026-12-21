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

/// Whether raw programs/passes are to be made. Always false in Phase 0
/// unless asked and not yet decided — kept identical in shape to LMB so
/// Phase 1 call sites can adopt it unchanged.
pub fn preparing() -> bool {
    state::preparing()
}

/// The boot arm status in LMB's `LARP_RR_RAW_ARM` log format.
pub fn arm_status_line() -> String {
    state::arm_status_line()
}
