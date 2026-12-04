#!/usr/bin/env python3
"""Render the unchanged tracked prototype at exact client-area sizes.

Requires Playwright and its Chromium browser. This captures design reference
data only; prototype actions are never evidence of a real file transfer.
"""

import argparse
import hashlib
import json
from pathlib import Path
import platform
import subprocess

from playwright.sync_api import sync_playwright


def rendered_fonts(session):
    """Read Chromium's resolved font faces without changing DOM, styles or pixels."""
    document = session.send("DOM.getDocument", {"depth": 1})["root"]["nodeId"]
    result = {}
    for selector in (
        ".view:not([hidden]) h1", ".topbar strong",
        '[data-view="workspace"] .nav-symbol',
        '[data-view="activity"] .nav-symbol',
        "#select-files", "#select-files span",
    ):
        node = session.send("DOM.querySelector", {"nodeId": document, "selector": selector})["nodeId"]
        if node:
            result[selector] = session.send("CSS.getPlatformFontsForNode", {"nodeId": node})["fonts"]
    return result


def capture_functional(page, metadata, output, view, theme, width, height, asserted_state, assertions, errors):
    measurements = page.evaluate("() => ({width: innerWidth, height: innerHeight, dpr: devicePixelRatio, scrollTop: document.querySelector('.main-content').scrollTop})")
    if (measurements["width"], measurements["height"], measurements["dpr"]) != (width, height, 1) or errors:
        raise RuntimeError("Invalid functional reference viewport or browser error")
    name = f"prototype-{view}-{theme}-{width}x{height}.png"
    page.screenshot(path=str(output / name))
    metadata["captures"].append({
        "file": name, "view": view, "theme": theme, "locale": "zh-CN",
        "state": "original prototype interaction; not a production assertion",
        "asserted_state": asserted_state, "assertions": assertions,
        "measurements": measurements, "sha256": hashlib.sha256((output / name).read_bytes()).hexdigest(),
        "page_errors": list(errors),
    })


def capture_reference(output, dimensions, executable=None):
    root = Path(__file__).resolve().parents[1]
    prototype = root / "prototypes/native-transfer-workspace"
    output.mkdir(parents=True, exist_ok=True)
    metadata = {
        "kind": "original-design-reference",
        "platform": platform.platform(),
        "source_commit": subprocess.check_output(
            ["git", "log", "-1", "--format=%H", "--", str(prototype)],
            cwd=root, text=True,
        ).strip(),
        "source_sha256": {
            name: hashlib.sha256((prototype / name).read_bytes()).hexdigest()
            for name in ["index.html", "styles.css", "app.js"]
        },
        "captures": [],
    }
    with sync_playwright() as playwright:
        options = {"headless": True}
        if executable:
            options["executable_path"] = executable
        browser = playwright.chromium.launch(**options)
        metadata["browser"] = browser.version
        try:
            for width, height in dimensions:
                for theme in ["dark", "light"]:
                    context = browser.new_context(
                        viewport={"width": width, "height": height},
                        device_scale_factor=1,
                        locale="zh-CN",
                    )
                    page = context.new_page()
                    errors = []
                    page.on("pageerror", lambda error: errors.append(str(error)))
                    page.goto((prototype / "index.html").as_uri())
                    page.locator("#workspace-title").wait_for(state="visible")
                    page.evaluate("document.fonts.ready")
                    session = context.new_cdp_session(page)
                    session.send("DOM.enable")
                    session.send("CSS.enable")
                    if theme == "light":
                        page.locator("#theme-toggle").click()
                    for view in ["workspace", "activity", "settings"]:
                        page.locator(f'[data-view="{view}"]').click()
                        page.locator(f'[data-panel="{view}"]').wait_for(state="visible")
                        # Navigation does not reset the main scroll position in the reference.
                        page.locator(".main-content").press("Control+Home")
                        name = f"prototype-{view}-{theme}-{width}x{height}.png"
                        page.screenshot(path=str(output / name))
                        measurements = page.evaluate("""() => ({
                            width: innerWidth, height: innerHeight, dpr: devicePixelRatio,
                            regions: Object.fromEntries(
                                ['.topbar','.sidebar','.main-content','.view:not([hidden])',
                                 '.view:not([hidden]) .view-heading',
                                 '.view:not([hidden]) h1','.action-grid',
                                 '.action-panel-send','.action-panel-receive']
                                .map(selector => {
                                    const element = document.querySelector(selector);
                                    if (!element || element.getClientRects().length === 0)
                                        return [selector, null];
                                    const r = element.getBoundingClientRect();
                                    const s = getComputedStyle(element);
                                    return [selector, {x:r.x,y:r.y,width:r.width,height:r.height,
                                        font:s.fontFamily,fontSize:s.fontSize,fontWeight:s.fontWeight,
                                        lineHeight:s.lineHeight,color:s.color,background:s.backgroundColor,
                                        padding:s.padding,gap:s.gap,borderRadius:s.borderRadius}];
                                }))
                        })""")
                        if measurements["width"] != width or measurements["height"] != height:
                            raise RuntimeError("Reference viewport was not captured at the requested size")
                        if errors:
                            raise RuntimeError(f"Prototype console errors: {errors}")
                        fonts = rendered_fonts(session)
                        metadata["captures"].append({
                            "file": name, "view": view, "theme": theme, "locale": "zh-CN",
                            "state": "original demo content; no production transfer assertion",
                            "asserted_state": "idle", "assertions": {},
                            "measurements": measurements,
                            "rendered_fonts": fonts,
                            "sha256": hashlib.sha256((output / name).read_bytes()).hexdigest(),
                            "page_errors": list(errors),
                        })
                    # Exercise the original design's own event handlers. Do
                    # not alter DOM/style/source or fabricate native events.
                    if (width, height) == (760, 560):
                        page.locator('label[for="clipboard-toggle"]').click()
                        if page.locator("#clipboard-toggle").is_checked():
                            raise RuntimeError("Prototype automatic-copy setting did not change")
                        page.locator('#settings-form button[type="submit"]').click()
                        if page.locator("#save-state").inner_text() != "设置已保存":
                            raise RuntimeError("Prototype save acknowledgement not observed")
                        page.locator("#toast").wait_for(state="visible")
                        capture_functional(page, metadata, output, "settings-save-footer", theme, width, height,
                                           "settings_saved_after_change", {"auto_copy_ticket": False, "save_acknowledged": True, "toast_visible": True}, errors)
                    if (width, height) == (1024, 720):
                        page.locator('[data-view="workspace"]').click()
                        page.locator(".main-content").press("Control+Home")
                        page.locator("#ticket-input").fill("bad")
                        page.locator('#ticket-form button[type="submit"]').click()
                        page.locator("#ticket-error").wait_for(state="visible")
                        if not page.locator("#ticket-form.has-error").count() or page.locator("#ticket-input").input_value() != "bad":
                            raise RuntimeError("Prototype short-ticket rejection was not observed")
                        capture_functional(page, metadata, output, "workspace-invalid-ticket", theme, width, height,
                                           "short_ticket_rejected", {"input": "bad", "form_error_visible": True}, errors)
                    session.detach()
                    context.close()
        finally:
            browser.close()
    (output / "reference-index.json").write_text(
        json.dumps(metadata, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(f"Captured {len(metadata['captures'])} original prototype reference images")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--chromium", help="Optional installed Chromium executable")
    parser.add_argument("--sizes", nargs="+", default=["1024x720", "760x560", "1440x1024"])
    args = parser.parse_args()
    dimensions = [tuple(map(int, size.split("x"))) for size in args.sizes]
    if any(len(size) != 2 or min(size) < 1 for size in dimensions):
        parser.error("Each size must contain positive WIDTHxHEIGHT values")
    capture_reference(args.output.resolve(), dimensions, args.chromium)


if __name__ == "__main__":
    main()
