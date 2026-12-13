//! `LARP_RT_ULTRA=crisp|raw` (off by default): the title's own tuning of its
//! ray-traced reflections' denoiser, written over its globals every frame.
//!
//! The map of these globals is sov87's larp-rt-ultra 2.0.0
//! (GPL-3.0-or-later), as larp frontier's `crates/larp-hle/src/rtultra.rs`
//! uses it and its note "what denoisers off actually changes" lists it; the
//! addresses are RVAs of the retail 1.0.2.1 Series build (BLAKE3
//! `b99f876b74d4a77f...`) and of no other.
//!
//! Only the reflections' values are written here. The same note's global
//! illumination values (screen-probe and radiance-cache hysteresis), its
//! ultra tier row and its three fixes for that row are left as the title has
//! them: none of them is reached at the title's default global illumination
//! quality.
//!
//! - `crisp`: the denoiser on with two spatial passes in place of the
//!   title's, a shorter temporal ramp and a higher least history blend:
//!   sharper reflections that follow changes sooner, with more grain.
//! - `raw`: the denoiser off, one sample: what a ray reconstruction pass
//!   wants as its input. Grainy without one.
//!
//! Both also raise the least roughness and the trace distances
//! (`LARP_RT_ULTRA_TRACE=<factor>`, 1.5; 1 leaves the title's distances).
//!
//! The title's time cycle and its reflection reset write some of these
//! again, so they are written at the end of every in-game tick and as the
//! render thread begins a frame ([`frame`]), each only where it differs.
//! Before the title runs the values whose retail contents are known are
//! compared with them; if one differs nothing is ever written.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The build the addresses are of (the first 16 hex digits of its BLAKE3).
const BUILD: &str = "b99f876b74d4a77f";

/// Reflection denoiser on or off (u8).
const DENOISER: usize = 0x06B4_DF28;
/// Its spatial filter passes (i32).
const SPATIAL_PASSES: usize = 0x06B4_E030;
/// Its two sample caps (i32 each).
const SAMPLE_CAPS: [usize; 2] = [0x06B4_DF18, 0x06B4_DF1C];
/// Temporal accumulation ramp (f32, retail 8.0).
const RAMP: usize = 0x06B4_DF48;
/// Least history blend (f32, retail 0.05).
const MIN_BLEND: usize = 0x06B4_DF40;
/// Least alpha squared, the roughness floor (two f32, retail 0.025, 0.05).
const MIN_ALPHA: usize = 0x06B4_DF00;
/// Trace distances (four f32, retail 75, 150, 75, 75).
const TRACE: usize = 0x06B4_E010;

const STOCK_RAMP: f32 = 8.0;
const STOCK_MIN_BLEND: f32 = 0.05;
const STOCK_MIN_ALPHA: [f32; 2] = [0.025, 0.05];
const STOCK_TRACE: [f32; 4] = [75.0, 150.0, 75.0, 75.0];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Preset {
    Crisp,
    Raw,
}

/// What a preset writes.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Values {
    denoiser: u8,
    spatial_passes: i32,
    sample_caps: [i32; 2],
    ramp: f32,
    min_blend: f32,
    min_alpha: [f32; 2],
    trace: [f32; 4],
}

/// `LARP_RT_ULTRA`'s preset: `crisp`, `raw`; anything else (unset, `off`,
/// `0`) is none.
fn preset(text: Option<&str>) -> Option<Preset> {
    match text?.trim().to_ascii_lowercase().as_str() {
        "crisp" => Some(Preset::Crisp),
        "raw" => Some(Preset::Raw),
        _ => None,
    }
}

/// `LARP_RT_ULTRA_TRACE`'s factor on the trace distances: 1 to 4, else 1.5.
fn trace_factor(text: Option<&str>) -> f32 {
    text.and_then(|t| t.trim().parse::<f32>().ok()).filter(|f| (1.0..=4.0).contains(f)).unwrap_or(1.5)
}

/// The values of `preset` from the retail ones, the trace distances
/// scaled by `trace`.
fn values(preset: Preset, trace: f32) -> Values {
    let (denoiser, spatial_passes, sample_cap, ramp, min_blend, alpha) = match preset {
        Preset::Crisp => (1, 2, 2, 3.0, 0.15, 2.0),
        Preset::Raw => (0, 0, 1, 1.5, 0.30, 4.0),
    };
    Values {
        denoiser,
        spatial_passes,
        sample_caps: [sample_cap; 2],
        ramp,
        min_blend,
        min_alpha: STOCK_MIN_ALPHA.map(|a| (a * alpha).clamp(0.005, 0.5)),
        trace: STOCK_TRACE.map(|d| (d * trace).clamp(50.0, 600.0)),
    }
}

struct Live {
    base: usize,
    values: Values,
    ab: Option<Ab>,
}

/// `LARP_RT_ULTRA_AB=<seconds>` (10 to 600; a measurement, not a way to
/// play): the values change by themselves every that many seconds, in turn
/// the title's own, the preset with the title's trace distances, and the
/// preset as asked for, and the frames the render thread began under each
/// are counted (not those of a turn's first [`AB_SETTLE`] seconds), so one
/// stay at one place compares the three.
struct Ab {
    secs: u64,
    started: std::time::Instant,
    /// What each turn writes; the first is what the image had.
    turns: [Values; 3],
}

const AB_NAMES: [&str; 3] = ["the game's own", "preset, the game's trace distances", "preset as asked for"];
/// Seconds of a turn whose frames are not counted (the history settles).
const AB_SETTLE: u64 = 4;
/// The turn the values were last changed for (none yet: `u64::MAX`).
static AB_TURN: AtomicU64 = AtomicU64::new(u64::MAX);
/// Frames begun in the counted part of the turn.
static AB_FRAMES: AtomicU64 = AtomicU64::new(0);
/// Per kind of turn: frames and seconds counted in the turns that ended.
static AB_TOTAL: [[AtomicU64; 2]; 3] = [const { [const { AtomicU64::new(0) }; 2] }; 3];

impl Ab {
    /// The turn now and the seconds into it.
    fn now(&self) -> (u64, u64) {
        let s = self.started.elapsed().as_secs();
        (s / self.secs, s % self.secs)
    }

    /// The values to write now, if any: the title's own are written in a
    /// turn's first second alone, after which the title has them to itself.
    /// Ends the turn before, with its count, when a new one has begun.
    fn values(&self) -> Option<&Values> {
        let (turn, into) = self.now();
        let was = AB_TURN.swap(turn, Ordering::Relaxed);
        if was != turn {
            let frames = AB_FRAMES.swap(0, Ordering::Relaxed);
            if was != u64::MAX && was + 1 == turn {
                let kind = (was % 3) as usize;
                let counted = self.secs - AB_SETTLE;
                AB_TOTAL[kind][0].fetch_add(frames, Ordering::Relaxed);
                AB_TOTAL[kind][1].fetch_add(counted, Ordering::Relaxed);
                let all = AB_TOTAL.each_ref().map(|[f, s]| {
                    let s = s.load(Ordering::Relaxed);
                    if s == 0 { 0.0 } else { f.load(Ordering::Relaxed) as f64 / s as f64 }
                });
                tracing::info!(
                    "reflection tuning A/B: {:.2} fps with {} ({counted} s); so far: {:.2} fps {}, {:.2} fps {}, {:.2} fps {}",
                    frames as f64 / counted as f64,
                    AB_NAMES[kind],
                    all[0],
                    AB_NAMES[0],
                    all[1],
                    AB_NAMES[1],
                    all[2],
                    AB_NAMES[2],
                );
            }
        }
        let kind = (turn % 3) as usize;
        (kind != 0 || into == 0).then(|| &self.turns[kind])
    }
}

/// `LARP_RT_ULTRA_AB`'s seconds per turn: 10 to 600, else none.
fn ab_seconds(text: Option<&str>) -> Option<u64> {
    text.and_then(|t| t.trim().parse::<u64>().ok()).filter(|s| (10..=600).contains(s))
}

static LIVE: OnceLock<Live> = OnceLock::new();

/// Reads a `T` of the title's image at `base + rva`.
///
/// # Safety
/// `base` is the mapped image of [`BUILD`], whose data holds a `T` there.
unsafe fn read<T: Copy>(base: usize, rva: usize) -> T {
    // SAFETY: the caller's.
    unsafe { ((base + rva) as *const T).read_volatile() }
}

/// Writes `value` at `base + rva` if what is there differs.
///
/// # Safety
/// As [`read`]; the title's data is writable.
unsafe fn write<T: Copy + PartialEq>(base: usize, rva: usize, value: T) {
    // SAFETY: the caller's.
    unsafe {
        let at = (base + rva) as *mut T;
        if at.read_volatile() != value {
            at.write_volatile(value);
        }
    }
}

/// Reads `LARP_RT_ULTRA` and, for the build the addresses are of with its
/// retail values in place, arms [`frame`]. Call before the title runs, with
/// its image mapped at `base`.
pub fn install(blake3_hex: &str, base: usize) {
    let Some(preset) = preset(std::env::var("LARP_RT_ULTRA").ok().as_deref()) else {
        return;
    };
    if !blake3_hex.starts_with(BUILD) {
        tracing::warn!("reflection tuning (LARP_RT_ULTRA): not used, its addresses are of build {BUILD}, not this one");
        return;
    }
    // SAFETY: the image of the build the addresses are of, mapped at `base`;
    // no title thread runs yet, so its data is as the image has it.
    let (ramp, min_blend, min_alpha, trace) = unsafe {
        (
            read::<f32>(base, RAMP),
            read::<f32>(base, MIN_BLEND),
            read::<[f32; 2]>(base, MIN_ALPHA),
            read::<[f32; 4]>(base, TRACE),
        )
    };
    if (ramp, min_blend, min_alpha, trace) != (STOCK_RAMP, STOCK_MIN_BLEND, STOCK_MIN_ALPHA, STOCK_TRACE) {
        tracing::warn!(
            ramp,
            min_blend,
            ?min_alpha,
            ?trace,
            "reflection tuning (LARP_RT_ULTRA): not used, the title's values are not the retail ones"
        );
        return;
    }
    // The values nobody recorded for the retail build, as the image has them.
    // SAFETY: as above.
    let (denoiser, spatial_passes, caps) = unsafe {
        (
            read::<u8>(base, DENOISER),
            read::<i32>(base, SPATIAL_PASSES),
            [read::<i32>(base, SAMPLE_CAPS[0]), read::<i32>(base, SAMPLE_CAPS[1])],
        )
    };
    let factor = trace_factor(std::env::var("LARP_RT_ULTRA_TRACE").ok().as_deref());
    let values = values(preset, factor);
    tracing::info!(
        ?preset,
        trace_factor = factor,
        "reflection tuning (LARP_RT_ULTRA): on; the image has denoiser {denoiser}, spatial passes {spatial_passes}, sample \
         caps {caps:?}; written every frame: {values:?}"
    );
    let ab = ab_seconds(std::env::var("LARP_RT_ULTRA_AB").ok().as_deref()).map(|secs| {
        tracing::info!("reflection tuning A/B (LARP_RT_ULTRA_AB): the values change every {secs} s: {AB_NAMES:?}");
        let own = Values {
            denoiser,
            spatial_passes,
            sample_caps: caps,
            ramp: STOCK_RAMP,
            min_blend: STOCK_MIN_BLEND,
            min_alpha: STOCK_MIN_ALPHA,
            trace: STOCK_TRACE,
        };
        Ab { secs, started: std::time::Instant::now(), turns: [own, self::values(preset, 1.0), values] }
    });
    let _ = LIVE.set(Live { base, values, ab });
}

/// Writes the preset's values where the title's differ: at the end of an
/// in-game tick and as the render thread begins a frame.
#[inline]
pub fn frame() {
    let Some(live) = LIVE.get() else { return };
    let v = match &live.ab {
        Some(ab) => match ab.values() {
            Some(v) => v,
            None => return,
        },
        None => &live.values,
    };
    let base = live.base;
    // SAFETY: `install` checked the build and its retail values; the title's
    // data is writable, and each value is one the title's own code stores
    // whole.
    unsafe {
        write(base, DENOISER, v.denoiser);
        write(base, SPATIAL_PASSES, v.spatial_passes);
        for (cap, most) in SAMPLE_CAPS.into_iter().zip(v.sample_caps) {
            write(base, cap, most);
        }
        write(base, RAMP, v.ramp);
        write(base, MIN_BLEND, v.min_blend);
        for (i, a) in v.min_alpha.into_iter().enumerate() {
            write(base, MIN_ALPHA + 4 * i, a);
        }
        for (i, d) in v.trace.into_iter().enumerate() {
            write(base, TRACE + 4 * i, d);
        }
    }
}

/// [`frame`] as the render thread begins a frame, which an A/B run counts.
#[inline]
pub fn render_frame() {
    if let Some(Live { ab: Some(ab), .. }) = LIVE.get()
        && ab.now().1 >= AB_SETTLE
    {
        AB_FRAMES.fetch_add(1, Ordering::Relaxed);
    }
    frame();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rt_tuning_presets_parse() {
        assert_eq!(preset(None), None);
        assert_eq!(preset(Some("off")), None);
        assert_eq!(preset(Some("0")), None);
        assert_eq!(preset(Some(" Crisp ")), Some(Preset::Crisp));
        assert_eq!(preset(Some("RAW")), Some(Preset::Raw));
    }

    #[test]
    fn rt_tuning_ab_seconds_are_bounded() {
        assert_eq!(ab_seconds(None), None);
        assert_eq!(ab_seconds(Some("5")), None);
        assert_eq!(ab_seconds(Some(" 30 ")), Some(30));
        assert_eq!(ab_seconds(Some("601")), None);
    }

    #[test]
    fn rt_tuning_trace_factor_is_bounded() {
        assert_eq!(trace_factor(None), 1.5);
        assert_eq!(trace_factor(Some("1")), 1.0);
        assert_eq!(trace_factor(Some("2.5")), 2.5);
        assert_eq!(trace_factor(Some("0.5")), 1.5);
        assert_eq!(trace_factor(Some("9")), 1.5);
        assert_eq!(trace_factor(Some("x")), 1.5);
    }

    #[test]
    fn rt_tuning_values_are_the_notes() {
        let crisp = values(Preset::Crisp, 1.5);
        assert_eq!((crisp.denoiser, crisp.spatial_passes, crisp.sample_caps), (1, 2, [2, 2]));
        assert_eq!((crisp.ramp, crisp.min_blend), (3.0, 0.15));
        assert_eq!(crisp.min_alpha, [0.05, 0.1]);
        assert_eq!(crisp.trace, [112.5, 225.0, 112.5, 112.5]);
        let raw = values(Preset::Raw, 1.0);
        assert_eq!((raw.denoiser, raw.spatial_passes, raw.sample_caps), (0, 0, [1, 1]));
        assert_eq!((raw.ramp, raw.min_blend), (1.5, 0.30));
        assert_eq!(raw.min_alpha, [0.1, 0.2]);
        assert_eq!(raw.trace, STOCK_TRACE);
        // The clamps: a factor of 4 on 150 stays at 600.
        assert_eq!(values(Preset::Raw, 4.0).trace, [300.0, 600.0, 300.0, 300.0]);
    }
}
