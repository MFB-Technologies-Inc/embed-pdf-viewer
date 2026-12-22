//! `packages/engine/main/test/helpers/miniPdf.ts`: a tiny PDF writer for
//! adversarial analysis fixtures. Classic cross-reference tables, one
//! object per entry, written as bytes (the TypeScript's latin1 text, where
//! one character is one byte). `pdf` writes a first revision, `append` adds
//! an incremental update whose trailer chains to the previous one. Object
//! bodies are written verbatim, so a test can place any key it likes
//! anywhere.
//!
//! Objects are an ordered slice where the TypeScript takes a
//! `Record<number, string>`, which it iterates in ascending numeric order;
//! callers list them ascending.

use std::collections::BTreeMap;

/// The first index of `needle` in `haystack` at or after `from`.
fn find(haystack: &[u8], needle: &[u8], from: usize) -> Option<usize> {
    haystack[from..].windows(needle.len()).position(|w| w == needle).map(|at| from + at)
}

/// The number after the last `key` followed by whitespace in `text`, as
/// `/key\s+(\d+)/g` finds it.
fn last_number_after(text: &[u8], key: &[u8]) -> u64 {
    let mut found = None;
    let mut from = 0;
    while let Some(at) = find(text, key, from) {
        from = at + 1;
        let rest = &text[at + key.len()..];
        let digits_at = rest.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(rest.len());
        let digits = &rest[digits_at..];
        let end = digits.iter().position(|b| !b.is_ascii_digit()).unwrap_or(digits.len());
        if digits_at > 0 && end > 0 {
            found = std::str::from_utf8(&digits[..end]).ok().and_then(|d| d.parse().ok());
        }
    }
    found.unwrap_or_else(|| panic!("no {} in the base", String::from_utf8_lossy(key)))
}

/// The trailer's extra entries, with the leading space when there are any.
fn extra(trailer_extra: &str) -> String {
    if trailer_extra.is_empty() { String::new() } else { format!(" {trailer_extra}") }
}

/// `pdf`: a first revision holding `objects`.
pub fn pdf(objects: &[(u32, &str)], trailer_extra: &str) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let size = objects.iter().map(|(n, _)| n + 1).max().unwrap_or(1);
    let mut offsets = vec![None; size as usize];
    for (n, value) in objects {
        offsets[*n as usize] = Some(out.len());
        out.extend(format!("{n} 0 obj\n{value}\nendobj\n").into_bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {size}\n0000000000 65535 f \n").into_bytes());
    for offset in &offsets[1..] {
        out.extend(match offset {
            Some(offset) => format!("{offset:010} 00000 n \n").into_bytes(),
            None => b"0000000000 00000 f \n".to_vec(),
        });
    }
    out.extend(
        format!(
            "trailer\n<< /Root 1 0 R /Size {size}{} >>\nstartxref\n{xref}\n%%EOF\n",
            extra(trailer_extra)
        )
        .into_bytes(),
    );
    out
}

/// `append`: an incremental update of `base` writing `objects`.
pub fn append(base: &[u8], objects: &[(u32, &str)], trailer_extra: &str) -> Vec<u8> {
    let mut out = base.to_vec();
    let prev = last_number_after(&out, b"startxref");
    let old_size = last_number_after(&out, b"/Size") as u32;
    let mut entries = BTreeMap::new();
    for (n, value) in objects {
        entries.insert(*n, out.len());
        out.extend(format!("{n} 0 obj\n{value}\nendobj\n").into_bytes());
    }
    let xref = out.len();
    out.extend_from_slice(b"xref\n");
    let size = objects.iter().map(|(n, _)| n + 1).fold(old_size, u32::max);
    // A dense section, the way every mainstream writer emits one: numbers the
    // update allocates past the old /Size but does not define get free
    // entries, never a hole. A table with holes below /Size is what Acrobat
    // calls corrupted once a revision follows a signature, and the analysis
    // reports it as such (`base-unverifiable`).
    let mut numbers: Vec<u32> = entries.keys().copied().chain(old_size..size).collect();
    numbers.sort_unstable();
    numbers.dedup();
    let mut i = 0;
    while i < numbers.len() {
        let mut j = i;
        while j + 1 < numbers.len() && numbers[j + 1] == numbers[j] + 1 {
            j += 1;
        }
        out.extend(format!("{} {}\n", numbers[i], j - i + 1).into_bytes());
        for n in &numbers[i..=j] {
            out.extend(match entries.get(n) {
                Some(offset) => format!("{offset:010} 00000 n \n").into_bytes(),
                None => b"0000000000 00000 f \n".to_vec(),
            });
        }
        i = j + 1;
    }
    out.extend(
        format!(
            "trailer\n<< /Root 1 0 R /Size {size} /Prev {prev}{} >>\nstartxref\n{xref}\n%%EOF\n",
            extra(trailer_extra)
        )
        .into_bytes(),
    );
    out
}

/// What `append_whole_revision_signature` writes: `'signature' | 'timestamp'`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WholeRevisionKind {
    Signature,
    Timestamp,
}

/// `appendWholeRevisionSignature`: append `objects` and a signature value
/// `value_num` holding a placeholder CMS whose /ByteRange covers the whole
/// revision.
pub fn append_whole_revision_signature(
    signed: &[u8],
    value_num: u32,
    objects: &[(u32, &str)],
    kind: WholeRevisionKind,
) -> Vec<u8> {
    let header = match kind {
        WholeRevisionKind::Timestamp => {
            "/Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161"
        }
        WholeRevisionKind::Signature => {
            "/Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached"
        }
    };
    const PLACEHOLDER: &[u8] = b"/ByteRange [0 0000000000 0000000000 0000000000]";
    let value = format!(
        "<< {header} {} /Contents <3003020101{}> >>",
        std::str::from_utf8(PLACEHOLDER).unwrap(),
        "0".repeat(100)
    );
    let mut all: Vec<(u32, &str)> =
        objects.iter().copied().filter(|(n, _)| *n != value_num).collect();
    all.push((value_num, &value));
    all.sort_by_key(|(n, _)| *n);
    let mut out = append(signed, &all, "");
    let contents = out
        .windows(b"/Contents <".len())
        .rposition(|w| w == b"/Contents <")
        .expect("the value's /Contents")
        + b"/Contents ".len();
    let end = find(&out, b">", contents).expect("the end of /Contents") + 1;
    let byte_range = format!("/ByteRange [0 {contents:010} {end:010} {:010}]", out.len() - end);
    let at = find(&out, PLACEHOLDER, 0).expect("the placeholder /ByteRange");
    out[at..at + PLACEHOLDER.len()].copy_from_slice(byte_range.as_bytes());
    out
}
