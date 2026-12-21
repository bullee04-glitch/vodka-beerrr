//! Beer RR (raw reflections) — Phase 0 skeleton.
//!
//! Ported from larp-more-better v0.8.1 (GPL-3.0-or-later; Beer lineage via
//! Beer by Foxhound). This phase carries only the state/env layer: it parses
//! `LARP_RR_RAW` arming, never arms (no title-state owner yet) and is not
//! consumed by any pass. Phase 1 re-hosts the raw pipeline (shader emit,
//! pipeline siblings, draw tokens, DLSS guides) on Vodka's packed-RR model.

use crate::resource::HostTexture;

pub(crate) mod distance;
pub(crate) mod energy;
pub(crate) mod hit;
pub(crate) mod indirect;
pub(crate) mod layers;
pub mod state;
// `guides/` (mod, surfaces, glass, water, specular_motion) is copied but not
// declared yet: it needs the `rrhit` port (`GpuCamera`), residency priorities,
// and the barrier helpers (`record_textures7`, `flush`, `LAYOUT_KEEP`,
// `Buffer::whole`). Gaps listed in the performance log; declared once ported.

pub use state::{ArmReport, TitleMode};

/// A raw reflection binding lies in shared pool memory (larp-more-better
/// v0.8.1, GPL-3.0-or-later).
pub(super) const SHARED_BINDING: &str = "a raw reflection binding lies in shared pool memory";

/// Refuses a binding whose host copy lies in the alias pool's shared heap.
pub(super) fn require_own(copy: &HostTexture) -> Result<(), &'static str> {
    if copy.pooled() { Err(SHARED_BINDING) } else { Ok(()) }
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
