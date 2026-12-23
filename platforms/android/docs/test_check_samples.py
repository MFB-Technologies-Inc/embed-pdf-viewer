from pathlib import Path
import re
from runpy import run_path
from tempfile import TemporaryDirectory
import unittest

check = run_path(str(Path(__file__).with_name("check-samples.py")))["check_file"]


class GuideFences(unittest.TestCase):
    def test_fence_boundaries(self):
        marker = "<!-- sample: GettingStarted.kt#reader-screen -->"
        cases = [
            ("123. ```gradle\n     plugins {}\n\n   ```kotlin\n   val drifts = true\n   ```", "4: place Kotlin"),
            ("> ```gradle\n> plugins {}\n\n   ```kotlin\n   val drifts = true\n   ```", "4: place Kotlin"),
            ("> > ```gradle\n> > plugins {}\n> ```kotlin\n> val drifts = true\n> ```", "3: place Kotlin"),
            (f"> {marker}\n> ```kotlin\n> val drifts = true\n> ```", "1: place Kotlin"),
            ("1. Setup\n   ```kotlin\n   val drifts = true\n   ```", "2: place Kotlin"),
            (f"{marker}\n```gradle\nval drifts = true\n```", "1: expected a Kotlin fence"),
            (f"{marker}\n```kotlin\nval drifts = true\n```", "2: Kotlin fence differs"),
            ("```gradle\nplugins {}\n```", None),
            ("> ```gradle\n> plugins {}\n> ```", None),
            ("> > ```gradle\n> > plugins {}\n> > ```", None),
        ]
        with TemporaryDirectory() as directory:
            path = Path(directory) / "guide.md"
            for source, error in cases:
                with self.subTest(source=source):
                    path.write_text(source)
                    if error is None:
                        self.assertEqual(check(path), 0)
                    else:
                        with self.assertRaisesRegex(ValueError, error):
                            check(path)


class ReleaseVersion(unittest.TestCase):
    def test_guides_name_one_release(self):
        docs = Path(__file__).resolve().parent
        named = {}
        for path in [docs.parent / "README.md", *sorted(docs.glob("*.md"))]:
            for index, line in enumerate(path.read_text(encoding="utf-8").splitlines()):
                for version in re.findall(r"0\.0\.0-android\.[0-9]+", line):
                    named.setdefault(version, []).append(f"{path.name}:{index + 1}")
        self.assertEqual(len(named), 1, f"the guides name different releases: {named}")


if __name__ == "__main__":
    unittest.main()
