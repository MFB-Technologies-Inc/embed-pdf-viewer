"""Check guide Kotlin fences against the compiled Android sample regions."""

import re
import sys
from difflib import unified_diff
from functools import cache
from pathlib import Path
from textwrap import dedent

ANDROID = Path(__file__).resolve().parents[1]
SAMPLES = ANDROID / "embedpdf/samples/src/main/kotlin/com/embedpdf/samples"
FENCE = re.compile(r" {0,3}(`{3,}|~{3,})[ \t]*(.*)")
MARKER = re.compile(r"<!-- sample: ([\w]+\.kt)#([\w-]+) -->")
REGION = re.compile(
    r"^[ \t]*// region ([\w-]+)[ \t]*\n(.*?)^[ \t]*// endregion[ \t]*$",
    re.MULTILINE | re.DOTALL,
)
KOTLIN = {"kotlin", "kt", "kts"}


def fenced_blocks(lines):
    opening = None
    for index, line in enumerate(lines):
        match = FENCE.fullmatch(line)
        if match is None:
            continue
        fence, info = match.groups()
        info = info.strip()
        if opening is None:
            opening = index, fence, info
            continue
        start, opener, language = opening
        if not info and fence[0] == opener[0] and len(fence) >= len(opener):
            language = language.split(maxsplit=1)[0].casefold() if language else ""
            yield start, language, lines[start + 1:index]
            opening = None
    if opening is not None:
        raise ValueError(f"{opening[0] + 1}: unclosed code fence")


@cache
def regions_in(filename):
    path = SAMPLES / filename
    if not path.is_file():
        raise ValueError(f"sample source {filename} does not exist in :samples")
    regions = {}
    for name, body in REGION.findall(path.read_text(encoding="utf-8")):
        if name in regions:
            raise ValueError(f"duplicate region {filename}#{name}")
        regions[name] = dedent(body.removesuffix("\n")).split("\n")
    return regions


def check_file(path):
    lines = path.read_text(encoding="utf-8").splitlines()
    count = 0
    for start, language, code in fenced_blocks(lines):
        if language not in KOTLIN:
            continue
        marker = MARKER.fullmatch(lines[start - 1]) if start else None
        if marker is None:
            raise ValueError(f"{start + 1}: expected a sample marker immediately before the Kotlin fence")
        filename, name = marker.groups()
        sample = f"{filename}#{name}"
        regions = regions_in(filename)
        if name not in regions:
            raise ValueError(f"{start + 1}: sample region {sample} does not exist")
        expected = regions[name]
        if code != expected:
            diff = "\n".join(unified_diff(expected, code, fromfile=sample, tofile=path.name, lineterm=""))
            raise ValueError(f"{start + 1}: Kotlin fence differs from {sample}\n{diff}")
        count += 1
    return count


def main():
    paths = [ANDROID / "README.md", *sorted((ANDROID / "docs").glob("*.md"))]
    count = 0
    failed = False
    for path in paths:
        try:
            count += check_file(path)
        except (OSError, ValueError) as error:
            print(f"{path.relative_to(ANDROID.parents[1])}:{error}", file=sys.stderr)
            failed = True
    if failed:
        return 1
    if count == 0:
        print("No Kotlin sample fences found.", file=sys.stderr)
        return 1
    print(f"Checked {count} Kotlin fences in {len(paths)} Markdown files.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
