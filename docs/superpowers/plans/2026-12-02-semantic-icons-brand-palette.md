# Ícones Semânticos e Paleta da Marca Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Give the IDE and web playground a consistent set of useful SVG icons and a shared copper/orange visual palette.

**Architecture:** Extend the desktop's existing SVG icon registry and apply it to existing static and dynamic controls. Keep the playground dependency-free with a small browser-native icon helper using the same stroke language. Align each frontend's default semantic theme tokens while leaving alternate IDE themes and code syntax/status meanings intact.

**Tech Stack:** TypeScript, vanilla DOM/SVG, HTML, CSS, Vite, static ES modules.

**Spec:** `docs/superpowers/specs/semantic-icons-brand-palette.md`

## Global Constraints

- Reuse the project's own SVG icon approach; add no icon package.
- Keep visible text labels and accessible names.
- Use light accent `#c2410c`, hover `#9a3412`, soft accent `#fff7ed`; use dark accent `#fb923c`, hover `#fdba74`, soft accent `#2a1d17`.
- Align light surfaces/text to `#ffffff`, `#f8f8f8`, `#d4d4d4`, `#1f1f1f`, `#595959`; align dark surfaces/text to `#1f1f1f`, `#181818`, `#3c3c3c`, `#d4d4d4`, `#9d9d9d`.
- Preserve the Playground text selection color `#ffedd5`, dark selection, and highlight painting behind syntax.
- Change only default IDE theme tokens; keep named alternate theme presets unchanged.
- Preserve syntax, success, warning, and error color meanings.
- Do not change navigation, shortcuts, or runtime behavior.

## Review Focus

- Existing icon placeholders and glyph-only controls must retain their exact action and accessible name — inspect in IDE toolbar, dialogs, explorer, dynamic lists, and Playground toolbar/panels.
- Light and dark theme foregrounds must remain legible on both base and hover/selected surfaces — review both themes and calculate contrast for text/icon pairs.
- New icon markup must remain decorative to assistive technology while buttons retain labels — inspect icon-only controls and dynamic buttons.
- Playground selection must remain behind syntax tokens — verify after updating CSS variables in both themes.
- Alternate IDE themes and user-selected theme profiles must not inherit the Ferro default palette — review the theme application path and presets.

---

### Task 1: Desktop semantic icon coverage

**Files:**
- Modify: `apps/desktop/src/icons.ts`
- Modify: `apps/desktop/index.html`
- Modify: `apps/desktop/src/examples.ts`, `apps/desktop/src/diagnostics.ts`, `apps/desktop/src/outline.ts`, `apps/desktop/src/learning/start-page.ts`, `apps/desktop/src/designer/toolbox.ts`, `apps/desktop/src/designer/side-panel.ts`, `apps/desktop/src/workspace/explorer.ts`, and `apps/desktop/src/files/recent-view.ts` where dynamic content rows need semantic icons
- Modify: relevant styles in `apps/desktop/src/styles/*.css`

**Interfaces:**
- Consumes: `icon(name: string): HTMLSpanElement` and `setIcon(element, name)` from `apps/desktop/src/icons.ts`.
- Produces: additional canonical icon names and consistent inline SVGs; existing names and aliases remain valid.

- [ ] Inventory remaining glyph-only interactive controls and controls without category/action icons in the named desktop surfaces; leave command-palette/context-menu text rows unchanged unless they convey a file or resource category.
- [ ] Add missing icons to `SVG_ICONS` in `apps/desktop/src/icons.ts` using 24×24 outline paths, `currentColor`, rounded stroke caps/joins, and existing 1.8px weight.
- [ ] Apply icon spans to the inventoried controls without changing IDs, event bindings, labels, or shortcuts; use existing semantic tree tokens for file/content families.
- [ ] Ensure icon-only controls have a `title` and accessible name, while `ui-icon` remains `aria-hidden`.
- [ ] Inspect desktop markup and rendered controls in light/dark appearance; confirm no labels were replaced and no control's action changed.

### Task 2: Playground icon coverage and palette alignment

**Files:**
- Create: `apps/web-playground/icons.mjs`
- Modify: `apps/web-playground/index.html`
- Modify: `apps/web-playground/app.mjs`
- Modify: `apps/web-playground/style.css`
- Modify: `scripts/build-web-playground.sh` (copy the new module into `dist`)

**Interfaces:**
- Consumes: browser-native SVG creation helper from `icons.mjs`, with a typed-by-convention icon name and optional tone class.
- Produces: `icon(name: PlaygroundIconName, tone?: string): SVGSVGElement`, a helper returning decorative inline SVG elements with the same 24×24 outline language as the desktop icons.

- [ ] Define the browser-native `icon(name, tone?)` helper and a focused icon map for file, folder, save, run, debug, help, theme, panel, lesson, and status actions/categories.
- [ ] Replace duplicated toolbar SVG and glyph placeholders with helper-backed SVGs; add icons to sidebar section headings, panel tabs, dynamic file/example/lesson rows, and other clear actions.
- [ ] Add matching outline sizing/alignment and category color tokens without reducing text labels or current keyboard support.
- [ ] Set Playground default light/dark surface, border, text, accent, hover, focus, and selection tokens to the approved brand palette; keep semantic status and syntax roles distinct.
- [ ] Add `icons.mjs` to the static build copy list and verify all imports resolve in the generated site structure.

### Task 3: Harmonize the desktop default palette

**Files:**
- Modify: `apps/desktop/src/styles/tokens.css`
- Review without changing unless necessary: `apps/desktop/src/theme-presets.ts`, `apps/desktop/src/editor/theme.ts`

**Interfaces:**
- Consumes: CSS semantic tokens including `--bg`, `--surface`, `--border`, `--text`, `--muted`, `--accent`, `--accent-text`, `--tab-active`, and existing tree-family tones.
- Produces: matching default Ferro light/dark palette values; named presets continue to own their explicit colors.

- [ ] Align desktop default accent, surface, border, text, hover/selection, and category icon tones with the approved copper/orange palette in `tokens.css` for both light and dark modes.
- [ ] Keep WCAG AA contrast (4.5:1 for normal text, 3:1 for large text/essential icons) for foregrounds against their actual surfaces; tune the foreground/shade when a pair fails.
- [ ] Inspect theme application and `theme-presets.ts` to confirm named presets remain unchanged and explicit per-profile colors override default tokens.
- [ ] Compare the final token matrix for both apps and verify the code-selection color/painting behavior from `e5f6980` is preserved.

### Task 4: Review the integrated interface

**Files:**
- Review: `apps/desktop/src/icons.ts`, `apps/desktop/index.html`, `apps/desktop/src/styles/*.css`
- Review: `apps/web-playground/icons.mjs`, `apps/web-playground/index.html`, `apps/web-playground/app.mjs`, `apps/web-playground/style.css`, `scripts/build-web-playground.sh`

- [ ] Build the desktop frontend with `npm run build --prefix apps/desktop`.
- [ ] Serve the Playground locally through its build script and inspect the IDE/Playground pairs in light and dark themes.
- [ ] Inspect console/network output for missing SVG names, missing module imports, or stylesheet errors.
- [ ] Check contrast ratios for visible text and essential icon foregrounds against default/hover/selected backgrounds and record any tuned colors.
- [ ] Verify the Playground selection highlight remains behind syntax and the latest `main` behavior remains intact.
- [ ] Review the final diff for changes to alternate themes, shortcuts, visible labels, or runtime actions.
