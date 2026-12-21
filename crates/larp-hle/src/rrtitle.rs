//! Beer RR title-state owner: puts the title's reflection state into the
//! raw mode `LARP_RR_RAW_TITLE` asks for, before title threads start.
//!
//! Phase 1a (this file's first landing): the site tables, matching and boot
//! refusal logic ported from larp-more-better v0.8.1 `rrtitle.rs`
//! (GPL-3.0-or-later; Beer lineage via Beer by Foxhound, readmet3xt-lab),
//! wired as a read-only verification (`verify_at_boot`): every site of the
//! asked plan is checked against the mapped title image and the verdict is
//! logged, but nothing is patched and the host is handed a refused report
//! (`phase1a_not_yet_armed`). Placing the Beer writes before the host raw
//! pipeline exists would blank the title's own reflection state with no
//! replacement. Frame-hook/stub placement, probe rows and `route_picked`
//! follow with the `rtultra` port in later Phase 1 steps.
//!
//! Check sites (LMB compares live or `title_code_before_tls`) are compared
//! live first, then against the title's original bytes read from the image
//! file: Vodka's own upscaler hooks patch some of that code before this
//! runs, so a live mismatch there is expected and the on-disk bytes are the
//! honest version check. A note line says which sites were live-patched.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

/// The title's per-frame reflection mask getter (the `FRAME_MASK` site).
const FRAME_MASK_GETTER: usize = 0x0520_53D0;

static BASE: AtomicUsize = AtomicUsize::new(0);
static TELEMETRY: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleMode {
    Off,
    Beer,
    Hooks,
    Full,
}

impl TitleMode {
    fn name(self) -> &'static str {
        match self {
            TitleMode::Off => "off",
            TitleMode::Beer => "beer",
            TitleMode::Hooks => "hooks",
            TitleMode::Full => "full",
        }
    }
}

pub(crate) fn parse_title_mode(value: Option<&str>) -> TitleMode {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "0" | "off") => TitleMode::Off,
        Some("beer") => TitleMode::Beer,
        Some("hooks") => TitleMode::Hooks,
        Some("full") => TitleMode::Full,
        Some(other) => {
            tracing::warn!("LARP_RR_RAW_TITLE={other}: expected beer, hooks or full; leaving off");
            TitleMode::Off
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProbeMode {
    Off,
    Dense,
    Sparse,
}

pub(crate) fn parse_probe_mode(value: Option<&str>) -> ProbeMode {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "0" | "off") => ProbeMode::Off,
        Some("1" | "dense") => ProbeMode::Dense,
        Some("sparse") => ProbeMode::Sparse,
        Some(other) => {
            tracing::warn!("LARP_RR_RAW_PROBE={other}: expected 1 or sparse; leaving off");
            ProbeMode::Off
        }
    }
}

/// The reflection probe asked for at boot by `LARP_RR_RAW_PROBE`.
pub fn probe_mode() -> ProbeMode {
    static MODE: OnceLock<ProbeMode> = OnceLock::new();
    *MODE.get_or_init(|| parse_probe_mode(std::env::var("LARP_RR_RAW_PROBE").ok().as_deref()))
}

/// The raw reflection title mode asked for at boot by `LARP_RR_RAW_TITLE`.
pub fn title_mode() -> TitleMode {
    static MODE: OnceLock<TitleMode> = OnceLock::new();
    *MODE.get_or_init(|| parse_title_mode(std::env::var("LARP_RR_RAW_TITLE").ok().as_deref()))
}

pub(crate) fn boot_mode(
    title: TitleMode,
    requested: bool,
    backend: Result<(), &'static str>,
) -> Result<TitleMode, &'static str> {
    match (requested, backend) {
        (false, _) => Err("rr_raw_unset"),
        (true, Err(reason)) => Err(reason),
        (true, Ok(())) => Ok(asked_mode(title)),
    }
}

/// Vodka adaptation: RR is a packed feature of DLSS Super Resolution
/// (`NVSDK_NGX_Feature_SuperSamplingDenoising`), not its own upscaler id as
/// in LMB (`DLSS_RR`), so the gate is: DLSS asked at boot, the layer's
/// upscaler answering, RR asked, the NGX RR runtime there, and the alias
/// pool not shared.
pub(crate) fn startup_backend(boot_upscaler: Option<u32>) -> Result<(), &'static str> {
    use larp_gpu::dlss;
    backend_for(boot_upscaler, || {
        dlss::answers() && larp_gpu::rr::asked() && dlss::rr_available()
    })?;
    if larp_gpu::cardmem::share_pool() { Err("alias_pool_shared") } else { Ok(()) }
}

pub(crate) fn backend_for(
    boot_upscaler: Option<u32>,
    rr_there: impl FnOnce() -> bool,
) -> Result<(), &'static str> {
    if boot_upscaler != Some(larp_gpu::dlss::DLSS) {
        Err("boot_upscaler_not_rr")
    } else if !rr_there() {
        Err("rr_not_there")
    } else {
        Ok(())
    }
}

fn asked_mode(title: TitleMode) -> TitleMode {
    if title == TitleMode::Off { TitleMode::Beer } else { title }
}

fn gpu_mode(mode: TitleMode) -> larp_gpu::rrraw::TitleMode {
    match mode {
        TitleMode::Beer => larp_gpu::rrraw::TitleMode::Beer,
        TitleMode::Full => larp_gpu::rrraw::TitleMode::Full,
        TitleMode::Off | TitleMode::Hooks => larp_gpu::rrraw::TitleMode::Hooks,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Place {
    Check,
    Write(&'static [u8]),
    FrameHook,
    TraceStub,
    CutStub,
    SpatialStub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Site {
    pub(crate) name: &'static str,
    pub(crate) beer_site: u8,
    pub(crate) rva: usize,
    pub(crate) expect: &'static [u8],
    pub(crate) place: Place,
}

const HALF_GRID: &[u8] = &[1, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0];
const FULL_GRID: &[u8] = &[0; 12];

pub(crate) const BEER_SITES: [Site; 7] = [
    Site {
        name: "upscale_store",
        beer_site: 1,
        rva: 0x015E_B674,
        expect: &[0x0f, 0x97, 0x05, 0xdd, 0x28, 0x56, 0x05],
        place: Place::Write(&[0xc6, 0x05, 0xdd, 0x28, 0x56, 0x05, 0x00]),
    },
    Site {
        name: "spatial_store",
        beer_site: 2,
        rva: 0x01EE_D726,
        expect: &[0x8b, 0x8d, 0x38, 0x01, 0x00, 0x00],
        place: Place::Write(&[0x31, 0xc9, 0x0f, 0x1f, 0x40, 0x00]),
    },
    Site {
        name: "cut_each_frame",
        beer_site: 3,
        rva: 0x0022_AF09,
        expect: &[0x0f, 0x84, 0x03, 0x01, 0x00, 0x00],
        place: Place::Write(&[0x66, 0x0f, 0x1f, 0x44, 0x00, 0x00]),
    },
    Site { name: "grid_low", beer_site: 4, rva: 0x06B4_D780, expect: HALF_GRID, place: Place::Write(FULL_GRID) },
    Site { name: "grid_medium", beer_site: 5, rva: 0x06B4_D880, expect: HALF_GRID, place: Place::Write(FULL_GRID) },
    Site { name: "grid_high", beer_site: 6, rva: 0x06B4_D980, expect: HALF_GRID, place: Place::Write(FULL_GRID) },
    Site {
        name: "no_screen_space",
        beer_site: 7,
        rva: 0x0359_2879,
        expect: &[0x0f, 0x93, 0xc0],
        place: Place::Write(&[0xb0, 0x00, 0x90]),
    },
];

pub(crate) const ROUTE_SITES: [Site; 7] = [
    Site {
        name: "route_pick",
        beer_site: 0,
        rva: 0x007E_93FB,
        expect: &[0x75, 0x09, 0x83, 0x3d, 0x68, 0xf0, 0x3a, 0x07, 0x00, 0x74, 0x28, 0xe8, 0x35, 0xbd, 0x88, 0xff, 0x8a, 0x0d, 0x5b, 0xf0, 0x3a, 0x07, 0x80, 0xe1, 0x40, 0x80, 0xf9, 0x01, 0xb9, 0x07, 0x00, 0x00, 0x00, 0x83, 0xd9, 0x00, 0x84, 0xc0, 0xb8, 0x06, 0x00, 0x00, 0x00, 0x0f, 0x45, 0xc1, 0x48, 0x83, 0xc4, 0x28, 0xc3, 0xe8, 0xcd, 0x3a, 0xef, 0x04, 0x89, 0x05, 0x33, 0xf0, 0x3a, 0x07, 0xeb, 0xcb],
        place: Place::Check,
    },
    Site {
        name: "route_caps_fill",
        beer_site: 0,
        rva: 0x056D_CF00,
        expect: &[0x56, 0x48, 0x83, 0xec, 0x30, 0x48, 0x8d, 0x74, 0x24, 0x24, 0x48, 0x8d, 0x4c, 0x24, 0x28, 0xc7, 0x06, 0x00, 0x00, 0x00, 0x00, 0x48, 0x89, 0x31, 0xe8, 0xf3, 0x91, 0x19, 0xfb, 0x8b, 0x06, 0x48, 0x83, 0xc4, 0x30, 0x5e, 0xc3],
        place: Place::Check,
    },
    Site {
        name: "route_caps_query",
        beer_site: 0,
        rva: 0x0087_6110,
        expect: &[0x56, 0x48, 0x83, 0xec, 0x20, 0x48, 0x89, 0xce, 0x31, 0xc9, 0xe8, 0x91, 0x32, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x01, 0x00, 0x00, 0x00, 0xe8, 0x75, 0x32, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x02, 0x00, 0x00, 0x00, 0xe8, 0x59, 0x32, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x03, 0x00, 0x00, 0x00, 0xe8, 0x3d, 0x32, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x04, 0x00, 0x00, 0x00, 0xe8, 0x21, 0x32, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x05, 0x00, 0x00, 0x00, 0xe8, 0x05, 0x32, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x06, 0x00, 0x00, 0x00, 0xe8, 0xe9, 0x31, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x0d, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x00, 0x48, 0x89, 0xc1, 0x41, 0xff, 0x50, 0x08, 0xb9, 0x07, 0x00, 0x00, 0x00, 0xe8, 0xcd, 0x31, 0xf7, 0xff, 0x48, 0x85, 0xc0, 0x74, 0x15, 0x48, 0x8b, 0x08, 0x48, 0x8b, 0x16, 0x4c, 0x8b, 0x41, 0x08, 0x48, 0x89, 0xc1, 0x48, 0x83, 0xc4, 0x20, 0x5e, 0x49, 0xff, 0xe0, 0x90, 0x48, 0x83, 0xc4, 0x20, 0x5e, 0xc3],
        place: Place::Check,
    },
    Site {
        name: "route_providers",
        beer_site: 0,
        rva: 0x007E_93B0,
        expect: &[0x48, 0x83, 0xec, 0x28, 0x83, 0xf9, 0x06, 0x75, 0x11, 0xe8, 0xd2, 0x00, 0x00, 0x00, 0x48, 0x8d, 0x05, 0x7b, 0xfc, 0x3a, 0x07, 0x48, 0x83, 0xc4, 0x28, 0xc3, 0x83, 0xf9, 0x07, 0x74, 0x04, 0x31, 0xc0, 0xeb, 0xf2, 0xe8, 0xe8, 0x07, 0xef, 0x04, 0x48, 0x8d, 0x05, 0x29, 0xfa, 0x3a, 0x07, 0xeb, 0xe4],
        place: Place::Check,
    },
    Site {
        name: "route_fidelityfx_once",
        beer_site: 0,
        rva: 0x056D_9BC0,
        expect: &[0x48, 0x83, 0xec, 0x28, 0x8b, 0x0d, 0x62, 0xef, 0x72, 0x01, 0x65, 0x48, 0x8b, 0x14, 0x25, 0x58, 0x00, 0x00, 0x00, 0x8b, 0x05, 0x5f, 0xf4, 0x4b, 0x02, 0x48, 0x8b, 0x0c, 0xca, 0x3b, 0x81, 0x04, 0x00, 0x00, 0x00, 0x7e, 0x2a, 0x48, 0x8d, 0x0d, 0x4c, 0xf4, 0x4b, 0x02, 0xe8, 0xdb, 0x1c, 0xf0, 0xff, 0x83, 0x3d, 0x40, 0xf4, 0x4b, 0x02, 0xff, 0x75, 0x15, 0xe8, 0x21, 0x00, 0x00, 0x00, 0x48, 0x8d, 0x0d, 0x32, 0xf4, 0x4b, 0x02, 0x48, 0x83, 0xc4, 0x28, 0xe9, 0x25, 0x1d, 0xf0, 0xff, 0x90, 0x48, 0x83, 0xc4, 0x28, 0xc3],
        place: Place::Check,
    },
    Site {
        name: "route_fidelityfx_made",
        beer_site: 0,
        rva: 0x056D_9C20,
        expect: &[0xc5, 0xf8, 0x28, 0x0d, 0x08, 0x9b, 0xa8, 0x00, 0xc5, 0xf8, 0x28, 0x1d, 0x10, 0x9b, 0xa8, 0x00, 0xc5, 0xf8, 0x28, 0x15, 0x18, 0x9b, 0xa8, 0x00, 0x31, 0xc0, 0xc5, 0xf8, 0x57, 0xc0, 0x48, 0x8d, 0x0d, 0x0b, 0x6f, 0xc2, 0x00, 0xc7, 0x05, 0xc1, 0xf1, 0x4b, 0x02, 0x07, 0x00, 0x00, 0x00, 0x48, 0x89, 0x05, 0xce, 0xf1, 0x4b, 0x02, 0xc5, 0xfc, 0x11, 0x05, 0xde, 0xf1, 0x4b, 0x02, 0xc5, 0xfc, 0x11, 0x05, 0xfa, 0xf1, 0x4b, 0x02, 0xc5, 0xfc, 0x11, 0x05, 0x0a, 0xf2, 0x4b, 0x02, 0x48, 0x89, 0x0d, 0x93, 0xf1, 0x4b, 0x02],
        place: Place::Check,
    },
    Site {
        name: "route_fidelityfx_caps",
        beer_site: 0,
        rva: 0x05EB_E2D0,
        expect: &[0x80, 0x0a, 0x40, 0xc3],
        place: Place::Check,
    },
];

pub(crate) const FRAME_HOOK: Site = Site {
    name: "frame_hook",
    beer_site: 0,
    rva: 0x0022_AEF9,
    expect: &[0xe8, 0x62, 0x37, 0xe0, 0x01],
    place: Place::FrameHook,
};

pub(crate) const TRACE_STUB: Site = Site {
    name: "trace_stub",
    beer_site: 0,
    rva: 0x0359_2869,
    expect: &[
        0xc5, 0xfa, 0x10, 0x05, 0x4b, 0x90, 0x5b, 0x07, 0xc5, 0xf8, 0x2e, 0x05, 0x5f, 0x46, 0xa3, 0x02, 0x0f, 0x93,
        0xc0,
    ],
    place: Place::TraceStub,
};

pub(crate) const CUT_STUB: Site = Site {
    name: "cut_stub",
    beer_site: 0,
    rva: 0x0022_AF02,
    expect: &[0x80, 0x3d, 0x2f, 0x31, 0x92, 0x06, 0x00],
    place: Place::CutStub,
};

pub(crate) const SPATIAL_STUB: Site = Site {
    name: "spatial_stub",
    beer_site: 0,
    rva: 0x01EE_D73E,
    expect: &[0x89, 0x0d, 0xec, 0x08, 0xc6, 0x04],
    place: Place::SpatialStub,
};

pub(crate) const FRAME_PUBLISH: Site = Site {
    name: "frame_publish",
    beer_site: 0,
    rva: 0x0022_AF7F,
    expect: &[
        0xe8, 0x4c, 0xa4, 0xfd, 0x04, 0x8b, 0x0d, 0x16, 0x32, 0x54, 0x08, 0x41, 0xb8, 0xff, 0xff, 0x00, 0x00, 0xba,
        0x3f, 0x00, 0x00, 0x00, 0xc5, 0xf9, 0xef, 0xc0, 0xff, 0xc1, 0x84, 0xc0, 0x41, 0x0f, 0x45, 0xd0, 0x21, 0xca,
        0x80, 0x3d, 0x26, 0x32, 0x54, 0x08, 0x00, 0x89, 0x15, 0xf0, 0x31, 0x54, 0x08, 0x89, 0x15, 0x3a, 0x32,
        0x54, 0x08,
    ],
    place: Place::Check,
};

pub(crate) const FRAME_MASK: Site = Site {
    name: "frame_mask",
    beer_site: 0,
    rva: FRAME_MASK_GETTER,
    expect: &[
        0xe9, 0x0b, 0x00, 0x00, 0x00, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0xcc, 0x56, 0x48,
        0x83, 0xec, 0x20, 0x8b, 0x05, 0x41, 0x37, 0xc0, 0x01, 0x65, 0x48, 0x8b, 0x0c, 0x25, 0x58, 0x00, 0x00, 0x00,
        0x48, 0x8b, 0x04, 0xc1, 0x80, 0xb8, 0x08, 0x00, 0x00, 0x00, 0x00, 0x74, 0x5b, 0x65, 0x48, 0x8b, 0x04, 0x25,
        0x58, 0x00, 0x00, 0x00, 0x48, 0x8b, 0x08, 0x8b, 0x81, 0xd8, 0x12, 0x00, 0x00, 0xa8, 0x06, 0x75, 0x25, 0x8b,
        0x15, 0x0f, 0x37, 0xc0, 0x01, 0x65, 0x4c, 0x8b, 0x04, 0x25, 0x58, 0x00, 0x00, 0x00, 0x49, 0x8b, 0x14, 0xd0,
        0x80, 0xba, 0x08, 0x00, 0x00, 0x00, 0x00, 0x74, 0x30, 0xb9, 0x58, 0x00, 0x00, 0x00, 0xa8, 0x20, 0x74, 0x05,
        0xb9, 0x5c, 0x00, 0x00, 0x00, 0x48, 0x8d, 0x05, 0x70, 0xb8, 0x00, 0x05, 0x48, 0x63, 0x04, 0x01, 0x48, 0x8d,
        0x0d, 0xed, 0x51, 0x45, 0x02, 0x8a, 0x04, 0x08, 0x48, 0x83, 0xc4, 0x20, 0x5e, 0xc3, 0xe8, 0x33, 0x65, 0x3d,
        0x00, 0xeb, 0x9e, 0x48, 0x8d, 0xb1, 0xd8, 0x12, 0x00, 0x00, 0xe8, 0x25, 0x65, 0x3d, 0x00, 0x8b, 0x06, 0xeb,
        0xc0,
    ],
    place: Place::Check,
};

fn checked(site: Site) -> Site {
    Site { place: Place::Check, ..site }
}

pub(crate) fn plan(mode: TitleMode) -> Vec<Site> {
    match mode {
        TitleMode::Off => Vec::new(),
        TitleMode::Beer => [ROUTE_SITES.as_slice(), BEER_SITES.as_slice()].concat(),
        TitleMode::Hooks | TitleMode::Full => {
            let [s1, s2, s3, s4, s5, s6, s7] = BEER_SITES;
            let hooked = [
                checked(s2),
                checked(s3),
                checked(s7),
                FRAME_PUBLISH,
                FRAME_MASK,
                s1,
                SPATIAL_STUB,
                CUT_STUB,
                FRAME_HOOK,
                TRACE_STUB,
                s4,
                s5,
                s6,
            ];
            [ROUTE_SITES.as_slice(), hooked.as_slice()].concat()
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ArmOutcome {
    pub(crate) matched: Vec<bool>,
    pub(crate) placed: Vec<bool>,
    pub(crate) ok: bool,
    pub(crate) partly_patched: bool,
    pub(crate) reason: String,
    pub(crate) code: &'static str,
}

impl ArmOutcome {
    fn refused(reason: &'static str) -> Self {
        ArmOutcome {
            matched: Vec::new(),
            placed: Vec::new(),
            ok: false,
            partly_patched: false,
            reason: reason.to_owned(),
            code: reason,
        }
    }

    pub(crate) fn report(&self, mode: TitleMode, sites: &[Site]) -> larp_gpu::rrraw::ArmReport {
        let in_place = |(s, (&m, &p)): (&Site, (&bool, &bool))| m && s.beer_site > 0 && (self.code != "not_placed" || p);
        let sites_in = sites
            .iter()
            .zip(self.matched.iter().zip(&self.placed))
            .filter(|&pair| in_place(pair))
            .fold(0, |mask, (s, _)| mask | 1 << (s.beer_site - 1));
        let guards_held = sites.iter().zip(&self.matched).all(|(s, &m)| m || s.beer_site > 0);
        larp_gpu::rrraw::ArmReport {
            sites: if guards_held { sites_in } else { 0 },
            hooks: if self.ok { self.hooks_mask(sites) } else { 0 },
            title: gpu_mode(mode),
            reason: self.code,
        }
    }

    // Phase 1b: consumed by the real placement path (`arm_at_boot`).
    #[allow(dead_code)]
    pub(crate) fn startup_error(&self) -> Result<(), String> {
        if self.partly_patched {
            return Err(format!("LARP_RR_RAW_TITLE left the title partly patched: {}", self.reason));
        }
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn sites_mask(&self, sites: &[Site]) -> u8 {
        sites
            .iter()
            .zip(&self.matched)
            .filter(|(s, m)| **m && s.beer_site > 0)
            .fold(0, |mask, (s, _)| mask | 1 << (s.beer_site - 1))
    }

    pub(crate) fn hooks_mask(&self, sites: &[Site]) -> u8 {
        self.placed_mask(sites, Place::FrameHook, Place::TraceStub)
    }

    pub(crate) fn stubs_mask(&self, sites: &[Site]) -> u8 {
        self.placed_mask(sites, Place::CutStub, Place::SpatialStub)
    }

    fn placed_mask(&self, sites: &[Site], first: Place, second: Place) -> u8 {
        sites.iter().zip(&self.placed).fold(0, |mask, (s, &placed)| match placed {
            true if s.place == first => mask | 1,
            true if s.place == second => mask | 2,
            _ => mask,
        })
    }
}

fn bits(mask: u8, n: u8) -> String {
    (0..n).map(|i| if mask & 1 << i != 0 { '1' } else { '0' }).collect()
}

// Phase 1b: the placement path (`arm_at_boot`) replaces Phase 1a's dry run.
#[allow(dead_code)]
pub(crate) unsafe fn arm_sites(
    sites: &[Site],
    addr: impl Fn(usize) -> usize,
    before_tls: impl Fn(usize, &[u8]) -> Vec<u8>,
    mut place: impl FnMut(&Site, usize) -> Result<(), String>,
    mut undo: impl FnMut(&Site, usize, &[u8]) -> Result<(), String>,
) -> ArmOutcome {
    let matched: Vec<bool> = sites
        .iter()
        .map(|s| {
            let at = addr(s.rva);
            let live = unsafe { std::slice::from_raw_parts(at as *const u8, s.expect.len()) };
            live == s.expect || (s.place == Place::Check && before_tls(at, live) == s.expect)
        })
        .collect();
    let mut placed = vec![false; sites.len()];
    if let Some(i) = matched.iter().position(|m| !m) {
        let reason = format!("{}_bytes_differ", sites[i].name);
        return ArmOutcome { matched, placed, ok: false, partly_patched: false, reason, code: "bytes_differ" };
    }
    let mut saved: Vec<Vec<u8>> = Vec::with_capacity(sites.len());
    for (i, s) in sites.iter().enumerate() {
        let at = addr(s.rva);
        if let Err(e) = place(s, at) {
            let mut put_back = 0;
            for j in (0..i).rev() {
                if undo(&sites[j], addr(sites[j].rva), &saved[j]).is_ok() {
                    placed[j] = false;
                    put_back += 1;
                }
            }
            let reason = format!("{}_not_placed({e})_put_back_{put_back}_of_{i}", s.name);
            let partly_patched = put_back < i;
            return ArmOutcome { matched, placed, ok: false, partly_patched, reason, code: "not_placed" };
        }
        saved.push(unsafe { std::slice::from_raw_parts(at as *const u8, s.expect.len()) }.to_vec());
        placed[i] = true;
    }
    ArmOutcome { matched, placed, ok: true, partly_patched: false, reason: "armed".to_owned(), code: "ok" }
}

pub(crate) fn refusal(base: usize, settings_hooked: bool, reset_hooked: bool) -> Option<&'static str> {
    if base == 0 {
        Some("no_image_base")
    } else if !settings_hooked {
        Some("settings_hook_missing")
    } else if !reset_hooked {
        Some("reset_hook_missing")
    } else {
        None
    }
}

#[allow(dead_code)]
pub(crate) unsafe fn arm_title(
    base: usize,
    settings_hooked: bool,
    reset_hooked: bool,
    sites: &[Site],
    addr: impl Fn(usize) -> usize,
    before_tls: impl Fn(usize, &[u8]) -> Vec<u8>,
    place: impl FnMut(&Site, usize) -> Result<(), String>,
    undo: impl FnMut(&Site, usize, &[u8]) -> Result<(), String>,
) -> ArmOutcome {
    match refusal(base, settings_hooked, reset_hooked) {
        Some(reason) => ArmOutcome::refused(reason),
        None => unsafe { arm_sites(sites, addr, before_tls, place, undo) },
    }
}

const HELD: &str = "grid,upscale_off,reflection_quality_ultra";

pub(crate) fn arm_line(mode: TitleMode, sites: &[Site], outcome: &ArmOutcome) -> String {
    format!(
        "LARP_RR_RAW_TITLE mode={} ok={} sites={} hooks={} stubs={} held={} reason={}",
        mode.name(),
        u8::from(outcome.ok),
        bits(outcome.report(mode, sites).sites, 7),
        bits(outcome.hooks_mask(sites), 2),
        bits(outcome.stubs_mask(sites), 2),
        if outcome.ok { HELD } else { "none" },
        outcome.reason
    )
}

fn log_arm(mode: TitleMode, sites: &[Site], outcome: &ArmOutcome) {
    tracing::info!("{}", arm_line(mode, sites, outcome));
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Asked {
    pub(crate) title: TitleMode,
    pub(crate) requested: bool,
    pub(crate) probe: ProbeMode,
}

fn asked_at_boot() -> Asked {
    Asked { title: title_mode(), requested: larp_gpu::rrraw::requested(), probe: probe_mode() }
}

fn hand_to_host(report: larp_gpu::rrraw::ArmReport) {
    larp_gpu::rrraw::arm(report);
}

fn note_telemetry(requested: bool, probe: ProbeMode) {
    if settings_wanted(requested, probe) {
        TELEMETRY.store(true, Relaxed);
    }
}

pub(crate) fn settings_wanted(requested: bool, probe: ProbeMode) -> bool {
    requested || probe != ProbeMode::Off
}

pub(crate) fn raw_asked(title: TitleMode, requested: bool) -> bool {
    requested || title != TitleMode::Off
}

fn refuse(title: TitleMode, requested: bool, reason: &'static str, report: impl FnOnce(larp_gpu::rrraw::ArmReport)) {
    if !raw_asked(title, requested) {
        return;
    }
    let mode = asked_mode(title);
    let outcome = ArmOutcome::refused(reason);
    log_arm(mode, &[], &outcome);
    if requested {
        report(outcome.report(mode, &[]));
    }
}

/// Logs why the title mode asked for by `LARP_RR_RAW_TITLE` was not tried on this boot.
pub fn refuse_at_boot(reason: &'static str) {
    refuse_asked(asked_at_boot(), reason, hand_to_host);
}

fn refuse_asked(asked: Asked, reason: &'static str, report: impl FnOnce(larp_gpu::rrraw::ArmReport)) {
    let Asked { title, requested, probe } = asked;
    note_telemetry(requested, probe);
    refuse(title, requested, if requested { reason } else { "rr_raw_unset" }, report);
}

pub(crate) fn hooked_mode(mode: TitleMode) -> bool {
    matches!(mode, TitleMode::Hooks | TitleMode::Full)
}

/// Logs that the probe samples nothing on this boot, when the title's per-frame callback is not placed.
pub fn probe_unavailable(reason: &str) {
    if probe_mode() != ProbeMode::Off {
        tracing::info!("LARP_RR_RAW_PROBE unavailable reason={reason}");
    }
}

/// Phase 1a dry-run outcome from the matched table: never `ok` (nothing was
/// placed), so the log line holds nothing and the host report stays refused.
fn dry_outcome(sites: &[Site], matched: Vec<bool>) -> ArmOutcome {
    let placed = vec![false; sites.len()];
    match matched.iter().position(|m| !m) {
        Some(i) => ArmOutcome {
            matched,
            placed,
            ok: false,
            partly_patched: false,
            reason: format!("{}_bytes_differ", sites[i].name),
            code: "bytes_differ",
        },
        None => ArmOutcome {
            matched,
            placed,
            ok: false,
            partly_patched: false,
            reason: "dry_run".to_owned(),
            code: "dry_run",
        },
    }
}

/// Phase 1a entry point, called from `apps/larp` after the settings hooks
/// are placed and before the title runs: verifies the asked plan's site
/// bytes against the mapped title image (read-only), logs the
/// `LARP_RR_RAW_TITLE` verdict and hands the host a refused report
/// (`phase1a_not_yet_armed`). Real placement lands with the host raw
/// pipeline in Phase 1b+.
pub fn verify_at_boot(base: usize) {
    let asked = asked_at_boot();
    note_telemetry(asked.requested, asked.probe);
    if !asked.requested {
        refuse(asked.title, asked.requested, "rr_raw_unset", hand_to_host);
        return;
    }
    let backend = startup_backend(crate::settings::boot_upscaler());
    let mode = match boot_mode(asked.title, asked.requested, backend) {
        Ok(mode) => mode,
        Err(reason) => {
            refuse(asked.title, asked.requested, reason, hand_to_host);
            return;
        }
    };
    verify_mode(base, mode, crate::settings::applied());
}

/// One section of a PE image: virtual address, virtual size, file pointer, raw size.
type Section = (u32, u32, u32, u32);

/// The file offset of `rva` in an image with `sections`, if it lies in one.
fn file_offset(sections: &[Section], rva: usize) -> Option<u64> {
    let rva = u32::try_from(rva).ok()?;
    sections.iter().find_map(|&(vaddr, vsize, rawptr, rawsize)| {
        (rva >= vaddr && rva - vaddr < vsize.max(rawsize)).then(|| u64::from(rawptr) + u64::from(rva - vaddr))
    })
}

/// The bytes at `rva` in the title image file `path`, as the image held them
/// before any hook: the file's section table maps the address, then the
/// asked range is read from it.
fn original_at(path: &std::path::Path, rva: usize, len: usize) -> Option<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).ok()?;
    let mut dos = [0u8; 0x40];
    file.read_exact(&mut dos).ok()?;
    let e_lfanew = u32::from_le_bytes(dos[0x3c..0x40].try_into().ok()?) as u64;
    file.seek(SeekFrom::Start(e_lfanew)).ok()?;
    let mut pe = [0u8; 4 + 20];
    file.read_exact(&mut pe).ok()?;
    let sections = u16::from_le_bytes(pe[6..8].try_into().ok()?) as usize;
    let opt_size = u16::from_le_bytes(pe[20..22].try_into().ok()?) as u64;
    file.seek(SeekFrom::Start(e_lfanew + 24 + opt_size)).ok()?;
    let mut table = vec![0u8; sections * 40];
    file.read_exact(&mut table).ok()?;
    let sections: Vec<Section> = table
        .chunks_exact(40)
        .map(|s| {
            let word = |at: usize| u32::from_le_bytes(s[at..at + 4].try_into().unwrap());
            (word(12), word(8), word(20), word(16))
        })
        .collect();
    let offset = file_offset(&sections, rva)?;
    file.seek(SeekFrom::Start(offset)).ok()?;
    let mut bytes = vec![0u8; len];
    file.read_exact(&mut bytes).ok()?;
    Some(bytes)
}

/// The image file this boot was mapped from (for the original-bytes check).
fn image_file(base: usize) -> Option<std::path::PathBuf> {
    crate::runtime::image_path(base)
}

fn verify_mode(base: usize, mode: TitleMode, settings_hooked: bool) {
    BASE.store(base, Relaxed);
    let sites = plan(mode);
    // Beer mode waives the reset hook (LMB's rule); Hooks/Full need the
    // `rtultra` reset hook, which lands in Phase 1b+, so they refuse here.
    let reset_hooked = !hooked_mode(mode);
    let outcome = match refusal(base, settings_hooked, reset_hooked) {
        Some(reason) => ArmOutcome::refused(reason),
        None => {
            let path = image_file(base);
            let mut notes: Vec<String> = Vec::new();
            // SAFETY: `base` is the mapped title image and no title thread
            // runs yet; the reads stay inside its sections (the site RVAs
            // were verified against the image file).
            let matched = sites
                .iter()
                .map(|s| {
                    let live = unsafe { std::slice::from_raw_parts((base + s.rva) as *const u8, s.expect.len()) };
                    if live == s.expect {
                        return true;
                    }
                    if s.place != Place::Check {
                        return false;
                    }
                    let original = path.as_deref().and_then(|p| original_at(p, s.rva, s.expect.len()));
                    let from_file = original.as_deref() == Some(s.expect);
                    notes.push(format!(
                        "LARP_RR_RAW_TITLE_NOTE site={} live_patched=1 disk_original={}",
                        s.name,
                        u8::from(from_file)
                    ));
                    from_file
                })
                .collect();
            for note in &notes {
                tracing::info!("{note}");
            }
            dry_outcome(&sites, matched)
        }
    };
    log_arm(mode, &sites, &outcome);
    // Nothing was placed, so the host must not arm: hand it the refusal.
    hand_to_host(ArmOutcome::refused("phase1a_not_yet_armed").report(mode, &[]));
}


#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    fn site(name: &'static str, rva: usize, expect: &'static [u8]) -> Site {
        Site { name, beer_site: 1, rva, expect, place: Place::Check }
    }

    #[test]
    fn plan_sizes() {
        assert_eq!(plan(TitleMode::Off).len(), 0);
        assert_eq!(plan(TitleMode::Beer).len(), 14);
        assert_eq!(plan(TitleMode::Hooks).len(), 20);
        assert_eq!(plan(TitleMode::Full).len(), 20);
    }

    #[test]
    fn title_and_probe_parsing() {
        assert_eq!(parse_title_mode(None), TitleMode::Off);
        assert_eq!(parse_title_mode(Some(" beer ")), TitleMode::Beer);
        assert_eq!(parse_title_mode(Some("FULL")), TitleMode::Full);
        assert_eq!(parse_title_mode(Some("bogus")), TitleMode::Off);
        assert_eq!(parse_probe_mode(Some("1")), ProbeMode::Dense);
        assert_eq!(parse_probe_mode(Some("sparse")), ProbeMode::Sparse);
        assert_eq!(parse_probe_mode(Some("bogus")), ProbeMode::Off);
    }

    #[test]
    fn dry_run_report_counts_all_beer_sites() {
        let sites = plan(TitleMode::Beer);
        let outcome = ArmOutcome {
            matched: vec![true; sites.len()],
            placed: vec![false; sites.len()],
            ok: false,
            partly_patched: false,
            reason: "dry_run".to_owned(),
            code: "dry_run",
        };
        let report = outcome.report(TitleMode::Beer, &sites);
        assert_eq!(report.sites, larp_gpu::rrraw::ArmReport::ALL_SITES);
        assert_eq!(outcome.sites_mask(&sites), larp_gpu::rrraw::ArmReport::ALL_SITES);
        let line = arm_line(TitleMode::Beer, &sites, &outcome);
        assert_eq!(
            line,
            "LARP_RR_RAW_TITLE mode=beer ok=0 sites=1111111 hooks=00 stubs=00 held=none reason=dry_run"
        );
    }

    #[test]
    fn arm_sites_places_when_all_match() {
        let expect_a: &[u8] = &[0xaa, 0xbb];
        let expect_b: &[u8] = &[0xcc];
        let sites = [site("a", 0, expect_a), site("b", 4, expect_b)];
        let image: RefCell<Vec<u8>> = RefCell::new(vec![0xaa, 0xbb, 0, 0, 0xcc, 0, 0, 0]);
        let placed = RefCell::new(Vec::new());
        let outcome = unsafe {
            arm_sites(
                &sites,
                |rva| image.borrow().as_ptr() as usize + rva,
                |_, live| live.to_vec(),
                |s, _| {
                    placed.borrow_mut().push(s.name);
                    Ok(())
                },
                |_, _, _| Ok(()),
            )
        };
        assert!(outcome.ok);
        assert_eq!(placed.borrow().as_slice(), ["a", "b"]);
    }

    #[test]
    fn arm_sites_refuses_before_placing_on_mismatch() {
        let expect_a: &[u8] = &[0xaa];
        let expect_b: &[u8] = &[0xcc];
        let sites = [site("a", 0, expect_a), site("b", 4, expect_b)];
        let image: RefCell<Vec<u8>> = RefCell::new(vec![0xaa, 0, 0, 0, 0xdd, 0, 0, 0]);
        let placed = RefCell::new(Vec::new());
        let outcome = unsafe {
            arm_sites(
                &sites,
                |rva| image.borrow().as_ptr() as usize + rva,
                |_, live| live.to_vec(),
                |s, _| {
                    placed.borrow_mut().push(s.name);
                    Ok(())
                },
                |_, _, _| Ok(()),
            )
        };
        assert!(!outcome.ok);
        assert_eq!(outcome.code, "bytes_differ");
        assert_eq!(outcome.reason, "b_bytes_differ");
        assert!(placed.borrow().is_empty());
    }

    #[test]
    fn arm_sites_undoes_on_place_failure() {
        let expect_a: &[u8] = &[0xaa];
        let expect_b: &[u8] = &[0xbb];
        let sites = [site("a", 0, expect_a), site("b", 2, expect_b)];
        let image: RefCell<Vec<u8>> = RefCell::new(vec![0xaa, 0, 0xbb, 0]);
        let undone = RefCell::new(Vec::new());
        let outcome = unsafe {
            arm_sites(
                &sites,
                |rva| image.borrow().as_ptr() as usize + rva,
                |_, live| live.to_vec(),
                |s, _| if s.name == "b" { Err("nope".to_owned()) } else { Ok(()) },
                |s, _, _| {
                    undone.borrow_mut().push(s.name);
                    Ok(())
                },
            )
        };
        assert!(!outcome.ok);
        assert!(!outcome.partly_patched);
        assert_eq!(undone.borrow().as_slice(), ["a"]);
    }

    #[test]
    fn backend_reasons() {
        assert_eq!(backend_for(None, || true), Err("boot_upscaler_not_rr"));
        assert_eq!(backend_for(Some(larp_gpu::dlss::FSR), || true), Err("boot_upscaler_not_rr"));
        assert_eq!(backend_for(Some(larp_gpu::dlss::DLSS), || false), Err("rr_not_there"));
        assert_eq!(backend_for(Some(larp_gpu::dlss::DLSS), || true), Ok(()));
    }

    #[test]
    fn file_offsets_follow_the_section_table() {
        let sections = [(0x1000, 0x100, 0x400, 0x200), (0x5000, 0x10, 0x800, 0x10)];
        assert_eq!(file_offset(&sections, 0x1000), Some(0x400));
        assert_eq!(file_offset(&sections, 0x1040), Some(0x440));
        assert_eq!(file_offset(&sections, 0x1100), Some(0x500));
        assert_eq!(file_offset(&sections, 0x0fff), None);
        assert_eq!(file_offset(&sections, 0x9000), None);
    }

    #[test]
    fn refusal_order() {
        assert_eq!(refusal(0, false, false), Some("no_image_base"));
        assert_eq!(refusal(1, false, false), Some("settings_hook_missing"));
        assert_eq!(refusal(1, true, false), Some("reset_hook_missing"));
        assert_eq!(refusal(1, true, true), None);
    }
}
