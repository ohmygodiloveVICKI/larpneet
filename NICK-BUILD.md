# Nick's build (branch `nick-zen5`)

A build of LarpCeption (v2-avx2 line, `main` at `b1314c8`) for a Ryzen 7 9800X3D (Zen 5) and an RTX 4090.
Built by `.github/workflows/build-nick.yml` on every push to this branch (release `nick-<commit>`).

## Changes

### Code generation (speed)
- Rust code for `znver5`, with std/core/alloc rebuilt for it (`-Zbuild-std`).
- C/C++ sources with `/arch:AVX512`.
- Unchanged from the release: fat LTO, codegen-units 1, mimalloc, PGO from `pgo/merged.profdata`.

### Defaults (stutter)
- `LARP_COPY_MEMO` on by default (was opt-in): per-list memo for repeated shadow lookups,
  less lock contention on the recording threads. `LARP_COPY_MEMO=0` turns it off.
- `LARP_TEXTURE_AT_CACHE` on by default (was opt-in): per-thread cache for `texture_at`,
  avoids `PLACED_TEXTURES` mutex contention on repeated draws. `LARP_TEXTURE_AT_CACHE=0` turns it off.
- Upstream notes both were tested on Linux (Proton) only; both are CPU-side lookups with no
  platform code. Turn them off first if textures ever look wrong.

### Graphics
- Forced anisotropic filtering, 16x by default (`LARP_FORCE_ANISO`, `crates/larp-gpu/src/sampler.rs`):
  the title's standard trilinear samplers over more than one mip level become anisotropic, and
  anisotropic ones below the level are raised to it. Point, bilinear-only, comparison (shadow) and
  min/max samplers, and samplers held to one level, are left as the title made them.
  Applies to samplers created at run time (`View::Sampler`, `View::ConsoleSampler`); the samplers
  baked into translated shaders are untouched, so no shader or pipeline cache changes.
  `LARP_FORCE_ANISO=0` turns it off; `2`..`16` sets the level.
- `play.log` names each kind of sampler the title asks for once per run (`sampler: first of this
  kind`): the filter and anisotropy the title chose, and what the host made of it.

### Visual fixes from recompdev/tequila v0.2.0
- `shaders/replace/96ccb14ef981fd85.compute.hlsl`: the pre-branch ballot reused at both denoise
  record counts (larp#3958). On this branch (`nick-zen5-rt`) that replacement is gone: upstream's
  site tables translate the program itself.
- `by_hash/whole.rs` + `idle_lds_reads.rs`: `WaveWide` for 0x2620618869072a85 and 0xeb9a057a81d18c42
  (vodka#468: 16 x 16 blocks in RT local shadows on NVIDIA). Per-program cache keys: only these two
  programs translate again.

### Ray tracing (A/B option)
- `LARP_RT_FAST_BUILD_TLAS=trace` builds top-level acceleration structures with `PREFER_FAST_TRACE`
  (VODKA's default: a slower rebuild each frame for faster rays). Unset keeps LarpCeption's
  `PREFER_FAST_BUILD`; `0` keeps the title's own flags. Which is faster depends on the GPU.

### Measuring
- `LARP_HITCH_MS` (default 60, `0` off): a `hitch:` line in `play.log` the moment two presents are that
  far apart, with the pipelines being made then.
- With `LARP_CARD_TIMES=1` (upstream's sums of the card's time by program and pipeline) the card's
  clock line (idle behind the submitting thread, waits between the two queues) is logged in release
  builds too.

## License
GPL-3.0-or-later, like the project. Publishing builds of this means publishing this source too.
