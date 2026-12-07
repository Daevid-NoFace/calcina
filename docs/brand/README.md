# Calcina brand kit

**Idea.** The section of a beam under a slab, exposed on three faces. Nested
isotherm bands go from a sharp outer corner to a round core (hot outside, cool
core); the slab on top stays cool. **Name:** Calcina, from the calcination of
concrete under fire. Formerly Pyrosec, renamed 2026-12-07 after a clash with
Promat PYROSEC®.

## Files

| File | Use |
| --- | --- |
| `calcina-symbol-*.svg` | Full symbol, for 48 px and up |
| `calcina-symbol-small-*.svg` | 16-32 px cut: slab, one band and core, wider gaps |
| `calcina-logo-*.svg` | Horizontal logo (symbol + wordmark) |

Variants: `light` (light backgrounds), `dark` (dark backgrounds), `mono`, `white`.

## Palette

Flat bands from matplotlib's inferno scale, the same scale as the heat map.

| Variant | Hot band | Middle | Core | Slab and wordmark |
| --- | --- | --- | --- | --- |
| Light backgrounds | `#d97706` | `#bc3754` | `#781c6d` | `#0f172a` |
| Dark backgrounds (`#0f172a`) | `#f8c932` | `#ed6925` | `#b73779` | `#f8fafc` |

Mono: everything `#0f172a` (or white on dark); the white gaps carry the bands.
Rule: on light backgrounds the scale moves one step darker so the outer band
keeps at least 3:1 contrast (`#d97706` is 3.19:1 on white).

## Typography

The wordmark is IBM Plex Sans SemiBold (600), lowercase, tracking -1 %,
converted to outlines (OFL font; no font is needed to render). The UI uses
IBM Plex Sans too.

## Sizes

- Full symbol: 48 px or larger; below that, use the small cut.
- Horizontal logo: at least 20 px high.
- Clear space: the slab height (about 12 % of the symbol height) on every side.

## Favicon

`web/public/favicon.svg` is the small cut and switches to the dark palette with
`prefers-color-scheme: dark`. `favicon-32.png` is the fallback.
`apple-touch-icon.png` (180 px) is the dark palette on a `#0f172a` tile, because
iOS fills transparency with black.

## Don'ts

- No gradients between bands.
- Do not recolour bands outside the palette.
- Do not rotate: the slab is on top.
- Do not put the light version on dark backgrounds.
