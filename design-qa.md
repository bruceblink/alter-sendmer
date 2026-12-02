# Desktop prototype comparison

## Status

**In progress — visual acceptance has not passed.** This report is an acceptance record, not a
second development plan. `docs/MAINLINE.md` remains the sole project plan. Compilation, component
tests, native interaction tests, and visual acceptance have separate outcomes.

## Reference and capture contract

- Reference: the original `prototypes/native-transfer-workspace/{index.html,styles.css,app.js}`
  from checkout `a9fa7bc9d2887403f6d91e6c0f4b5357cdaa2088`. Those design files are unchanged.
- Reference renderer: Playwright 1.62.0 / Chromium 151.0.7922.34 on Linux, device scale factor 1.
- Locale: Simplified Chinese. Themes: dark and light. Pages: workspace, activity, settings.
- Client sizes: 1024 × 720, 760 × 560, and 1440 × 1024. The first two are required desktop sizes.
- Reference inventory: 18 screenshots, with viewport, DOM bounds, style values, SHA-256 hashes,
  browser version, and page-error checks in `reference-index.json`.
- Native screenshots must come from the real NSH/GPUI application. They use measured client
  pixels, matching locale/theme/page, and a settled frame. No image may be resized to fit.
- Each pair produces an unscaled side-by-side image, a 50% overlay, and an amplified difference.
  The comparison script records `rescaled=false` and `masked_pixels=0`.
- Whole-page review is followed by focused checks of navigation, headings, composers, settings,
  typography, spacing, colors, borders, shadows, and clipping. Raw similarity metrics alone do
  not establish acceptance. Browser/native text rasterization must be distinguished from geometry
  and content defects. Differences between operating systems are recorded explicitly.

| Reference file | SHA-256 |
| --- | --- |
| `index.html` | `76a29f744c91df0d7d0420dba44e95c4cca8b009f69c43e0b1959370ecd6750a` |
| `styles.css` | `8a682cd1f181a6e39c626ea0b64ceace665021b56aaee0085a72a3cec372ac83` |
| `app.js` | `57dca42a556cab5e55a6a554727c3547ce00ec8b9860f2221ecac6eb044186b9` |

## State matching

Reference screenshots retain the original prototype. Its active transfers, history entries, and
avatar are demonstration content. Native captures use a fresh real profile with no fabricated
transfer events or history. Settings captures set automatic copy on, recovery cache on, and relay
fallback off through native controls, then save and verify the persisted values.

The following production requirements remain visible differences and are not silently treated as
pixel matches:

- A sendmer ticket can be reused while sharing remains available. Production copy does not call it
  a one-time ticket, and the receiver requests the complete ticket.
- Actual transfer actions are stop and retry. The core does not expose the prototype's pause/resume
  operation. Fake pauses or fake progress must not be inserted for a screenshot.
- Empty and populated history reflect real transfer outcomes. Production has an explicit confirmed
  clear-history action, diagnostics, and real completion details.
- The application settings shortcut uses `AS`; no account identity or signed-in avatar is implied.
- Receive options and advanced preferences expose existing desktop functions. Their collapsed
  state preserves the prototype's primary layout. Saving settings performs actual persistence.

## Baseline comparison

The old native screenshot was captured from `0d069f420c8357483f0019c4007699b9462c2da9`.
That commit and main `a9fa7bc9d2887403f6d91e6c0f4b5357cdaa2088` have the same source tree,
`d1e7ace5b1dfc3645f95b99e923f2747ad7aebd8`. It is historical baseline evidence, not a capture
of this iteration's candidate.

The 1024 × 720 dark workspace reference and old native screenshot were opened together and
reviewed at identical pixel dimensions. The baseline fails visual acceptance.

| Priority | Finding | Required correction | Verification state |
| --- | --- | --- | --- |
| P1 | The old shell has a shorter top bar and narrower sidebar | Match 76 px top bar and 230 px desktop sidebar | New capture pending |
| P1 | Small page title replaces the prototype hero and supporting text | Match hierarchy, font size, line breaks, and heading spacing | New capture pending |
| P1 | Sending and receiving appear as large stacked panels | Restore the two-column composer grid and prototype card geometry | New capture pending |
| P1 | Transfer activity precedes the composers | Restore the prototype's content order | New capture pending |
| P2 | Stable scrollbar gutters were omitted | Preserve the 15 px gutter without shrinking screenshots | New capture pending |
| P2 | Background, shadows, and some typography differ | Compare theme-specific styles and actual rendered glyphs | New capture pending |

Measured reference anchors at 1024 × 720, dark workspace:

| Region | X | Y | Width | Height |
| --- | ---: | ---: | ---: | ---: |
| Top bar | 0 | 0 | 1024 | 76 |
| Sidebar | 0 | 76 | 230 | 644 |
| Main content view | 281.1875 | 127.1875 | 676.625 | Content-dependent |
| Composer grid | 281.1875 | 337.1875 | 676.625 | 245 |
| Send panel | 281.1875 | 337.1875 | 330.3125 | 245 |
| Receive panel | 627.5 | 337.1875 | 330.3125 | 245 |

## Reproduction and final evidence

Use `scripts/capture-prototype-reference.py`, `scripts/capture-native-pages.py`, and
`scripts/compare-ui-screenshots.py`. Linux native execution is wrapped by
`scripts/test-desktop-native-linux.sh`. Commands and dependencies are documented in `README.md`.

The final candidate revision, native capture inventories, paired-image hashes, focused findings,
and platform limitations will be added after actual execution. An absent screenshot, a failed
capture, or a remaining actionable P0/P1/P2 discrepancy prevents a visual pass.
