"""Compare the README quick start with its compiled example."""
from pathlib import Path
import re
from textwrap import dedent

root = Path(__file__).resolve().parents[1]
sample = root / "samples/EmbedPDF.Docs.Samples/GettingStarted.cs"
source = sample.read_text()
imports, _ = source.split("\nnamespace ", 1)
region = source.split("        #region first-document\n", 1)[1].split("        #endregion\n", 1)[0]
expected = imports.strip() + "\n\n" + dedent(region)

readme = (root / "README.md").read_text()
section = readme.split("## Quick start\n", 1)[1].split("\n## ", 1)[0]
blocks = re.findall(r"^```csharp\n(.*?)^```$", section, re.MULTILINE | re.DOTALL)
if blocks != [expected]:
    raise SystemExit(f"{root}/README.md: copy the quick start from {sample}")
print("README quick start matches the compiled example.")
