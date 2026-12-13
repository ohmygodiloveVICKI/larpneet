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
  record counts (larp#3958; the other three local-shadow replacements already had it). Fixes 8 px
  grainy columns in RT local shadows.
- `by_hash/whole.rs` + `idle_lds_reads.rs`: `WaveWide` for 0x2620618869072a85 and 0xeb9a057a81d18c42
  (vodka#468: 16 x 16 blocks in RT local shadows on NVIDIA). Per-program cache keys: only these two
  programs translate again.

### Foliage popping in and out on NVIDIA (#2811)
- The hand-written graphics-stage replacements (16 pixel, 4 mesh; `shaders/replace/*.pixel.hlsl`,
  `*.mesh.hlsl` and the includes they share) read their root constants at fixed rows. On NVIDIA such a
  program reads stale constants (another draw's tables and material offset), and foliage pops in and
  out. Skipping six of the pixel ones (`LARP_SHADER_REPLACE_SKIP`) cured it at a cost of 5-8% fps, and
  left their hand-written mesh shaders feeding translated pixel programs (wrong shadows).
- All 20 now read every row as row + `USER_ZERO`, as the translation does in every graphics stage:
  the same values on every draw, so the picture is the replacement's own, and the optimized code stays.
- `shader_replace.rs` (`READS_USER_ZERO`) uses each of the 20 only where the translation has
  `USER_ZERO` at the dword the file reads (an NVIDIA host). On another vendor's GPU the translation
  runs instead: correct, and slower than upstream's replacement there. This build is for NVIDIA.
- A unit test holds every graphics-stage source to the rule (no row read at a fixed index).

### Mirror reflections nearly black
- The mirror reflection's temporal resolve (pixel `77f4be0b85760239`, vertex `c7d964d1a144ce3d`, drawn
  into the mirror's two history targets in turn) is bound the title's shared null constant view
  (address 0, size 0) where it reads its five sample weights and the history's least weight. Read as
  zeros, each frame writes the history scaled down and the mirror fades to black but for edges and
  what moved. Seen with every upscaler mode, with replacements off, and in the upstream release.
- `crates/larp-gpu/src/draw.rs` (`mirror_resolve`, `mirror_resolve_defaults`,
  `MIRROR_RESOLVE_DEFAULTS`): for that pixel program alone, a null constant view reads a block with
  the centre sample's weight 1 from the list's scratch memory. The lit mirror picture then goes
  through at its own brightness. `LARP_MIRROR_RESOLVE_DEFAULTS=0` leaves the zeros.
- Why the title binds the null view here is not known, so the weights are a stand-in and not the
  console's own values.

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
