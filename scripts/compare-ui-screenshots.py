#!/usr/bin/env python3
"""Compare same-size unscaled source and native client-area screenshots.

Produces a side-by-side view, a 50% overlay, an amplified absolute difference,
and raw pixel metrics. Metrics describe differences; they do not declare visual
acceptance or conceal differences in production content.
"""

import argparse
import hashlib
import json
from pathlib import Path

from PIL import Image, ImageChops, ImageEnhance, ImageStat


def compare(reference_path, implementation_path, output, state_note):
    reference = Image.open(reference_path).convert("RGB")
    implementation = Image.open(implementation_path).convert("RGB")
    if reference.size != implementation.size:
        raise ValueError(
            f"1:1 comparison requires identical pixel dimensions: "
            f"reference {reference.size}, implementation {implementation.size}. "
            "Capture equal client areas; do not resize to hide a layout mismatch."
        )
    output.mkdir(parents=True, exist_ok=True)
    width, height = reference.size
    side_by_side = Image.new("RGB", (width * 2, height))
    side_by_side.paste(reference, (0, 0))
    side_by_side.paste(implementation, (width, 0))
    side_by_side.save(output / "side-by-side.png")
    Image.blend(reference, implementation, 0.5).save(output / "overlay.png")
    difference = ImageChops.difference(reference, implementation)
    ImageEnhance.Brightness(difference).enhance(4).save(output / "difference-x4.png")
    channels = difference.split()
    max_channel = ImageChops.lighter(ImageChops.lighter(channels[0], channels[1]), channels[2])
    histogram = max_channel.histogram()
    count = width * height
    metrics = {
        "reference": str(reference_path.resolve()),
        "implementation": str(implementation_path.resolve()),
        "reference_sha256": hashlib.sha256(reference_path.read_bytes()).hexdigest(),
        "implementation_sha256": hashlib.sha256(implementation_path.read_bytes()).hexdigest(),
        "width": width, "height": height,
        "rescaled": False, "masked_pixels": 0,
        "state_note": state_note,
        "exact_equal_pixel_fraction": histogram[0] / count,
        "pixels_different_by_more_than_16_fraction": sum(histogram[17:]) / count,
        "mean_absolute_rgb_difference": sum(ImageStat.Stat(difference).mean) / 3,
        "acceptance": "requires geometry, typography, color, content and interaction review",
    }
    (output / "comparison.json").write_text(
        json.dumps(metrics, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
    )
    print(json.dumps(metrics, ensure_ascii=False))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("reference", type=Path)
    parser.add_argument("implementation", type=Path)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--state-note", required=True,
                        help="Explain matching state and any dynamic/demo content differences")
    args = parser.parse_args()
    compare(args.reference, args.implementation, args.output, args.state_note)


if __name__ == "__main__":
    main()
