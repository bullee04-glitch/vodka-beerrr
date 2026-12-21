//! Beer RR (raw reflections) state layer, ported from larp-more-better
//! v0.8.1 (GPL-3.0-or-later; Beer lineage via Beer by Foxhound). Phase 0
//! carried the environment parsing, keep-mask guards and title-mode
//! vocabulary; Phase 1a adds the boot arm decision (`arm`, handed from the
//! title-state owner in `larp-hle::rrtitle`). The pipeline/draw/dlss
//! integration (Chain, ledger, tokens) lands in later Phase 1 steps.
//! Nothing here changes behavior while `LARP_RR_RAW` is unset.

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::OnceLock;

pub const DEFAULT_KEEP: u16 = 0x444;
pub const KEEP_BITS: u16 = 0xfff;

pub const OPAQUE: u64 = 0xfd83_93c7_f4e0_e3da;
pub const WATER: u64 = 0x0494_59e0_c78e_0d50;
pub const WATER_SSR: u64 = 0x1127_6d0c_8bbe_180a;
pub const CULL: u64 = 0x03e3_e267_83a5_799b;
pub const MATERIAL: u64 = 0xf0c9_1b4d_2578_f5bf;
pub const PROGRAMS: [u64; 5] = [OPAQUE, WATER, WATER_SSR, CULL, MATERIAL];

// More programs the raw chain knows by hash (larp-more-better v0.8.1,
// GPL-3.0-or-later).
pub const RESOLVE: u64 = 0x4031_c6c0_5fa7_ec48;
pub const WATER_RESOLVE: u64 = 0x441c_0b39_40dd_fa2d;
pub const ALPHA_RESOLVE: u64 = 0x1069_ceb5_74bc_92ca;
pub const SSR_VARIANT: u64 = 0x7168_dd78_1ca7_efb9;
pub const COMPUTE_TRACE: u64 = 0x6338_1c32_50b2_87fa;
pub const SPATIAL_FILTER: u64 = 0xff6f_df23_ce0b_9048;
pub const STOCK_ONLY: [u64; 6] = [
    0x7188_3e40_620a_567a,
    0x6547_aeee_f562_cc81,
    0xac0a_990d_1e41_00f9,
    0x3499_2f2b_65a7_89a5,
    0x6fad_2980_c277_4c90,
    0xdce0_85c0_7b94_14b6,
];

/// The bit of one of the five programs in the row masks: its place in `PROGRAMS`, zero for any other program.
pub const fn program_bit(program: u64) -> u8 {
    let mut index = 0;
    while index < PROGRAMS.len() {
        if PROGRAMS[index] == program {
            return 1 << index;
        }
        index += 1;
    }
    0
}

/// What a compute program means to the raw chain when it dispatches
/// (larp-more-better v0.8.1, GPL-3.0-or-later).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Prepass,
    Cull,
    Resolve,
    Water,
    Alpha,
    StockOnly,
    SsrVariant,
    ComputeTrace,
    ComputeForm,
    Sibling,
}

/// Whether this boot runs the Beer path (raw on every frame, never asking).
pub(crate) fn boot_mode() -> bool {
    beer_boot()
}

/// Whether this boot runs the Beer path with surface guides
/// (larp-more-better v0.8.1, GPL-3.0-or-later).
pub(crate) fn boot_surfaces() -> bool {
    boot_mode() && boot_knobs_pub().guides
}

/// The Beer generation of this boot, bumped on every reset that asks for one
/// (larp-more-better v0.8.1, GPL-3.0-or-later). VODKA GAP: the Beer frame
/// books are not ported, so it stays 0.
pub(crate) fn boot_generation() -> u64 {
    0
}

/// The role of `program` among the raw chain's programs, with `stock_only`
/// programs kept stock (larp-more-better v0.8.1, GPL-3.0-or-later).
pub fn role_in(program: u64, stock_only: &[u64]) -> Option<Role> {
    if stock_only.contains(&program) {
        return Some(Role::StockOnly);
    }
    match program {
        OPAQUE => Some(Role::Prepass),
        CULL => Some(Role::Cull),
        RESOLVE => Some(Role::Resolve),
        WATER_RESOLVE => Some(Role::Water),
        ALPHA_RESOLVE => Some(Role::Alpha),
        SSR_VARIANT => Some(Role::SsrVariant),
        COMPUTE_TRACE => Some(Role::ComputeTrace),
        SPATIAL_FILTER => Some(Role::ComputeForm),
        other if PROGRAMS.contains(&other) => Some(Role::Sibling),
        _ => None,
    }
}

/// What the program with this hash means to the raw chain; none on an
/// unarmed boot and for every other program.
pub fn role_of(program: u64) -> Option<Role> {
    if !armed() {
        return None;
    }
    role_in(program, &STOCK_ONLY)
}

/// How the title drives the raw state on this boot: `Hooks` asks `issue_token` once per frame and obeys it, `Full` asks and
/// stays stock whatever the answer, `Beer` is raw on every frame and never asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleMode {
    Hooks,
    Full,
    Beer,
}

impl TitleMode {
    const ALL: [Self; 3] = [Self::Hooks, Self::Full, Self::Beer];

    /// The hook bits a complete report of this mode carries: both where the title asks per frame, none where it never asks.
    pub const fn hooks(self) -> u8 {
        match self {
            Self::Hooks | Self::Full => ArmReport::ALL_HOOKS,
            Self::Beer => 0,
        }
    }
}

impl fmt::Display for TitleMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Hooks => "hooks",
            Self::Full => "full",
            Self::Beer => "beer",
        })
    }
}

/// What the title-state owner checked and placed for a raw boot: one bit per matched site
/// (bit 0 is site 1), one bit per placed hook (bit 0 the frame hook, bit 1 the tracing stub) and the title mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArmReport {
    pub sites: u8,
    pub hooks: u8,
    pub title: TitleMode,
    pub reason: &'static str,
}

impl ArmReport {
    pub const ALL_SITES: u8 = 0x7f;
    pub const ALL_HOOKS: u8 = 0b11;

    /// Whether every site matched and the placed hooks are exactly those of the title mode.
    pub fn complete(&self) -> bool {
        self.sites == Self::ALL_SITES && self.hooks == self.title.hooks()
    }

    fn bits(self) -> u32 {
        u32::from(self.sites) | u32::from(self.hooks) << 8 | (self.title as u32) << 16
    }

    fn from_bits(bits: u32) -> Self {
        let title = TitleMode::ALL.into_iter().find(|title| *title as u32 == bits >> 16).unwrap_or(TitleMode::Hooks);
        Self { sites: bits as u8, hooks: (bits >> 8) as u8, title, reason: "ok" }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Off,
    Arm,
    Wanted,
}

pub fn parse_mode(value: Option<&str>) -> Mode {
    match value.map(str::trim) {
        Some("1") => Mode::Wanted,
        Some(text) if text.eq_ignore_ascii_case("arm") => Mode::Arm,
        _ => Mode::Off,
    }
}

/// The title mode for this boot (`LARP_RR_RAW_TITLE`). Mirrors LMB's
/// `rrtitle::parse_title_mode` followed by `asked_mode`: explicit
/// `beer`/`full`/`hooks` win; `off`/`0`/empty/unrecognized leave the title
/// off, which becomes `Beer` when raw is asked for (`LARP_RR_RAW=1`/`arm`)
/// and `Hooks` otherwise.
pub fn title_mode() -> TitleMode {
    static MODE: OnceLock<TitleMode> = OnceLock::new();
    *MODE.get_or_init(|| {
        parse_title_env(std::env::var("LARP_RR_RAW_TITLE").ok().as_deref()).unwrap_or_else(|| {
            if requested() {
                TitleMode::Beer
            } else {
                TitleMode::Hooks
            }
        })
    })
}

fn parse_title_env(value: Option<&str>) -> Option<TitleMode> {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("" | "0" | "off") => None,
        Some("beer") => Some(TitleMode::Beer),
        Some("hooks") => Some(TitleMode::Hooks),
        Some("full") => Some(TitleMode::Full),
        Some(other) => {
            tracing::warn!("LARP_RR_RAW_TITLE={other}: expected beer, hooks or full; leaving off");
            None
        }
    }
}

/// Why a keep mask cannot be used.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeepError {
    NotHex12,
    AllZero,
    NeedsDiagnostics,
}

impl fmt::Display for KeepError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::NotHex12 => "not_12_bit_hex",
            Self::AllZero => "all_zero",
            Self::NeedsDiagnostics => "needs_diagnostics_build",
        })
    }
}

pub fn parse_keep(text: &str) -> Result<u16, KeepError> {
    let text = text.trim();
    let digits = text.strip_prefix("0x").or_else(|| text.strip_prefix("0X")).unwrap_or(text);
    if digits.is_empty() || digits.len() > 3 || !digits.bytes().all(|digit| digit.is_ascii_hexdigit()) {
        return Err(KeepError::NotHex12);
    }
    match u16::from_str_radix(digits, 16) {
        Ok(0) => Err(KeepError::AllZero),
        Ok(mask) => Ok(mask & KEEP_BITS),
        Err(_) => Err(KeepError::NotHex12),
    }
}

/// A deliberate failure for a negative control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    Energy,
    Tint,
    Stamp,
    Sibling { prefix: u64, digits: u32 },
}

pub fn parse_fault(text: &str) -> Option<Fault> {
    match text.trim() {
        "energy" => Some(Fault::Energy),
        "tint" => Some(Fault::Tint),
        "stamp" => Some(Fault::Stamp),
        other => {
            let hex = other.strip_prefix("sibling:")?;
            let digits = u32::try_from(hex.len()).ok().filter(|digits| (1..=16).contains(digits))?;
            let prefix = u64::from_str_radix(hex, 16).ok().filter(|_| hex.bytes().all(|b| b.is_ascii_hexdigit()))?;
            Some(Fault::Sibling { prefix, digits })
        }
    }
}

pub fn parse_guides(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "surfaces" => Some(true),
        "off" | "none" | "0" | "false" => Some(false),
        _ => None,
    }
}

pub fn parse_switch(text: &str) -> Option<bool> {
    match text.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// The per-frame settings every raw consumer reads from the token, so one frame never mixes two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Knobs {
    pub keep: u16,
    pub guides: bool,
    pub specmv: bool,
}

impl Knobs {
    pub const BOOT: Self = Self { keep: DEFAULT_KEEP, guides: true, specmv: false };

    pub fn from_env(diagnostics: bool, keep: Option<&str>, guides: Option<&str>, specmv: Option<&str>) -> (Self, Option<KeepError>) {
        // Adaptation: LMB resolves the guide policy through
        // `guides::surfaces::boot_guide_policy(true, asked) == Surfaces`;
        // with a default of surfaces that is exactly this parse.
        let guides = parse_guides(guides.unwrap_or("surfaces")).unwrap_or(true);
        let asked = keep.map(parse_keep);
        if !diagnostics {
            let refused = match asked {
                Some(Ok(mask)) if mask != Self::BOOT.keep => Some(KeepError::NeedsDiagnostics),
                Some(Err(why)) => Some(why),
                _ => None,
            };
            return (Self { guides, ..Self::BOOT }, refused);
        }
        let knobs = Self {
            keep: asked.and_then(Result::ok).unwrap_or(Self::BOOT.keep),
            guides,
            specmv: specmv.and_then(parse_switch).unwrap_or(Self::BOOT.specmv),
        };
        (knobs, asked.and_then(Result::err))
    }
}

/// The stock-or-raw decision for one title frame, keyed by the title's reflection frame counter.
/// Verbatim from LMB's `rrraw::state::Token`; the token ring that issues it lands in Phase 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    pub title_frame: u32,
    pub serial: u16,
    pub raw: bool,
    pub issued: bool,
    pub knobs: Knobs,
}

impl Token {
    pub const STOCK: Self = Self { title_frame: 0, serial: 0, raw: false, issued: false, knobs: Knobs { keep: 0, guides: false, specmv: false } };

    pub fn pack(self) -> u64 {
        u64::from(self.title_frame)
            | u64::from(self.serial) << 32
            | u64::from(self.knobs.keep & KEEP_BITS) << 48
            | u64::from(self.knobs.guides) << 60
            | u64::from(self.knobs.specmv) << 61
            | u64::from(self.raw) << 62
            | u64::from(self.issued) << 63
    }

    pub fn unpack(word: u64) -> Self {
        Self {
            title_frame: word as u32,
            serial: (word >> 32) as u16,
            raw: word >> 62 & 1 == 1,
            issued: word >> 63 == 1,
            knobs: Knobs { keep: (word >> 48) as u16 & KEEP_BITS, guides: word >> 60 & 1 == 1, specmv: word >> 61 & 1 == 1 },
        }
    }
}

static ARMED: AtomicBool = AtomicBool::new(false);
static ARM_DECIDED: AtomicBool = AtomicBool::new(false);
static ARM_BITS: AtomicU32 = AtomicU32::new(0);
static BEER_BOOT: AtomicBool = AtomicBool::new(false);

fn mode() -> Mode {
    static MODE: OnceLock<Mode> = OnceLock::new();
    *MODE.get_or_init(|| parse_mode(std::env::var("LARP_RR_RAW").ok().as_deref()))
}

fn boot_knobs() -> Knobs {
    static KNOBS: OnceLock<Knobs> = OnceLock::new();
    *KNOBS.get_or_init(|| {
        let read = |name: &str| std::env::var(name).ok();
        let keep = read("LARP_RR_RAW_KEEP");
        let (knobs, refused) = Knobs::from_env(
            cfg!(feature = "diagnostics"),
            keep.as_deref(),
            read("LARP_RR_RAW_GUIDES").as_deref(),
            read("LARP_RR_RAW_SPECMV").as_deref(),
        );
        if let Some(why) = refused {
            tracing::warn!("{}", keep_refused_line(keep.as_deref().unwrap_or_default(), why, knobs.keep));
        }
        knobs
    })
}

/// The keep mask this boot starts with (`LARP_RR_RAW_KEEP`, else the default).
pub fn boot_keep() -> u16 {
    boot_knobs().keep
}

/// The guide/specmv knobs this boot starts with.
pub fn boot_knobs_pub() -> Knobs {
    boot_knobs()
}

/// Whether `LARP_RR_RAW` asks for an armed boot (`1` or `arm`).
pub fn requested() -> bool {
    mode() != Mode::Off
}

/// Whether this boot is armed: the flag asked for it and the title-state report was complete.
pub fn armed() -> bool {
    ARMED.load(Relaxed)
}

/// Whether this boot armed in Beer mode (raw on every frame, never asks).
pub fn beer_boot() -> bool {
    BEER_BOOT.load(Relaxed)
}

/// Arms the raw state for this boot from the title-state owner's report;
/// false leaves every token stock. Phase 1a adaptation of LMB's `arm`:
/// the decided/armed flags and the `LARP_RR_RAW_ARM` line land now, the
/// Chain/ledger (sibling and host-PSO counts) with the pipeline in Phase 1b+.
pub fn arm(report: ArmReport) -> bool {
    arm_when(requested(), report)
}

fn arm_when(asked: bool, report: ArmReport) -> bool {
    if !asked {
        return false;
    }
    let armed = report.complete();
    let reason = if armed { "ok" } else { report.reason };
    let wanted = wanted_at_boot(mode(), report.title);
    ARM_BITS.store(report.bits(), Relaxed);
    BEER_BOOT.store(armed && report.title == TitleMode::Beer && wanted, Relaxed);
    ARMED.store(armed, Relaxed);
    ARM_DECIDED.store(true, Relaxed);
    tracing::info!("{}", arm_line(armed, report, 0, 0, reason));
    armed
}

fn wanted_at_boot(mode: Mode, title: TitleMode) -> bool {
    match title {
        TitleMode::Hooks => mode == Mode::Wanted,
        TitleMode::Full => false,
        TitleMode::Beer => mode != Mode::Off,
    }
}

/// Whether raw programs and passes are to be made: the flag asked for them and arming has not failed.
pub fn preparing() -> bool {
    requested() && preparing_for(true, armed(), ARM_DECIDED.load(Relaxed))
}

fn preparing_for(requested: bool, armed: bool, arm_decided: bool) -> bool {
    requested && (armed || !arm_decided)
}

/// The app frame id of the token with `serial` (larp-more-better v0.8.1,
/// GPL-3.0-or-later). Adaptation: the Beer frame books this maps through
/// land with the Chain port in a later Phase 1 step, so the serial itself
/// is returned for now.
pub(crate) fn stamp_serial(serial: u16) -> u64 {
    u64::from(serial)
}

/// The recorded evaluate may have started before the previous present:
/// associates the stamp readback with the app frame the command list
/// actually entered (larp-more-better v0.8.1, GPL-3.0-or-later).
/// Adaptation: the Beer frame books this maps through land with the Chain
/// port in a later Phase 1 step, so the serial is returned as recorded.
pub(crate) fn submitted_stamp_serial(serial: u64) -> u64 {
    serial
}

fn keep_refused_line(asked: &str, why: KeepError, used: u16) -> String {
    let asked: String = asked.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect();
    format!("LARP_RR_RAW_KEEP_REFUSED asked={asked} reason={why} keep={used:03x}")
}

fn arm_line(ok: bool, report: ArmReport, siblings: u32, host_pso: u32, reason: &str) -> String {
    format!(
        "LARP_RR_RAW_ARM ok={} sites={:07b} hooks={:02b} title={} siblings={siblings}/5 host_pso={host_pso}/4 reason={}",
        u8::from(ok),
        report.sites & ArmReport::ALL_SITES,
        report.hooks & ArmReport::ALL_HOOKS,
        report.title,
        reason.replace(char::is_whitespace, "_"),
    )
}

/// The boot arm status in LMB's log format: a pre-arm snapshot for the
/// boot log (`arm` itself logs the authoritative line when the owner
/// reports). `reason` is `not_asked` when the flag is unset,
/// `not_yet_armed` before the owner reports, `refused` after a refusing
/// report (the arm line already logged the detail).
pub fn arm_status_line() -> String {
    let bits = ARM_BITS.load(Relaxed);
    let stored = ArmReport::from_bits(bits);
    let report = if ARM_DECIDED.load(Relaxed) {
        stored
    } else {
        ArmReport { sites: 0, hooks: 0, title: title_mode(), reason: "not_asked" }
    };
    let ok = armed() && report.complete();
    let reason = if ok {
        "ok"
    } else if !requested() {
        "not_asked"
    } else if ARM_DECIDED.load(Relaxed) {
        "refused"
    } else {
        "not_yet_armed"
    };
    arm_line(ok, report, 0, 0, reason)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mode_parsing() {
        assert_eq!(parse_mode(Some("1")), Mode::Wanted);
        assert_eq!(parse_mode(Some("arm")), Mode::Arm);
        assert_eq!(parse_mode(Some(" ARM ")), Mode::Arm);
        assert_eq!(parse_mode(Some("0")), Mode::Off);
        assert_eq!(parse_mode(Some("yes")), Mode::Off);
        assert_eq!(parse_mode(None), Mode::Off);
    }

    #[test]
    fn keep_parsing() {
        assert_eq!(parse_keep("444"), Ok(0x444));
        assert_eq!(parse_keep("0x444"), Ok(0x444));
        assert_eq!(parse_keep("0XFFF"), Ok(0xfff));
        assert_eq!(parse_keep("0"), Err(KeepError::AllZero));
        assert_eq!(parse_keep("xyz"), Err(KeepError::NotHex12));
        assert_eq!(parse_keep("1234"), Err(KeepError::NotHex12));
        assert_eq!(parse_keep(""), Err(KeepError::NotHex12));
    }

    #[test]
    fn guides_and_switch_parsing() {
        assert_eq!(parse_guides("surfaces"), Some(true));
        assert_eq!(parse_guides("OFF"), Some(false));
        assert_eq!(parse_guides("none"), Some(false));
        assert_eq!(parse_guides("bogus"), None);
        assert_eq!(parse_switch("1"), Some(true));
        assert_eq!(parse_switch("0"), Some(false));
        assert_eq!(parse_switch("2"), None);
    }

    #[test]
    fn knobs_refuse_custom_keep_without_diagnostics() {
        let (knobs, refused) = Knobs::from_env(false, Some("123"), None, Some("1"));
        assert_eq!(knobs.keep, Knobs::BOOT.keep);
        assert_eq!(refused, Some(KeepError::NeedsDiagnostics));
        assert!(!knobs.specmv);
    }

    #[test]
    fn knobs_accept_default_keep_and_guides_off() {
        let (knobs, refused) = Knobs::from_env(false, Some("444"), Some("off"), None);
        assert_eq!(refused, None);
        assert_eq!(knobs.keep, 0x444);
        assert!(!knobs.guides);
    }

    #[test]
    fn knobs_diagnostics_accept_custom_keep() {
        let (knobs, refused) = Knobs::from_env(true, Some("123"), None, Some("1"));
        assert_eq!(refused, None);
        assert_eq!(knobs.keep, 0x123);
        assert!(knobs.specmv);
    }

    #[test]
    fn title_mode_hook_bits() {
        assert_eq!(TitleMode::Beer.hooks(), 0);
        assert_eq!(TitleMode::Hooks.hooks(), ArmReport::ALL_HOOKS);
        assert_eq!(TitleMode::Full.hooks(), ArmReport::ALL_HOOKS);
        assert_eq!(TitleMode::Beer.to_string(), "beer");
    }

    #[test]
    fn arm_report_roundtrip_and_complete() {
        let report = ArmReport { sites: ArmReport::ALL_SITES, hooks: 0, title: TitleMode::Beer, reason: "ok" };
        assert!(report.complete());
        let back = ArmReport::from_bits(report.bits());
        assert_eq!(back.sites, report.sites);
        assert_eq!(back.hooks, report.hooks);
        assert_eq!(back.title, TitleMode::Beer);
    }

    #[test]
    fn program_bits_are_places() {
        assert_eq!(program_bit(OPAQUE), 1);
        assert_eq!(program_bit(CULL), 8);
        assert_eq!(program_bit(0xdeadbeef), 0);
    }

    #[test]
    fn fault_parsing() {
        assert_eq!(parse_fault("energy"), Some(Fault::Energy));
        assert_eq!(parse_fault("sibling:abcd"), Some(Fault::Sibling { prefix: 0xabcd, digits: 4 }));
        assert_eq!(parse_fault("bogus"), None);
    }

    #[test]
    fn title_env_parsing() {
        assert_eq!(parse_title_env(None), None);
        assert_eq!(parse_title_env(Some("")), None);
        assert_eq!(parse_title_env(Some("0")), None);
        assert_eq!(parse_title_env(Some("OFF")), None);
        assert_eq!(parse_title_env(Some(" beer ")), Some(TitleMode::Beer));
        assert_eq!(parse_title_env(Some("FULL")), Some(TitleMode::Full));
        assert_eq!(parse_title_env(Some("hooks")), Some(TitleMode::Hooks));
    }

    #[test]
    fn wanted_at_boot_modes() {
        assert!(wanted_at_boot(Mode::Wanted, TitleMode::Beer));
        assert!(wanted_at_boot(Mode::Arm, TitleMode::Beer));
        assert!(!wanted_at_boot(Mode::Off, TitleMode::Beer));
        assert!(wanted_at_boot(Mode::Wanted, TitleMode::Hooks));
        assert!(!wanted_at_boot(Mode::Arm, TitleMode::Hooks));
        assert!(!wanted_at_boot(Mode::Wanted, TitleMode::Full));
    }

    #[test]
    fn arm_when_unasked_stays_unarmed() {
        let report = ArmReport { sites: ArmReport::ALL_SITES, hooks: 0, title: TitleMode::Beer, reason: "ok" };
        assert!(!arm_when(false, report));
    }

    #[test]
    fn token_pack_roundtrip() {
        let token = Token {
            title_frame: 0x1234_5678,
            serial: 0x9abc,
            raw: true,
            issued: true,
            knobs: Knobs { keep: 0x444, guides: true, specmv: false },
        };
        assert_eq!(Token::unpack(token.pack()), token);
        assert_eq!(Token::STOCK.pack(), 0);
        assert_eq!(Token::unpack(0), Token::STOCK);
        assert_eq!((token.pack() >> 60) & 1, 1);
        assert_eq!((token.pack() >> 61) & 1, 0);
    }

    #[test]
    fn arm_line_matches_lmb_format() {
        let ok = ArmReport { sites: ArmReport::ALL_SITES, hooks: ArmReport::ALL_HOOKS, title: TitleMode::Hooks, reason: "ok" };
        assert_eq!(
            arm_line(true, ok, 0, 4, "ok"),
            "LARP_RR_RAW_ARM ok=1 sites=1111111 hooks=11 title=hooks siblings=0/5 host_pso=4/4 reason=ok"
        );
        let refused = ArmReport { sites: 0b101_1111, hooks: 0, title: TitleMode::Beer, reason: "site_6_bytes_differ" };
        assert_eq!(
            arm_line(false, refused, 0, 0, "site_6_bytes_differ"),
            "LARP_RR_RAW_ARM ok=0 sites=1011111 hooks=00 title=beer siblings=0/5 host_pso=0/4 reason=site_6_bytes_differ"
        );
    }
}
