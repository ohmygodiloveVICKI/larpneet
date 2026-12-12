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

### Graphics
- Forced anisotropic filtering, 16x by default (`LARP_FORCE_ANISO`, `crates/larp-gpu/src/sampler.rs`):
  the title's standard trilinear samplers over more than one mip level become anisotropic, and
  anisotropic ones below the level are raised to it. Point, bilinear-only, comparison (shadow) and
  min/max samplers, and samplers held to one level, are left as the title made them.
  Applies to samplers created at run time (`View::Sampler`, `View::ConsoleSampler`); the samplers
  baked into translated shaders are untouched, so no shader or pipeline cache changes.
  `LARP_FORCE_ANISO=0` turns it off; `2`..`16` sets the level.

## License
GPL-3.0-or-later, like the project. Publishing builds of this means publishing this source too.
