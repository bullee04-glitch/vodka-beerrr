//! Stock snapshot toggles for the reflection hit guide.
//!
//! Phase 0 stub: everything defaults to the stock (non-raw) behavior. The
//! real snapshot (`GpuCamera` CBV decode, stamp/clock ring) lands with the
//! Phase 1 port from larp-more-better's `rrhit.rs` (GPL-3.0-or-later).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};

static FULL_RES_REFLECTIONS: AtomicBool = AtomicBool::new(false);
static HIT_DISTANCE_ENABLED: AtomicBool = AtomicBool::new(false);

pub fn set_full_res_reflections(full: bool) {
    FULL_RES_REFLECTIONS.store(full, Relaxed);
}

pub fn full_res_reflections() -> bool {
    FULL_RES_REFLECTIONS.load(Relaxed)
}

pub fn hit_distance_enabled() -> bool {
    HIT_DISTANCE_ENABLED.load(Relaxed)
}

pub fn set_hit_distance_enabled(enabled: bool) {
    HIT_DISTANCE_ENABLED.store(enabled, Relaxed);
}
