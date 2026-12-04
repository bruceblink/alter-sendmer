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
- Reference inventory: 18 static screenshots and four functional states, with viewport, DOM bounds, style values, SHA-256 hashes,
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

### Full Linux and Windows capture round: `9339ee2`

[CI run 46990482557](https://github.com/bruceblink/alter-sendmer/actions/runs/46990482557)
produced all 18 native client-area screenshots on each of Linux and Windows. Its actual checkout
was `eb3439e1c8b38effcd8f2674b0bee77d075ac83b`, whose tree matches candidate `9339ee2`:
`0f3953e8f826e2eea7c39016c9aa020eb118c793`. Reports preserve the actual checkout SHA.

Linux also captured the original prototype on the same runner and generated all 18 unscaled,
unmasked comparison sets. Every dark and light pair was opened and reviewed. The receiver
button now wraps naturally at 760/1024 and remains one line at 1440. The status halo is round;
the advanced settings remain collapsed. No control clipping or horizontal overflow was found
in these idle screenshots. Remaining corrections are the duplicate saved-settings feedback,
its persistence on the activity page, and the redundant activity-page diagnostics card.
The settings legend also needs the original 2 px horizontal padding.

Measured residual geometry is retained: receiver card top edges are reference/native
337/338 at 1024, 375/377 at 760, and 378/379 at 1440. Main settings row separators are
approximately 1 px lower in the native renderer. These are not zero-difference images.
Multiline text must remain naturally sized across locales.

The Windows automatic source-byte check failed because Git checked the three prototype files
out with CRLF endings. Each recorded Windows SHA-256 exactly equals the frozen LF file with
only LF converted to CRLF. The original failed CI report is retained. A separate post-run
review set verifies this equivalence, both inventories and every screenshot SHA-256, then pairs
the existing Windows images at their original dimensions. It does not retroactively make the
CI check pass. `.gitattributes` now requires LF for only these three files; the source hashes
and raw-byte validation remain unchanged. A clean Windows rerun is required.

Windows review has also identified incorrect fallback glyphs for the diagonal arrow and
different CJK heading weight. These are actionable visual findings and remain open until
corrected and recaptured. This round does not pass visual acceptance or native functional
acceptance. macOS has no screenshots from this round because its inspection helper failed.

The next Windows symbol patch uses Segoe UI Symbol only for the diagonal-arrow and wave
symbols. Other platforms retain their existing font path. The reference capture now records
Chromium's actually rendered platform fonts through read-only CDP inspection; the Windows
driver records installed font families and available styles. CJK font changes must follow
that evidence. Neither a guessed font family nor a larger global weight is a verified fix.
Run 46993671378 stopped at a component-helper rustfmt difference and produced no new native
or font evidence; that formatting correction does not itself establish visual acceptance.

### Resolved Windows font evidence and macOS window capture: `d1eb9f1`

[CI run 46994416197](https://github.com/bruceblink/alter-sendmer/actions/runs/46994416197)
captured all 18 Windows native pages and completed all 18 same-platform comparison sets.
The original prototype passed the unchanged raw-byte hash checks with its required LF checkout.
The actual checkout was `459c9b0d6d47ce781a31a8ccb33a97d54886fa32`; its tree equals the
candidate tree `94680d87923bbe1cb213a904410446b948a1d3df`.

All 18 Windows pairs were opened and reviewed. The duplicate global saved-feedback region
is absent; 1024/1440 settings show only the footer acknowledgement. All six activity pages
omit the redundant diagnostics card. No additional P1/P2 clipping, horizontal overflow or
control overlap was found beyond the known font findings. Settings separators remain 1 px
lower in the native images. The 760 settings footer is below both viewports, so these static
images do not establish its scroll reachability. Linux's independent basic captures succeeded,
but its accessibility-driven page sequence stopped at the initial lookup and produced no
18-page index; its older full-page conclusions must not be transferred to this candidate.

Read-only Chromium platform-font inspection resolves the prototype's Chinese headings,
top-bar text, source button and diagonal arrow to Microsoft YaHei, including the
`MicrosoftYaHei-Bold` face. The activity wave resolves to Cambria Math (`CambriaMath`).
The runner's real installed-font inventory contains these families. The Segoe UI Symbol
patch made the diagonal arrow readable but did not match these reference faces. The next
patch therefore puts Microsoft YaHei first for Windows `zh-CN`, uses Cambria Math for the
wave, and uses the same reactive font selection for 12ch heading and 20ch input measurement.
Other platforms and locales retain their existing font path. New native screenshots must
confirm the correction; metadata and source changes are not a visual pass.

macOS produced two stable, nonblank native-window screenshots and both processes exited
normally. Accessibility and screen capture were available. The observed images are
1024×674 and 760×593, including native window chrome, rather than verified client rectangles.
They establish startup/window evidence only. A read-only AX/display-mode probe is added to
measure the available native controls and window geometry without guessed frame insets.
macOS 1:1 client-area comparison and full functional acceptance remain unexecuted.

### Final candidate

Use `scripts/capture-prototype-reference.py`, `scripts/capture-native-pages.py`, and
`scripts/compare-ui-screenshots.py`. Linux native execution is wrapped by
`scripts/test-desktop-native-linux.sh`. Commands and dependencies are documented in `README.md`.

The final candidate revision, native capture inventories, paired-image hashes, focused findings,
and platform limitations will be added after actual execution. An absent screenshot, a failed
capture, or a remaining actionable P0/P1/P2 discrepancy prevents a visual pass.


### 2026-12-04 native acceptance driver follow-up

Baseline is main commit `4726c0590280473f1e8fd963182994938a256f4f`.
PR #4 was merged as a development checkpoint, not as complete acceptance.
Its final-head code review completed on December 3 with no new findings,
and all three earlier review threads were resolved.

[CI run 46998614738](https://github.com/bruceblink/alter-sendmer/actions/runs/46998614738)
recorded the initial upload-rate edit failures on Windows and Linux.
Both failure-time accessibility trees show the upload-rate input focused
when freshly inspected. The Linux stack specifically reports an unknown
AT-SPI object after focus acquisition. The new driver therefore re-resolves
live input identity and focus, does not replay an input mutation, and still
requires complete accepted-text readback. The Linux chooser is restricted
to the foreground target-process or GTK portal dialog, with verified path
readback. Its actual operation remains to be tested.

Two independent Linux desktop runs used the SHA-256 verified executable
artifact from run 46998614738 (executable SHA-256
`548a70191def40ab84ecee6a308f1d7b374f2836d4f61691b6ff826432b46982`).
Both passed native startup/client-size and graceful shutdown, and both
processes exited with code 0 without forced cleanup. Each run had 2/12
passed, 3 failed, and 7 blocked. The first attempt exposed the request
deadline while scrolling for a collapsed control. The second advanced
through several actual settings selections, then failed when AT-SPI did
not expose an offscreen cache-retention control. The final patch uses the
live disclosure button's selected state rather than absence from an
accessibility tree; providers lacking selected-state support retain the
existing visible/scroll lookup. Neither attempt establishes a successful
transfer or settings-persistence workflow.

The final driver has nine deterministic Python regression tests passing
locally, plus successful Python compilation and git diff --check.
The new Linux CI regression step supplements rather than replaces the
existing native workflows. Windows runtime behavior, the final Linux
native workflows, macOS full workflows, and exact visual acceptance remain
unverified until evidence from the corresponding candidate is available.
No prototype, application Rust source, sendmer dependency, protocol,
recovery behavior, native workflow deadline, or screenshot gate is changed
by this driver-only patch.


### Functional visual acceptance extension

The last PR #4 artifact (run 46998614738, merge checkout
`8235a1faa45e81db6dd0cccd14675a89f19b3551`, tree equal to main
`4726c0590280473f1e8fd963182994938a256f4f`) contains 36 unscaled pairs:
18 Windows and 18 Linux. All 72 original image hashes and dimensions were
verified. Overview review found broad primary-page alignment but does not
establish pixel-perfect fidelity. Windows pixels with an RGB channel difference
greater than 16 range from 1.62% to 6.00%; Linux from 1.75% to 6.50%.
These figures include real content, text, and theme differences; they are not
a pass threshold.

The candidate extends the comparison matrix to 22 required pairs **per platform**.
It preserves all 18 idle captures and adds these actual interactions in both themes:

- 760 × 560: change automatic copy to off, scroll to the save footer, save,
  confirm the acknowledgement and native persisted preference, then capture.
  Restore the original preference after the capture. The prototype toast and
  native footer acknowledgement are intentional differences subject to review.
- 1024 × 720: submit the same harmless short ticket `bad`; confirm the original
  prototype's field error and the real native application's invalid-ticket
  error. The differing error presentation must be reviewed, not masked.

Native workflow reports additionally require screenshot checkpoints for the
missing-source error, file/directory completion, active progress, cancellation,
retry completion, history confirmation and cleared history, alongside the
existing settings, conflict, reset, boundary, diagnostics and update captures.
Each case records its required and actual filenames. Blocked or failed cases
cannot satisfy visual coverage. Live progress captures require observations
before and after capture. Transfer fixtures are disposable, and no sample
history or transfer state is injected to match a prototype image.

The prototype has no exact counterparts for production stop/retry, terminal
conflicts, byte limits, persisted history, diagnostics, or signed update results.
Those screenshots require a native functional review, not a pixel-equality
claim against a different language or state. Pause/resume in the prototype is
not implemented by sendmer; do not fake it. Full macOS functional comparison,
IME, installation and high-DPI acceptance remain outstanding.

The extended gate has not yet established a visual pass. Each new comparison
must be produced by the same candidate and runner, verified by hashes and
dimensions, and reviewed for clipping, spacing, typography, color and feedback.


### PR #6 CI follow-up, 2026-12-04

[Run 47245563913](https://github.com/bruceblink/alter-sendmer/actions/runs/47245563913)
failed both native desktop workflows. The Linux build passed all 103 Rust
tests and the 11 driver regressions. The functional reports recorded settings
persistence failures on both Windows and Linux, while their archived profile
files actually contained French locale and light theme. The previous
immediate assertion raced the native state write. The capture reports also
recorded JSONDecodeError while polling preferences (Windows 0/22, Linux 11/22).
The app writes configuration using fs::write; a read can observe an empty
or incomplete file. Bounded polling must require the complete expected
values and must never certify an incomplete read or a missing expected key.

Linux diagnostics reached the real GTK chooser's path entry but failed on
the name collision between Atspi.Accessible.get_text (interface accessor)
and Atspi.Text.get_text (text operation). Call the latter explicitly while
retaining the existing native readback requirement. The remaining Linux
update and exit failures followed the unsuccessful modal workflow; full
verification still requires a new native run.

This follow-up adds four deterministic regression tests (15 total passed
locally), uses the bounded read-only preference checks for both runners,
waits for real locale/theme persistence and localized navigation, and fixes
both native Text call sites. Python compilation and git diff --check passed.
No application code, protocol, recovery semantics, screenshot requirements,
or request deadlines were relaxed. This is not a complete UI acceptance.


### PR #6 current-head evidence and locale lookup, 2026-12-04

Run [47247066043](https://github.com/bruceblink/alter-sendmer/actions/runs/47247066043)
checked out merge revision \`0a0b98af0250147de5c7938c001fce6014f41665\`.
The SHA-256-verified Linux, Windows and macOS archives were retained.
Linux produced all 22 native captures and comparisons, but the visual
report still requires review. The restarted Linux profile had all ten
expected settings values; the functional test then raised KeyError for
the French catalog's absent preferences.manifest key. Rust build.rs
already supplies missing string leaves from English. The acceptance
lookup now applies the same per-key fallback and rejects unknown keys.
The regression exercises the actual French and English catalogs.
No production locale content or UI state is changed.

Windows persisted download_limit_mb=32 instead of 8 and captured 10/22
states before its stable-frame check failed. Linux diagnostic export
timed out waiting for the actual file; subsequent update and graceful
shutdown operations also failed. These are open findings, not accepted
or resolved by the locale lookup change. The current-head code and
security review and full native and visual gates remain required.


### PR #6 modal-dismissal follow-up, 2026-12-04

[Run 47263383294](https://github.com/bruceblink/alter-sendmer/actions/runs/47263383294)
checked out merge revision `a26680ed94059e3e564c98af76870e4c6bc57083`.
The Linux, Windows and macOS evidence ZIP SHA-256 digests were verified
against GitHub's artifact metadata. All 22 Linux and 10 available Windows
comparison pairs have independently verified original PNG hashes and
unscaled dimensions. Linux invalid-ticket light/dark differences cover
31.65%/16.76% of pixels above 16 in any RGB channel. These are descriptive
metrics requiring focused visual review, not acceptance thresholds.

Both native settings/restart cases now pass. Linux has 2/12 functional
cases passed, 4 failed, 6 blocked; Windows has 4/12 passed, 2 failed, 6
blocked. On Linux the file-dialog driver returned success before the
selected source appeared; main-window activation then timed out.
Diagnostic export also returned from the chooser but no report appeared.
The driver previously treated AT-SPI Action.do_action returning true as
acceptance. The new driver submits the verified location entry using
Return, checks actual modal disappearance and target main-window
foreground, and only for a still-open directory chooser uses one native
button click after checking live identity, enabled/visible state and
button geometry inside the modal. It cannot report acceptance while the
original chooser remains visible. Calling workflows still verify the
actual selected source, output path and exported diagnostic contents.
Source disclosure now uses the existing selected-state-aware reveal
path rather than scrolling for a collapsed control.

Local deterministic driver tests passed 19/19; Python compilation and
git diff --check passed. Two bounded private-X11 targeted attempts used
the previously verified executable (application source unchanged):
the first exposed the collapsed source scroll deadline; after correcting
the disclosure path, the second reached the real file chooser request,
but this environment's GTK portal crashed because its glycin SVG loader
could not start its bwrap sandbox. Neither attempt verifies successful
modal dismissal or a native transfer. Both attempts exited the two
owned application processes normally, without forced cleanup. The new
candidate requires real Linux CI confirmation of the chooser changes;
no sandbox protection was disabled.

Windows now passes settings persistence, but directory selection failed
on clipboard UnicodeText restoration during file transfer; diagnostic
export could not find the picker acceptance button. Windows stable
capture remains 10/22. These are separate open findings. macOS startup
evidence is not complete native functionality or client-area comparison.
The 22-per-platform comparison gate, real transfer and recovery
assertions, request deadlines and production protocol remain unchanged.
