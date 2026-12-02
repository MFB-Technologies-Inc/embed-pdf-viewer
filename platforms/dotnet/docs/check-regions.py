"""Checks every [!code-csharp[...](path#region)] include under docs/.

DocFX renders an include whose region doesn't exist as an empty code block
and reports no warning, so a renamed or misspelled #region would ship an
empty sample. This script fails when an include names a file that doesn't
exist or a region that the file doesn't declare with `#region <name>`.

Usage: python3 -I platforms/dotnet/docs/check-regions.py [docs dir]
"""

import pathlib
import re
import sys

INCLUDE = re.compile(r"\[!code-csharp\[[^\]]*\]\(([^)#?\s]+)(?:#([^)\s]+))?\)\]")
REGION = re.compile(r"^\s*#region\s+(\S+)\s*$", re.MULTILINE)


def main() -> int:
    docs = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent).resolve()
    regions: dict[pathlib.Path, set[str]] = {}
    failures = []
    count = 0
    for page in sorted(docs.rglob("*.md")):
        if "_site" in page.parts or "api" in page.relative_to(docs).parts[:1]:
            continue
        for number, line in enumerate(page.read_text(encoding="utf-8").splitlines(), start=1):
            for match in INCLUDE.finditer(line):
                count += 1
                target = (page.parent / match.group(1)).resolve()
                where = f"{page.relative_to(docs)}:{number}"
                if not target.is_file():
                    failures.append(f"{where}: no file {match.group(1)}")
                    continue
                if target not in regions:
                    regions[target] = set(REGION.findall(target.read_text(encoding="utf-8")))
                region = match.group(2)
                if region is not None and region not in regions[target]:
                    failures.append(f"{where}: {target.name} has no #region {region}")
    for failure in failures:
        print(failure, file=sys.stderr)
    if failures:
        print(f"{len(failures)} of {count} code includes are broken", file=sys.stderr)
        return 1
    print(f"{count} code includes resolve")
    return 0


if __name__ == "__main__":
    sys.exit(main())
