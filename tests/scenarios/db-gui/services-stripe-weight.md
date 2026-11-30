# Services stripe icon weight

Use Oxshift Python with the database module enabled and an empty synthetic
project. No database server or connection is required. The module's Services
hook resolves `db/services@20x20`, rather than the shared UI Services glyph.

1. Open Services with `workbench.toggle-tool-window {"id":"services"}`.
   Check `workbench.state`: Services is registered and visible in the bottom
   tool-window area. The selected stripe button shows the circular play glyph.
2. Compare it at normal size with adjacent Terminal and Problems buttons and
   the Database button. The circle and play strokes have comparable weight;
   the 20px canvas, center and occupied area stay aligned with the stripe.
3. Toggle Services again to hide its pane. Its registered stripe button remains
   visible in the ordinary state. Repeat the same comparison.
4. Repeat steps 1–3 in light and dark themes. The ordinary palette follows its
   theme; selection keeps the same shape and weight. Neighboring buttons retain
   their existing appearance.
5. On Windows, repeat at 100% and 150% display scaling, closing and reopening
   the application after the scale change. Record actual workbench screenshots
   for ordinary/selected × light/dark at both scales. A macOS capture or isolated
   SVG render does not complete Windows acceptance.

Local scripted visual runs can use `OXSHIFT_BACKGROUND=1`, `OXSHIFT_THEME`,
`OXSHIFT_SHOT` and the two toggle states through `OXSHIFT_RUN`, with an isolated
configuration folder and throwaway project. Preserve captures locally only.
