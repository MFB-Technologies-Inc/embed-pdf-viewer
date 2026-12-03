"""Compare the README quick start with its compiled example."""
from pathlib import Path
import re

root = Path(__file__).resolve().parent
sample = root / "EmbedPDF/Snippets/GettingStarted/SearchADocument.swift"
setup, body = sample.read_text().split("// snippet.show\n")
imports = [line for line in setup.splitlines() if line.startswith("import ")]
expected = "\n".join(imports) + "\n\n" + body.lstrip("\n")

readme = (root / "README.md").read_text()
section = readme.split("## Quick start\n", 1)[1].split("\n## ", 1)[0]
blocks = re.findall(r"^```swift\n(.*?)^```$", section, re.MULTILINE | re.DOTALL)
if blocks != [expected]:
    raise SystemExit(f"{root}/README.md: copy the quick start from {sample}")
print("README quick start matches the compiled example.")
