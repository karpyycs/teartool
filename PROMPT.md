Fix these 3 specific rendering bugs in `rust/`. Before editing, spend 60 seconds inspecting Rune's actual `backdrop_blur` / `backdrop_composite.wgsl` / layer-compositing code in Cargo's local `rune` checkout (`~/.cargo/git/checkouts/rune-*`) so every fix targets the real engine behavior rather than guessing.

---

### 1. All 4 Dropdowns (`views/general.rs`, `views/debloat.rs`, `views/services.rs`, `views/networking.rs`): Real instant blur from frame 0, zero transparency bleed, and silky animation
Right now the dropdowns have **no blur at all** (sharp text like `"Auto Debloat"` / `"5.63"` still bleeds through the semi-transparent fill), and earlier when `backdrop_blur` was attached, blur didn't appear until ~1 second after opening, plus the open/close animation feels clunky.
- **Inspect Rune's `backdrop_blur` implementation first** (`backdrop_blur.rs`, `backdrop_blur.wgsl`, `backdrop_composite.wgsl`, and paint/cache code):
  - Find out WHY `backdrop_blur` previously took ~1 second to appear on the dropdown (e.g., does Rune skip/delay backdrop capture while an element's layout height changes, or when combined with `clip_rounded` / `motion` / dynamic keys, or does `BackdropBlur` need to be on a separate child layer vs the outer container?).
- **Fix BOTH blur AND animation**:
  - **Restore true live `BackdropBlur`** (`BackdropBlur::new(22.0).saturate(1.5)` over `Color::srgba_u8(16, 16, 16, 178)` — matching React's `bg-[#101010]/[0.62..0.70] backdrop-blur-[24px]`) so content behind the dropdown is **genuinely frosted/blurred from frame 0** with zero pop-in delay and zero sharp text bleeding through.
  - **Fix the clunky animation** so it matches React's crisp 1:1 `200ms cubic-bezier(0.22, 1, 0.36, 1)` drawer reveal:
    - Do NOT re-layout/squish the inner option rows as height grows. Keep the inner options `col()` at its **full fixed height** (`drawer_full_h`, pinned to top for downward Sort/Filter menus, pinned to bottom for upward DNS menu), wrapped inside a clipped container whose height animates smoothly from `0.0 -> drawer_full_h` over `0.18s` using `cubic-bezier(0.22, 1, 0.36, 1)` driven every frame by `state::poll`.
    - If Rune's `backdrop_blur` skips blurring on a container whose height changes every frame, put `backdrop_blur` on a fixed-size inner layer clipped by the animated reveal container (or use Rune's `Transition` / `clip` mechanism that keeps `backdrop_blur` active on frame 0 — verify directly in Rune's source!).
    - Keep the toolbar trigger hidden (empty same-size spacer) whenever `menu_open_t > 0.001` so there is never a double trigger or double chevron.

---

### 2. Frosted status buttons (`✓ Applied`, `✓ Optimized`, `✓ Cleaned`, `Applying…`, `Cleaning…`, `Running…`) must stay blurred (`src/ui.rs` + `views/general.rs`)
In the `✓ Applied` close-up on the NVIDIA Profile card, the sharp pixelated green dither bleeds straight through with **zero blur**.
- **Root cause**: In `src/ui.rs` (`morph_button_styled`), `if disabled { btn = btn.fill(Color::WHITE.alpha(0.028)); }` **completely bypasses** `BackdropBlur::new(17.0).saturate(1.35)`, `BUTTON_GLASS_STOPS`, and `ButtonSurface::DarkObsidian` whenever a button enters `Loading` or `Success` (because `disabled = true` on those phases!).
- **Fix (match `MorphStatusButton.tsx` 1:1)**:
  - Pass or distinguish `MorphPhase` (or `is_status_locked` vs truly inactive disabled):
    - For `ButtonSurface::FrostedGlass`:
      - `Idle` (enabled): `BUTTON_GLASS_STOPS` + `BackdropBlur::new(17.0).saturate(1.35)` + `border white/0.13`
      - `Loading`: `from white/0.06 to white/0.03` + **`BackdropBlur::new(17.0).saturate(1.35)`** + `border white/0.105` + `text white/0.69`
      - `Success` (`✓ Optimized`, `✓ Cleaned`, `✓ Applied` if glass): `from white/0.07 to white/0.035` + **`BackdropBlur::new(17.0).saturate(1.35)`** + `border white/0.12` + `text white/0.85`
      - Truly unavailable disabled idle button (e.g. `Uninstall` with 0 selected): `fill white/0.028` + **`BackdropBlur::new(12.0)`** + `border white/0.07` + `text white/0.32`
    - For `ButtonSurface::DarkObsidian` (NVIDIA Profile `Apply` / `Applying…` / `✓ Applied` / `Reapply`): keep `#151515` dark obsidian (or frosted dark obsidian `Color::srgba_u8(21, 21, 21, 218)` + `BackdropBlur::new(17.0).saturate(1.35)`) across **all** phases including `Loading` and `Success` so sharp green dither pixels NEVER show through `✓ Applied`!

---

### 3. Ghost text (`"if"`) still faintly visible inside the left corner of the search bar (`src/ui.rs` / `src/main.rs`)
A close-up of the top-left corner of `Search…` shows sharp faint letters (`"if"`) right behind the magnifying glass inside the search bar box, even with the opaque top `#070707` veil.
- **Diagnose the exact cause**:
  - Check whether `frosted_search_bar`'s `.backdrop_blur(BackdropBlur::new(24.0))` + translucent fill (`alpha = 0.62`) is **writing destination alpha < 1.0 into the transparent DX12 swapchain**, punching a semi-transparent hole right through the opaque `#070707` `main-pane` so whatever Windows desktop app is behind Tear shows through!
  - OR check whether `frosted_search_bar` / `floating-titlebar-blur` is sampling an unblurred / wrong-coordinate region of the scrolled view or `TextEdit`!
- **Fix**:
  - Fix the exact cause found (e.g., ensure opaque `#070707` backing / non-alpha-punching composite behind `main-pane` and `frosted_search_bar`, or fix the search bar / `backdrop_blur` alpha compositing in the main pane so the right `#070707` workspace pane is **100% opaque to the desktop behind the window** — ONLY the left 220px sidebar should ever let the desktop behind the window show through!).

---

### Fast verification
- Run `cargo check` and `cargo build --release`.
- Briefly confirm in the running release window:
  1. All 4 dropdowns blur cleanly from frame 0 with smooth 180ms reveal and zero bleed-through.
  2. `✓ Applied` / `✓ Optimized` / `✓ Cleaned` buttons are frosted/blurred cleanly over dither.
  3. Zero ghost text (`"if"`) inside/around the search bar even with bright text windows directly behind Tear on the desktop.
- Reply with a concise summary including the exact Rune `backdrop_blur` / alpha root causes you found.