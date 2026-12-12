//! Samplers as the host describes them, from the console's sampler
//! description (`CreateSamplerX`), which names the hardware's sampler
//! fields. (Immediate samplers in shader code come decoded with the
//! translation.)

use windows::Win32::Graphics::Direct3D12::*;

/// The fields both forms share.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fields {
    /// Point 0, bilinear 1, anisotropic point 2, anisotropic bilinear 3.
    mag: u32,
    min: u32,
    /// None 0, point 1, linear 2.
    mip: u32,
    /// Plain 0, minimum 1, maximum 2.
    mode: u32,
    /// Host address modes.
    address: [u32; 3],
    anisotropy: u32,
    /// Host comparison function.
    compare: u32,
    min_lod: f32,
    max_lod: f32,
    bias: f32,
    border: [f32; 4],
}

impl Fields {
    fn host(&self) -> D3D12_SAMPLER_DESC {
        let linear = |f: u32| u32::from(f == 1 || f == 3);
        let aniso = self.mag >= 2 || self.min >= 2;
        // The console compares when the instruction says so, with the
        // sampler's function; the host needs a comparison sampler for that.
        // A sampler given a real test (less ... greater-or-equal) is one;
        // never, always and none are plain samplers.
        const LESS: u32 = 2;
        const GREATER_EQUAL: u32 = 7;
        let compares = (LESS..=GREATER_EQUAL).contains(&self.compare);
        let reduction = match self.mode {
            1 => 2,
            2 => 3,
            _ => u32::from(compares),
        };
        let filter = if aniso {
            0x55
        } else {
            linear(self.min) << 4 | linear(self.mag) << 2 | u32::from(self.mip == 2)
        };
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER((reduction << 7 | filter) as i32),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(self.address[0] as i32),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(self.address[1] as i32),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(self.address[2] as i32),
            MipLODBias: self.bias,
            MaxAnisotropy: if aniso {
                self.anisotropy.clamp(1, 16)
            } else {
                1
            },
            ComparisonFunc: D3D12_COMPARISON_FUNC(self.compare.max(1) as i32),
            BorderColor: self.border,
            MinLOD: self.min_lod,
            // Without a mip filter the console samples mip 0 only.
            MaxLOD: if self.mip == 0 {
                self.min_lod
            } else {
                self.max_lod
            },
        }
    }
}

/// The host's level bias for the console description's two, its LOD bias
/// (word 11) and its secondary LOD bias (word 12): their sum, within what
/// the host takes.
///
/// The console's sampler has both: `LOD_BIAS` (bits 0-13 of word 2, signed
/// 5.8) and `LOD_BIAS_SEC` (bits 14-19, signed 1.4), each added to the
/// computed level. The second holds no more than -2 to 1.9375, so a larger
/// one stops there as the hardware's field does. A word that is no number
/// is no bias.
fn level_bias(first: f32, second: f32) -> f32 {
    /// `LOD_BIAS_SEC`'s range: six bits, four of them fraction.
    const SECOND: (f32, f32) = (-2.0, 31.0 / 16.0);
    let number = |v: f32| if v.is_finite() { v } else { 0.0 };
    let sum = number(first) + number(second).clamp(SECOND.0, SECOND.1);
    sum.clamp(D3D12_MIP_LOD_BIAS_MIN, D3D12_MIP_LOD_BIAS_MAX)
}

/// The level of anisotropic filtering forced on the title's trilinear
/// samplers (`LARP_FORCE_ANISO`), or `None` when that is off. Unset: 16.
/// `0`, `1`, `off`, `false`, `no`: off. `2` to `16`: that level (above 16,
/// 16). `on`, `true`, `yes` or anything else: 16.
fn parse_forced_anisotropy(raw: Option<&str>) -> Option<u32> {
    const DEFAULT: u32 = 16;
    let Some(v) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Some(DEFAULT);
    };
    if ["off", "false", "no"]
        .iter()
        .any(|o| v.eq_ignore_ascii_case(o))
    {
        return None;
    }
    match v.parse::<u32>() {
        Ok(0 | 1) => None,
        Ok(n) => Some(n.min(16)),
        Err(_) => Some(DEFAULT),
    }
}

fn forced_anisotropy() -> Option<u32> {
    static LEVEL: std::sync::OnceLock<Option<u32>> = std::sync::OnceLock::new();
    *LEVEL.get_or_init(|| {
        let level = parse_forced_anisotropy(std::env::var("LARP_FORCE_ANISO").ok().as_deref());
        match level {
            Some(n) => tracing::info!(
                "sampler: {n}x anisotropic filtering forced on the title's trilinear samplers (LARP_FORCE_ANISO=0 turns it off)"
            ),
            None => tracing::info!("sampler: forced anisotropic filtering off (LARP_FORCE_ANISO)"),
        }
        level
    })
}

/// `desc` with anisotropic filtering at `level` where it is safe to raise:
/// a standard (not comparing, not minimum or maximum) trilinear sampler over
/// more than one level becomes anisotropic, and an anisotropic one below
/// `level` is raised to it. Point, bilinear-only, comparison (shadow) and
/// min/max samplers, and samplers held to one level, stay as the title made
/// them, so lookups, depth reads and full-screen passes are untouched.
fn upgraded(mut desc: D3D12_SAMPLER_DESC, level: u32) -> D3D12_SAMPLER_DESC {
    /// `D3D12_FILTER_MIN_MAG_MIP_LINEAR`, with the standard reduction.
    const TRILINEAR: i32 = 0x15;
    /// `D3D12_FILTER_ANISOTROPIC`, with the standard reduction.
    const ANISOTROPIC: i32 = 0x55;
    let level = level.clamp(1, 16);
    if desc.Filter.0 == TRILINEAR && desc.MaxLOD > desc.MinLOD {
        desc.Filter = D3D12_FILTER(ANISOTROPIC);
        desc.MaxAnisotropy = level;
    } else if desc.Filter.0 == ANISOTROPIC && desc.MaxAnisotropy < level {
        desc.MaxAnisotropy = level;
    }
    desc
}

/// The host sampler `desc`, with the forced anisotropic filtering of
/// `LARP_FORCE_ANISO` applied (see [`upgraded`]).
pub(crate) fn with_forced_anisotropy(desc: D3D12_SAMPLER_DESC) -> D3D12_SAMPLER_DESC {
    let out = match forced_anisotropy() {
        Some(level) => upgraded(desc, level),
        None => desc,
    };
    note_first_of_kind(&desc, &out);
    out
}

/// Index of a sampler kind (its filter and anisotropy) in [`note_first_of_kind`]'s
/// table, or `None` for a filter outside the D3D12 range.
fn kind_index(desc: &D3D12_SAMPLER_DESC) -> Option<usize> {
    let filter = usize::try_from(desc.Filter.0).ok().filter(|f| *f < 0x200)?;
    Some(filter * 17 + desc.MaxAnisotropy.min(16) as usize)
}

/// Logs each kind of sampler (filter and anisotropy) the title asks for, once
/// per run, with what the host made of it: which filtering the title chose
/// before `LARP_FORCE_ANISO` changed anything.
fn note_first_of_kind(asked: &D3D12_SAMPLER_DESC, made: &D3D12_SAMPLER_DESC) {
    use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
    static SEEN: [AtomicBool; 0x200 * 17] = [const { AtomicBool::new(false) }; 0x200 * 17];
    let Some(i) = kind_index(asked) else { return };
    if SEEN[i].load(Relaxed) || SEEN[i].swap(true, Relaxed) {
        return;
    }
    tracing::info!(
        asked_filter = format_args!("{:#x}", asked.Filter.0),
        asked_aniso = asked.MaxAnisotropy,
        made_filter = format_args!("{:#x}", made.Filter.0),
        made_aniso = made.MaxAnisotropy,
        "sampler: first of this kind (0x15 trilinear, 0x55 anisotropic, 0x14 bilinear, 0x0 point)"
    );
}

/// The console's sampler description (27 words): flags, magnification,
/// minification, mip and depth filters, filter mode, three address modes,
/// minimum and maximum LOD, LOD bias, secondary bias, anisotropy, its bias
/// and threshold, comparison, border color, then tuning words.
pub(crate) fn console(words: &[u32; 27]) -> D3D12_SAMPLER_DESC {
    let f = |i: usize| f32::from_bits(words[i]);
    Fields {
        mag: words[1],
        min: words[2],
        mip: words[3],
        mode: words[5],
        address: [words[6], words[7], words[8]],
        min_lod: f(9),
        max_lod: f(10),
        bias: level_bias(f(11), f(12)),
        anisotropy: words[13],
        compare: words[16],
        border: [f(17), f(18), f(19), f(20)],
    }
    .host()
}

#[cfg(test)]
mod tests {
    use super::{console, kind_index, level_bias, parse_forced_anisotropy, upgraded};
    use windows::Win32::Graphics::Direct3D12::*;

    fn sampler(filter: i32, min_lod: f32, max_lod: f32, anisotropy: u32) -> D3D12_SAMPLER_DESC {
        D3D12_SAMPLER_DESC {
            Filter: D3D12_FILTER(filter),
            AddressU: D3D12_TEXTURE_ADDRESS_MODE(1),
            AddressV: D3D12_TEXTURE_ADDRESS_MODE(1),
            AddressW: D3D12_TEXTURE_ADDRESS_MODE(1),
            MipLODBias: -0.5,
            MaxAnisotropy: anisotropy,
            ComparisonFunc: D3D12_COMPARISON_FUNC(1),
            BorderColor: [0.0; 4],
            MinLOD: min_lod,
            MaxLOD: max_lod,
        }
    }

    #[test]
    fn trilinear_samplers_over_several_levels_become_anisotropic() {
        let up = upgraded(sampler(0x15, 0.0, 13.0, 1), 16);
        assert_eq!(up.Filter.0, 0x55);
        assert_eq!(up.MaxAnisotropy, 16);
        // Nothing else about the sampler changes.
        assert_eq!(up.MipLODBias, -0.5);
        assert_eq!((up.MinLOD, up.MaxLOD), (0.0, 13.0));
        assert_eq!(up.AddressU.0, 1);
    }

    #[test]
    fn anisotropic_samplers_are_only_ever_raised() {
        assert_eq!(upgraded(sampler(0x55, 0.0, 13.0, 4), 16).MaxAnisotropy, 16);
        assert_eq!(upgraded(sampler(0x55, 0.0, 13.0, 16), 8).MaxAnisotropy, 16);
        assert_eq!(upgraded(sampler(0x55, 0.0, 13.0, 2), 99).MaxAnisotropy, 16);
    }

    #[test]
    fn other_samplers_stay_as_the_title_made_them() {
        for filter in [
            0x00,  // point
            0x14,  // bilinear, point mip
            0x95,  // comparison trilinear (shadows)
            0xD5,  // comparison anisotropic
            0x115, // minimum trilinear
            0x195, // maximum trilinear
        ] {
            let before = sampler(filter, 0.0, 13.0, 1);
            let after = upgraded(before, 16);
            assert_eq!(after.Filter.0, filter);
            assert_eq!(after.MaxAnisotropy, 1);
        }
        // Held to one level: a full-screen pass or a render target read.
        let single = upgraded(sampler(0x15, 0.0, 0.0, 1), 16);
        assert_eq!(single.Filter.0, 0x15);
        assert_eq!(single.MaxAnisotropy, 1);
    }

    #[test]
    fn force_aniso_setting() {
        assert_eq!(parse_forced_anisotropy(None), Some(16));
        assert_eq!(parse_forced_anisotropy(Some("")), Some(16));
        assert_eq!(parse_forced_anisotropy(Some("0")), None);
        assert_eq!(parse_forced_anisotropy(Some("1")), None);
        assert_eq!(parse_forced_anisotropy(Some(" off ")), None);
        assert_eq!(parse_forced_anisotropy(Some("FALSE")), None);
        assert_eq!(parse_forced_anisotropy(Some("no")), None);
        assert_eq!(parse_forced_anisotropy(Some("8")), Some(8));
        assert_eq!(parse_forced_anisotropy(Some("64")), Some(16));
        assert_eq!(parse_forced_anisotropy(Some("on")), Some(16));
    }

    #[test]
    fn sampler_kinds_index_within_the_table() {
        assert_eq!(kind_index(&sampler(0x15, 0.0, 13.0, 0)), Some(0x15 * 17));
        assert_eq!(kind_index(&sampler(0x55, 0.0, 13.0, 8)), Some(0x55 * 17 + 8));
        assert_eq!(kind_index(&sampler(0x1d5, 0.0, 13.0, 99)), Some(0x1d5 * 17 + 16));
        assert_eq!(kind_index(&sampler(0x200, 0.0, 13.0, 1)), None);
        assert_eq!(kind_index(&sampler(-1, 0.0, 13.0, 1)), None);
    }

    fn described(first: f32, second: f32) -> [u32; 27] {
        let mut words = [0u32; 27];
        words[11] = first.to_bits();
        words[12] = second.to_bits();
        words
    }

    #[test]
    fn the_secondary_bias_reaches_the_host_sampler() {
        assert_eq!(console(&described(0.0, -2.0)).MipLODBias, -2.0);
        assert_eq!(console(&described(0.0, -1.585)).MipLODBias, -1.585);
        assert_eq!(console(&described(0.0, 0.0)).MipLODBias, 0.0);
        assert_eq!(console(&described(0.5, 0.0)).MipLODBias, 0.5);
        assert_eq!(console(&described(0.5, -1.5)).MipLODBias, -1.0);
    }

    #[test]
    fn a_bias_stays_within_what_the_hardware_and_the_host_take() {
        assert_eq!(level_bias(0.0, -2.585), -2.0);
        assert_eq!(level_bias(0.0, 3.0), 1.9375);
        assert_eq!(level_bias(-15.0, -2.0), -16.0);
        assert_eq!(level_bias(15.0, 1.0), 15.99);
        assert_eq!(level_bias(f32::NAN, -2.0), -2.0);
        assert_eq!(level_bias(0.5, f32::INFINITY), 0.5);
    }
}
