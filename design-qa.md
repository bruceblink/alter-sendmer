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
- The round settings shortcut retains the prototype's decorative `BL` text and a settings accessibility label; it does not add an account or login flow.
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

## First native comparison in this iteration

The Linux screenshots from [CI run 46984351355](https://github.com/bruceblink/alter-sendmer/actions/runs/46984351355)
were opened alongside their original dark-workspace references at 1024 × 720 and 760 × 560.
CI checked out merge commit `0b9c1b580b96ae26d780ceb34a2a5291f82b5bf9`; its tree and PR head
`11aebd9dbf5bd0889dcd6559fe7a5510410a50fa` both resolve to
`74fccd76e7fa3d7d2f09c01c520e17c5923289e4`. Capture metadata retains the actual checkout SHA.

| Dark workspace | Mean absolute RGB difference / 255 | Fraction with a channel difference > 16 | Rescaled / masked |
| --- | ---: | ---: | --- |
| 1024 × 720 | 3.886469 | 5.380046% | No / 0 pixels |
| 760 × 560 | 5.282792 | 6.866306% | No / 0 pixels |

These whole-image metrics include the prototype's demonstration data, different ticket copy and
placeholder, actual disabled state, and the `AS` settings shortcut. They are not pass scores.
Manual review confirms that the large layout mismatch has been corrected: top bar, sidebar,
responsive navigation, heading wrapping, composer columns and content order now follow the
prototype. The minimum-width navigation is visible without the earlier overflow.

Remaining findings at this commit include the receiver button's single-line label where the
prototype wraps, the source-button arrow spacing, the status halo shape, and approximately 1–3 px
of accumulated vertical text/line-box displacement. NSH/GPUI rounds measured text sizes up to
whole pixels; fixed single-line labels can be corrected without constraining translated multiline
content to a Chinese-only height. Settings/appearance overflow, the other pages, light theme,
and the 1440 × 1024 size still require the full capture set. This round does not pass visual
acceptance, and it does not establish any platform's complete functional acceptance.

## Reproduction and final evidence

Use `scripts/capture-prototype-reference.py`, `scripts/capture-native-pages.py`, and
`scripts/compare-ui-screenshots.py`. Linux native execution is wrapped by
`scripts/test-desktop-native-linux.sh`. Commands and dependencies are documented in `README.md`.

The final candidate revision, native capture inventories, paired-image hashes, focused findings,
and platform limitations will be added after actual execution. An absent screenshot, a failed
capture, or a remaining actionable P0/P1/P2 discrepancy prevents a visual pass.
