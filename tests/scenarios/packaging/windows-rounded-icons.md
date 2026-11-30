# Windows rounded product icons

Use packaged executables for both Oxshift and Oxshift Python, an isolated test
project, and a fresh shortcut/unpinned taskbar entry to avoid stale shell caches.
Do not use a real project or publish screenshots containing personal paths.

## Scripted checks

1. `python scripts/windows_icons.py`: all nine sizes (16, 20, 24, 32, 40, 48,
   64, 128 and 256) for each product have transparent corners, antialiased edges,
   an opaque central mark and matching legacy AND masks.
2. `python scripts/test-windows-icons.py` and
   `python scripts/test-smoke-windows-desktop.py`: regression checks include an
   opaque corner, inconsistent transparency mask and mismatched embedded artwork.
3. Run `scripts/smoke-windows-desktop.py` on each extracted Windows package as
   documented by its `--help`. The static result verifies every RT_ICON payload
   against the appropriate ICO and requires RT_GROUP_ICON ID 1. Inspect the
   `caption_icon` result independently from terminal/report results: it records
   the actual process-owned HWND icon lookup, including explicit class fallback,
   and draws that HICON at 16 and 24 pixels over dark and light backgrounds.
   A missing desktop, missing HWND or failed probe is not successful evidence.
   A class fallback render is not evidence of the visibly painted caption.

## Interactive acceptance (Windows, required separately)

For each product, repeat at **100%** and **150%** display scaling. Close and
relaunch after changing scaling; record the packaged build revision and scale.

1. Inspect the real title bar small icon in both light and dark Windows themes,
   active and inactive. All four outer corners expose the caption background;
   there is no square coloured border. The platform star and Python snake remain
   recognizable and correspond to the launched product.
2. Inspect taskbar, Alt+Tab and Explorer small/medium/large icon views. The same
   rounded outline and correct product identity must appear everywhere.
3. Move the window between monitors with different scaling if available and
   repeat the caption inspection. Record any stale/scaled fallback separately.

Do not mark this acceptance complete based on source assets, synthetic PE
fixtures, offscreen HICON drawing or a headless CI runner alone.

## Regeneration

`uv run --with pillow==13.0.0 python scripts/windows_icons.py --generate`

The approved 512px PNGs remain the artwork source. Only the Windows export gets
a 23% radius silhouette; SVG, Linux PNG and macOS Icon Composer inputs remain
unchanged. Small frames retain 32-bit DIB plus AND masks; 128/256px frames are PNG.
