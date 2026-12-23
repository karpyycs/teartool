# Tear (Web Preview)

Interactive React + Vite + TypeScript port of the **Tear** Rust/Rune desktop instance launcher for live browser preview.

## Features
- Faithful `900×680` rounded borderless window (`#070707` solid main pane + `220px` frosted `SystemMaterial::Glass` right panel)
- Prism Launcher `instgroups.json`-style instance grouping (`Ungrouped` always leads, followed by named groups)
- Animated collapsible group headers with chevron rotation (`0° → 90°`), width shift, and instance transitions
- Interactive titlebar dragging, corner resizing, and Minimize / disabled Maximize / Close caption controls
- Toggle between populated sample instances and the default empty state

## Scripts
- `npm run dev` — Start Vite dev server on `0.0.0.0:3000`
- `npm run build` — Production build
- `npm run lint` — TypeScript typecheck
- `npm test` — Run unit tests for instance grouping logic