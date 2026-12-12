# LarpCeption launcher

VODKA's desktop launcher by skuza (https://github.com/skuza-oss/vodka, GPL-3.0-or-later, copied at
v0.6.3), adapted to drive this repository's `bin\\larp.exe`.

What was changed for LarpCeption:
- Settings come from this repository's `crates/larp-game/src/settings.rs`, so every control offers
  only values this larp.exe accepts.
- Start-up values are those of this build's `Play-SeriesX-DLSS.bat` (`BUILD_DEFAULTS` in
  `src-tauri/src/process.rs`); a Play run writes `logs\\play.log`.
- Switched off, because this larp.exe has nothing behind them: the runtime installer, the
  MFG-Unlocker, self-update, Prepare Shaders, the NVIDIA profile command, VODKA's key bindings file,
  and the options for variables this larp.exe does not read.
- Removed: the edition and add-on ownership toggles (`LARP_OWNED`).
- The shader folder check only reports; this launcher deletes no shader files.
- Its configuration is `larpception-launcher.json` beside the launcher; a blank
  `larpception-portable.txt` there keeps everything in that folder.
- A "Vice" colour theme (default); VODKA's own themes are still in Settings.
