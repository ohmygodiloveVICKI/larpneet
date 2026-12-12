# Credits

## Site tables: all 64 ray-traced programs as host ray queries

Contributed by the `larp-site-tables-64` work (CNF Inevitable Build); the translator
machinery and the entries in `crates/larp-shader/src/emit/sites.rs`,
`crates/larp-shader/src/emit/sites/table.rs` and `crates/larp-shader/src/emit/rayquery.rs`.
The notes below are that contribution's own, kept as written.

- The constant-compare checks (`pointer_kind`, `Facts`) are ours. Its screen probes (0x9ac4b1d124bf5473): the next entry.
- The screen probes' walks as host ray queries (`CS_ScreenProbes_TraceRays_RayBinning_BVH_Mixed_ShaderBinning`,
  0x9ac4b1d124bf5473, three sites in `crates/larp-shader/src/emit/sites/table.rs`): after PlutoVamp/pluto-launcher
  (GPL-3.0), patch `33-rt-reflections-6d7f-and-9ac4.patch`, its table entry for that program; every offset, register,
  flag, mask and meaning checked against the program's own code and found right, and taken as it was. Corrected: its
  form, written for older machinery (pairs in place of groups, no lane-flags or scalar-candidate fields), and its
  comments, rewritten from the code. Its test and the comparison with f22a's matching walks are ours.
- The distant shadows' contact ray in `CS_RTDistantShadowTraceLeakPlugTemporalUpsample4X32_Tiled` (0xafeea48bbb9913ad,
  site 0 in `crates/larp-shader/src/emit/sites/table.rs`): after PlutoVamp/pluto-launcher (GPL-3.0), patch
  `37-rt-extra-sites-41d9-and-e8c9.patch`, its entry for that program; checked against the program and corrected where
  it was wrong (the ray's direction, which the walk keeps in scalars, and the accept-first flag). The program's other
  two sites, the other three distant-shadow programs, and the scalar ray elements and wave-stack outputs they needed
  (`emit/sites.rs`, `emit/rayquery.rs`) are ours.
- The ray-binning V-buffer's walks as host ray queries (`CS_RaytraceVBuffer_RayBinning_ShaderBinning_Mixed`,
  0x41d9434155880e8a, in `crates/larp-shader/src/emit/sites/table.rs`): after PlutoVamp/pluto-launcher (GPL-3.0), patch
  `37-rt-extra-sites-41d9-and-e8c9.patch`, its entry for that program's first two walks (their entries, exits, node
  tests, rays, view, roots, mask register, outputs, decisions and loads); checked against the program and corrected
  where it was wrong: the walks were taken as opaque (their alpha tests not run; they now run as 6d7f's do, under the
  console's own opacity test), the bodies' first instructions, the candidates' missing barycentrics, and the bottom
  structure's header +60 and the triangle's order byte, listed as the order byte and a base. Its third walk (the third
  view's, whose body keeps the nearest front face) is ours.