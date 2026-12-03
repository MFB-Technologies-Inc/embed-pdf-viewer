"""Checks every DocFX code include under docs/.

DocFX renders an include whose region doesn't exist as an empty code block
and reports no warning, so a renamed or misspelled #region would ship an
empty sample. This script fails when an include names a file that doesn't
exist or a region that the file doesn't declare with `#region <name>`.

It reads every DocFX include form: any language tag or none
(`[!code[`, `[!code-cs[`, `[!CODE-CSHARP[`), a bare or quoted path, an
optional trailing "title", and the region as `#name` or `?name=name`. A line
range (`#L1-L2`) or another query option only needs the file to exist. A
line with a `[!code` it can't parse fails the check rather than being
skipped.

Usage:
  python3 -I platforms/dotnet/docs/check-regions.py [docs dir]
  python3 -I platforms/dotnet/docs/check-regions.py --self-test
"""

import pathlib
import re
import sys
import tempfile
from urllib.parse import parse_qs

# Where an include starts. Every one of these must parse as INCLUDE.
START = re.compile(r"\[!code", re.IGNORECASE)
INCLUDE = re.compile(
    r"""\[!code(?:-[\w+#-]+)?\[[^\]]*\]
        \(\s*
        (?:"(?P<quoted>[^"]+)"|(?P<bare>[^\s")]+))
        (?:\s+"[^"]*")?
        \s*\)\]""",
    re.IGNORECASE | re.VERBOSE,
)
LINE_RANGE = re.compile(r"L\d+(?:-L\d+)?")
REGION = re.compile(r"^\s*#region\s+(\S+)\s*$", re.MULTILINE)


class Checker:
    def __init__(self) -> None:
        self.regions: dict[pathlib.Path, set[str]] = {}
        self.count = 0

    def check_line(self, page: pathlib.Path, line: str) -> list[str]:
        """Returns a failure message for each broken include on one line."""
        failures = []
        for start in START.finditer(line):
            self.count += 1
            match = INCLUDE.match(line, start.start())
            if match is None:
                failures.append(f"can't parse the include at column {start.start() + 1}")
                continue
            failure = self.check_target(page, match.group("quoted") or match.group("bare"))
            if failure is not None:
                failures.append(failure)
        return failures

    def check_target(self, page: pathlib.Path, target: str) -> str | None:
        path, _, fragment = target.partition("#")
        path, _, query = path.partition("?")
        file = (page.parent / path).resolve()
        if not path or not file.is_file():
            return f"no file {path}"
        region = None
        if fragment:
            if not LINE_RANGE.fullmatch(fragment):
                region = fragment
        elif query:
            names = parse_qs(query, keep_blank_values=True).get("name")
            if names is not None:
                region = names[0]
                if not region:
                    return f"{file.name}: empty ?name="
        if region is None:
            return None
        if file not in self.regions:
            self.regions[file] = set(REGION.findall(file.read_text(encoding="utf-8")))
        if region not in self.regions[file]:
            return f"{file.name} has no #region {region}"
        return None


def check(docs: pathlib.Path) -> int:
    checker = Checker()
    failures = []
    for page in sorted(docs.rglob("*.md")):
        if "_site" in page.parts or "api" in page.relative_to(docs).parts[:1]:
            continue
        for number, line in enumerate(page.read_text(encoding="utf-8").splitlines(), start=1):
            for failure in checker.check_line(page, line):
                failures.append(f"{page.relative_to(docs)}:{number}: {failure}")
    for failure in failures:
        print(failure, file=sys.stderr)
    if failures:
        print(f"{len(failures)} of {checker.count} code includes are broken", file=sys.stderr)
        return 1
    print(f"{checker.count} code includes resolve")
    return 0


# Each case is an include line and whether it must pass. S.cs declares the
# regions a-b and ok.
SELF_TEST = [
    ("[!code-csharp[](S.cs#ok)]", True),
    ("[!code-csharp[](S.cs#zz)]", False),
    ("[!code[](S.cs#ok)]", True),
    ("[!code[](S.cs#zz)]", False),
    ("[!code-cs[](S.cs#ok)]", True),
    ("[!code-cs[](S.cs#zz)]", False),
    ("[!code-c#[](S.cs#zz)]", False),
    ("[!CODE-CSHARP[](S.cs#ok)]", True),
    ("[!CODE-CSHARP[](S.cs#zz)]", False),
    ("[!code-csharp[](S.cs?name=ok)]", True),
    ("[!code-csharp[](S.cs?name=zz)]", False),
    ("[!code-csharp[](S.cs?name=)]", False),
    ('[!code-csharp[](S.cs#ok "Title")]', True),
    ('[!code-csharp[](S.cs#zz "Title")]', False),
    ('[!code-csharp[]("S.cs#a-b")]', True),
    ('[!code-csharp[]("S.cs#zz")]', False),
    ('[!code-csharp[]("S.cs#a-b" "Title")]', True),
    ("[!code-csharp[](S.cs#L1-L2)]", True),
    ("[!code-csharp[](S.cs#L3)]", True),
    ("[!code-csharp[](Missing.cs#L1-L2)]", False),
    ("[!code-csharp[](S.cs?start=1&end=2)]", True),
    ("[!code-csharp[](S.cs)]", True),
    ("[!code-csharp[](Missing.cs)]", False),
    ("[!code-csharp(S.cs#ok)]", False),
    ("[!code-csharp[](S.cs#ok", False),
    ("Text [!code-csharp[](S.cs#ok)] and [!code[](S.cs#zz)]", False),
]


def self_test() -> int:
    wrong = []
    with tempfile.TemporaryDirectory() as directory:
        root = pathlib.Path(directory)
        (root / "S.cs").write_text("#region a-b\n#endregion\n#region ok\n#endregion\n", encoding="utf-8")
        page = root / "page.md"
        for line, passes in SELF_TEST:
            failures = Checker().check_line(page, line)
            if passes == bool(failures):
                wrong.append(f"{line!r}: expected {'pass' if passes else 'fail'}, got {failures or 'pass'}")
            else:
                print(f"{'pass' if passes else 'fail'}: {line}{'' if passes else '  (' + '; '.join(failures) + ')'}")
    for line in wrong:
        print(line, file=sys.stderr)
    if wrong:
        print(f"self-test: {len(wrong)} of {len(SELF_TEST)} cases wrong", file=sys.stderr)
        return 1
    print(f"self-test: {len(SELF_TEST)} cases behave as expected")
    return 0


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    docs = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else pathlib.Path(__file__).parent).resolve()
    return check(docs)


if __name__ == "__main__":
    sys.exit(main())
