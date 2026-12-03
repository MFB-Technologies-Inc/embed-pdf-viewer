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
CONTAINER = re.compile(r"[ \t]*(?:(>)[ \t]?|(?:[-+*]|[0-9]{1,9}[.)])[ \t]+)")
MARKER = re.compile(r"<!-- sample: ([\w]+\.kt)#([\w-]+) -->")
REGION = re.compile(
    r"^[ \t]*// region ([\w-]+)[ \t]*\n(.*?)^[ \t]*// endregion[ \t]*$",
    re.MULTILINE | re.DOTALL,
)
KOTLIN = {"kotlin", "kt", "kts"}


def markdown_content(line):
    quote_depth = 0
    while container := CONTAINER.match(line):
        if container[1]:
            quote_depth += 1
        line = line[container.end():]
    return line.lstrip(" \t"), quote_depth


def sample_fences(lines):
    opening = None
    marker = None
    for index, line in enumerate(lines):
        content, quote_depth = markdown_content(line)
        nested = content != line
        match = FENCE.fullmatch(content)
        if opening is not None:
            start, opener, source, inside_container, opening_quote_depth = opening
            # Indented content can still be outside the quote that opened the fence.
            if quote_depth < opening_quote_depth or (inside_container and line and not nested):
                opening = None
            else:
                closing = match if inside_container else FENCE.fullmatch(line)
                if closing is not None:
                    fence, info = closing.groups()
                    if not info.strip() and fence[0] == opener[0] and len(fence) >= len(opener):
                        if source is not None:
                            yield start, source, lines[start + 1:index]
                        opening = None
                continue

        info = match[2].split(maxsplit=1) if match is not None else []
        kotlin = bool(info and info[0].casefold() in KOTLIN)
        if marker is not None and not kotlin:
            raise ValueError(f"{index}: expected a Kotlin fence immediately after the sample marker")
        if nested and (kotlin or content.startswith("<!-- sample:")):
            raise ValueError(f"{index + 1}: place Kotlin sample fences and markers at the top level")
        if content.startswith("<!-- sample:"):
            marker = MARKER.fullmatch(content)
            if marker is None:
                raise ValueError(f"{index + 1}: expected <!-- sample: File.kt#region -->")
            continue
        if match is None:
            continue
        if kotlin and marker is None:
            raise ValueError(f"{index + 1}: expected a sample marker immediately before the Kotlin fence")
        opening = index, match[1], marker, nested, quote_depth
        marker = None
    if marker is not None:
        raise ValueError(f"{len(lines)}: expected a Kotlin fence immediately after the sample marker")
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
    for start, marker, code in sample_fences(lines):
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
