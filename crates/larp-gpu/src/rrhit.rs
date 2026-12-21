//! Stock snapshot toggles for the reflection hit guide.
//!
//! Phase 0 stub: the two live toggles with LMB's defaults and environment
//! parsing (`LARP_RR_HIT_DISTANCE`, default on, off for `0`/`off`). The
//! snapshot itself (`GpuCamera` CBV decode, stamp/clock ring, cached texture
//! that `set_hit_distance_enabled(false)` clears) lands with the Phase 1 port
//! from larp-more-better's `rrhit.rs` (GPL-3.0-or-later).

use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::Once;

static FULL_RES_REFL: AtomicBool = AtomicBool::new(false);
static HIT_DISTANCE_ENABLED: AtomicBool = AtomicBool::new(true);
static HIT_DISTANCE_INIT: Once = Once::new();

/// Updates whether the title's stochastic reflections run at full render resolution.
pub fn set_full_res_reflections(full: bool) {
    FULL_RES_REFL.store(full, Relaxed);
}

/// Whether the title's stochastic reflections were last published as running at full render resolution.
pub fn full_res_reflections() -> bool {
    FULL_RES_REFL.load(Relaxed)
}

fn hit_distance_from_env(value: Option<&str>) -> bool {
    value.map_or(true, |v| !matches!(v.trim(), "0" | "off"))
}

fn ensure_hit_distance_init() {
    HIT_DISTANCE_INIT.call_once(|| {
        let on = hit_distance_from_env(std::env::var("LARP_RR_HIT_DISTANCE").ok().as_deref());
        HIT_DISTANCE_ENABLED.store(on, Relaxed);
    });
}

/// Returns whether specular hit-distance capture and binding are enabled (`LARP_RR_HIT_DISTANCE`, default `true`).
pub fn hit_distance_enabled() -> bool {
    ensure_hit_distance_init();
    HIT_DISTANCE_ENABLED.load(Relaxed)
}

/// Live-toggles specular hit-distance capture and binding.
pub fn set_hit_distance_enabled(enabled: bool) {
    ensure_hit_distance_init();
    let _prev = HIT_DISTANCE_ENABLED.swap(enabled, Relaxed);
    // Phase 1: when `prev && !enabled`, clear the cached snapshot texture here
    // (none exists in Phase 0).
}

#[cfg(test)]
mod tests {
    use super::hit_distance_from_env;

    #[test]
    fn hit_distance_env_parsing() {
        assert!(hit_distance_from_env(None));
        assert!(hit_distance_from_env(Some("1")));
        assert!(hit_distance_from_env(Some("on")));
        assert!(!hit_distance_from_env(Some("0")));
        assert!(!hit_distance_from_env(Some("off")));
        assert!(!hit_distance_from_env(Some(" off ")));
    }
}
