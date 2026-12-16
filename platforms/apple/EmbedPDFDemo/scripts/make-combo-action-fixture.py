"""Writes Fixtures/combo_action.pdf: form_fields.pdf with an action on its combo box.

    python3 -I platforms/apple/EmbedPDFDemo/scripts/make-combo-action-fixture.py

Appends an incremental update that writes object 10, the `country` combo box,
again with a named action. A named action needs no JavaScript, and the form has
one page, so going to the first one moves nothing at the fitted zoom. Zoomed in,
the page jumps. The output is committed; run this again after form_fields.pdf
changes.
"""

import re
from pathlib import Path

DEMO = Path(__file__).resolve().parent.parent
SOURCE = DEMO.parents[2] / "tooling/engine-conformance/fixtures/form_fields.pdf"
OUTPUT = DEMO / "Fixtures/combo_action.pdf"


def with_action(source: bytes) -> bytes:
    combo = re.search(rb"^10 0 obj\n<< (.*) >>\nendobj\n", source, re.MULTILINE)
    if combo is None or b"/T (country)" not in combo[1]:
        raise SystemExit("object 10 of form_fields.pdf is not the country combo box")
    if b"/A <<" in combo[1]:
        raise SystemExit("the country combo box already has an action")
    previous = re.findall(rb"^startxref\n(\d+)\n", source, re.MULTILINE)[-1]
    size = re.findall(rb"/Size (\d+)", source)[-1]

    body = source if source.endswith(b"\n") else source + b"\n"
    offset = len(body)
    body += b"10 0 obj\n<< " + combo[1] + b" /A << /S /Named /N /FirstPage >> >>\nendobj\n"
    table = len(body)
    body += b"xref\n10 1\n%010d 00000 n \n" % offset
    body += b"trailer\n<< /Size %s /Root 1 0 R /Prev %s >>\n" % (size, previous)
    body += b"startxref\n%d\n%%%%EOF\n" % table
    return body


if __name__ == "__main__":
    OUTPUT.parent.mkdir(exist_ok=True)
    OUTPUT.write_bytes(with_action(SOURCE.read_bytes()))
