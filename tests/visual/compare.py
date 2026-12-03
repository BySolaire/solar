#!/usr/bin/env python3
"""Compares the captured screens with the approved references.

    tests/visual/compare.py CAPTURED_DIR [DIFF_DIR]

References live in tests/visual/linux/. A screen fails when more than
VISUAL_MAX_PIXELS pixels differ by more than VISUAL_FUZZ (ImageMagick's
fuzz, a colour distance), or when its reference or capture is missing. For
each failure DIFF_DIR gets NAME-diff.png (changes in red over the
reference) and the message gives the box around the changes. Prints a table,
writes it to $GITHUB_STEP_SUMMARY when set, and turns each failure into a
public annotation. Exits 1 when anything fails.
"""
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
REFERENCES = HERE / "linux"
FUZZ = os.environ.get("VISUAL_FUZZ", "4%")
MAX_PIXELS = int(os.environ.get("VISUAL_MAX_PIXELS", "60"))


def differing_pixels(reference, captured, diff):
    result = subprocess.run(
        ["compare", "-metric", "AE", "-fuzz", FUZZ, "-highlight-color", "red",
         str(reference), str(captured), str(diff)],
        capture_output=True, text=True)
    match = re.match(r"\s*([\d.e+]+)", result.stderr)
    if result.returncode > 1 or not match:
        raise RuntimeError(f"compare failed for {reference.name}: {result.stderr.strip()}")
    return int(float(match.group(1)))


def changed_box(reference, captured):
    """x,y,width,height around every pixel that differs beyond the fuzz."""
    result = subprocess.run(
        ["convert", str(reference), str(captured), "-compose", "difference", "-composite",
         "-colorspace", "gray", "-threshold", FUZZ, "-trim", "-format", "%X,%Y %wx%h", "info:"],
        capture_output=True, text=True)
    return result.stdout.strip().replace("+", "")


def main():
    captured_dir = Path(sys.argv[1])
    diff_dir = Path(sys.argv[2]) if len(sys.argv) > 2 else captured_dir / "diff"
    diff_dir.mkdir(parents=True, exist_ok=True)
    names = sorted({p.stem for p in REFERENCES.glob("*.png")} | {p.stem for p in captured_dir.glob("*.png")})
    rows, failures = [], []
    for name in names:
        reference, captured = REFERENCES / f"{name}.png", captured_dir / f"{name}.png"
        if not reference.exists():
            rows.append((name, "—", "FAIL: no approved reference"))
            failures.append((name, "new screen without an approved reference in tests/visual/linux"))
            continue
        if not captured.exists():
            rows.append((name, "—", "FAIL: not captured"))
            failures.append((name, "the capture is missing (see the capture step)"))
            continue
        diff = diff_dir / f"{name}-diff.png"
        try:
            pixels = differing_pixels(reference, captured, diff)
        except RuntimeError as error:
            rows.append((name, "—", "FAIL: cannot compare"))
            failures.append((name, f"cannot compare (a different size?): {error}"))
            continue
        if pixels > MAX_PIXELS:
            box = changed_box(reference, captured)
            rows.append((name, str(pixels), f"FAIL: changes in {box}"))
            failures.append((name, f"{pixels} pixels differ (limit {MAX_PIXELS}), inside x,y w×h = {box}"))
        else:
            diff.unlink(missing_ok=True)
            rows.append((name, str(pixels), "ok"))

    table = ["| Screen | Pixels that differ | Result |", "|---|---|---|"]
    table += [f"| {' | '.join(row)} |" for row in rows]
    note = (f"A screen fails over {MAX_PIXELS} pixels that differ by more than {FUZZ}. "
            "Diff images (changes in red) are in the job's `screens-perf` artifact.")
    text = "\n".join(["## Screen comparison (Linux, Xvfb)", "", *table, "", note, ""])
    print(text)
    summary = os.environ.get("GITHUB_STEP_SUMMARY")
    if summary:
        with open(summary, "a") as out:
            out.write(text + "\n")
    if os.environ.get("GITHUB_ACTIONS"):
        for name, message in failures:
            print(f"::error file=tests/visual/linux/{name}.png,title=Screen {name}::{message}")
        # Job summaries are only shown to signed-in users; annotations are public.
        counts = ", ".join(f"{name} {pixels}" for name, pixels, _ in rows)
        print(f"::notice title=Screen comparison::Pixels that differ: {counts} "
              f"(fails over {MAX_PIXELS})")
    sys.exit(1 if failures else 0)


if __name__ == "__main__":
    main()
