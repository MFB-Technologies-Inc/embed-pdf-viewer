//! BER in, DER out: the slice of `asn1js` this package leans on.
//!
//! The reader follows `asn1js.fromBER`: it decodes the FIRST element of the
//! input and ignores what follows it (a PDF's `/Contents` is zero-padded),
//! accepts definite and indefinite lengths, and fails the whole parse when
//! any element inside it is truncated or its length cannot be read.
//!
//! The writer builds the handful of shapes `pkijs` writes, byte for byte:
//! DER lengths, SETs in the order given (asn1js never sorts a SET), and an
//! INTEGER written from bytes exactly as given.
//!
//! [`der_problem`] is the strict reader (`cms/der.ts`): what in a value is
//! not DER.

use epdf_kernel::Error;

pub const UNIVERSAL: u8 = 0;
pub const CONTEXT: u8 = 2;

pub const INTEGER: u32 = 2;
pub const BIT_STRING: u32 = 3;
pub const OCTET_STRING: u32 = 4;
pub const NULL: u32 = 5;
pub const OID: u32 = 6;
pub const UTF8_STRING: u32 = 12;
pub const SEQUENCE: u32 = 16;
pub const SET: u32 = 17;
pub const UTC_TIME: u32 = 23;
pub const GENERALIZED_TIME: u32 = 24;

/// The universal string types `pkijs`'s name comparison treats as text.
const STRING_TAGS: &[u32] = &[12, 30, 28, 18, 19, 20, 21, 22, 25, 26, 27, 29];

/// One decoded element.
#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    /// 0 universal, 1 application, 2 context-specific, 3 private.
    pub class: u8,
    pub constructed: bool,
    /// The type's number, or `u32::MAX` for one that no `u32` holds: no type
    /// this package knows has either.
    pub tag: u32,
    /// The whole element as it arrived: header, content, end-of-contents.
    pub raw: Vec<u8>,
    /// A primitive element's content octets.
    pub content: Vec<u8>,
    /// A constructed element's members.
    pub children: Vec<Node>,
}

impl Node {
    pub fn is(&self, class: u8, tag: u32) -> bool {
        self.class == class && self.tag == tag
    }

    pub fn is_universal(&self, tag: u32) -> bool {
        self.is(UNIVERSAL, tag)
    }

    pub fn is_sequence(&self) -> bool {
        self.is_universal(SEQUENCE) && self.constructed
    }

    pub fn is_set(&self) -> bool {
        self.is_universal(SET) && self.constructed
    }

    pub fn is_context(&self, tag: u32) -> bool {
        self.is(CONTEXT, tag)
    }

    /// An OBJECT IDENTIFIER's dotted text.
    pub fn oid(&self) -> Option<String> {
        if !self.is_universal(OID) || self.constructed {
            return None;
        }
        decode_oid(&self.content)
    }

    pub fn is_octet_string(&self) -> bool {
        self.is_universal(OCTET_STRING)
    }

    /// An OCTET STRING's bytes: the content of a primitive one, the joined
    /// content of a constructed one.
    pub fn octets(&self) -> Vec<u8> {
        if self.constructed {
            self.children.iter().flat_map(|c| c.octets()).collect()
        } else {
            self.content.clone()
        }
    }

    /// A BIT STRING's bits after the unused-bits octet.
    pub fn bits(&self) -> Vec<u8> {
        if self.content.is_empty() { Vec::new() } else { self.content[1..].to_vec() }
    }

    pub fn is_string(&self) -> bool {
        self.class == UNIVERSAL && STRING_TAGS.contains(&self.tag)
    }

    /// A string type's text, as `asn1js` decodes it.
    pub fn text(&self) -> Option<String> {
        if !self.is_string() {
            return None;
        }
        Some(match self.tag {
            // BMPString: UTF-16BE.
            30 => {
                let units: Vec<u16> = self
                    .content
                    .chunks(2)
                    .map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)]))
                    .collect();
                String::from_utf16_lossy(&units)
            }
            // UniversalString: UTF-32BE.
            28 => self
                .content
                .chunks(4)
                .filter_map(|c| {
                    let mut b = [0u8; 4];
                    b[..c.len()].copy_from_slice(c);
                    char::from_u32(u32::from_be_bytes(b))
                })
                .collect(),
            12 => String::from_utf8_lossy(&self.content).into_owned(),
            // The single-byte string types decode one character per octet.
            _ => self.content.iter().map(|&b| b as char).collect(),
        })
    }

    /// A UTCTime's or GeneralizedTime's instant, in epoch milliseconds.
    pub fn time(&self) -> Option<f64> {
        let text: String = self.content.iter().map(|&b| b as char).collect();
        match (self.class, self.tag) {
            (UNIVERSAL, UTC_TIME) => parse_utc_time(&text),
            (UNIVERSAL, GENERALIZED_TIME) => parse_generalized_time(&text),
            _ => None,
        }
    }
}

// ── reading ──────────────────────────────────────────────────────────────────

/// How deep elements may nest: asn1js 3.0.10's own limit
/// ([`crate::asn1js::MAX_DEPTH`]), past which it refuses the input. Real CMS
/// stays near a dozen levels. The cap keeps the recursion off the native or
/// wasm stack's end, and bounds the `raw` copies to this many times the
/// input (H1).
const MAX_DEPTH: usize = crate::asn1js::MAX_DEPTH;

/// The first element of `bytes`, as asn1js reads its tree, or `None` where
/// it cannot be read. Whether asn1js accepts the bytes at all is
/// [`crate::asn1js::from_ber`]'s answer; a caller that must refuse what
/// asn1js refuses asks that first.
pub fn from_ber(bytes: &[u8]) -> Option<Node> {
    read(bytes, 0, 0).map(|(node, _)| node)
}

fn read(bytes: &[u8], start: usize, depth: usize) -> Option<(Node, usize)> {
    if depth > MAX_DEPTH {
        return None;
    }
    let mut at = start;
    let first = *bytes.get(at)?;
    at += 1;
    let class = first >> 6;
    let constructed = first & 0x20 != 0;
    let mut tag = u32::from(first & 0x1f);
    if tag == 0x1f {
        tag = 0;
        loop {
            let b = *bytes.get(at)?;
            at += 1;
            tag = tag.saturating_mul(128).saturating_add(u32::from(b & 0x7f));
            if b & 0x80 == 0 {
                break;
            }
        }
    }
    let len_byte = *bytes.get(at)?;
    at += 1;
    let length: Option<usize> = if len_byte == 0x80 {
        None
    } else if len_byte & 0x80 == 0 {
        Some(usize::from(len_byte))
    } else {
        let count = usize::from(len_byte & 0x7f);
        if count == 0x7f || count > 8 {
            return None;
        }
        let mut n: usize = 0;
        for _ in 0..count {
            n = n.checked_mul(256)?.checked_add(usize::from(*bytes.get(at)?))?;
            at += 1;
        }
        Some(n)
    };
    // asn1js reads a constructed string of these types with a `HexBlock`:
    // its content is bytes, never members (a definite one's body; an
    // indefinite one's whole remaining input, end-of-contents included).
    let bytes_block =
        class == UNIVERSAL && constructed && matches!(tag, 10 | 12 | 18..=22 | 25..=30);
    match length {
        Some(n) => {
            let end = at.checked_add(n)?;
            if end > bytes.len() {
                return None;
            }
            let body = &bytes[at..end];
            // asn1js decodes an OBJECT IDENTIFIER as it reads it, and fails the
            // whole parse on one whose last arc runs off the end.
            if class == UNIVERSAL
                && !constructed
                && tag == OID
                && body.last().is_some_and(|b| b & 0x80 != 0)
            {
                return None;
            }
            let mut children = Vec::new();
            if constructed && !bytes_block {
                let mut cursor = 0;
                while cursor < body.len() {
                    let (child, next) = read(body, cursor, depth + 1)?;
                    children.push(child);
                    cursor = next;
                }
            }
            Some((
                Node {
                    class,
                    constructed,
                    tag,
                    raw: bytes[start..end].to_vec(),
                    content: if constructed && !bytes_block { Vec::new() } else { body.to_vec() },
                    children,
                },
                end,
            ))
        }
        None => {
            if !constructed {
                return None;
            }
            if bytes_block {
                return Some((
                    Node {
                        class,
                        constructed,
                        tag,
                        raw: bytes[start..].to_vec(),
                        content: bytes[at..].to_vec(),
                        children: Vec::new(),
                    },
                    bytes.len(),
                ));
            }
            let mut children = Vec::new();
            loop {
                if bytes.get(at..at + 2)? == [0, 0] {
                    at += 2;
                    break;
                }
                let (child, next) = read(bytes, at, depth + 1)?;
                children.push(child);
                at = next;
            }
            Some((
                Node {
                    class,
                    constructed,
                    tag,
                    raw: bytes[start..at].to_vec(),
                    content: Vec::new(),
                    children,
                },
                at,
            ))
        }
    }
}

pub fn decode_oid(content: &[u8]) -> Option<String> {
    if content.is_empty() {
        return None;
    }
    let mut arcs: Vec<u128> = Vec::new();
    let mut value: u128 = 0;
    for (i, &b) in content.iter().enumerate() {
        value = value.checked_mul(128)? | u128::from(b & 0x7f);
        if b & 0x80 == 0 {
            arcs.push(value);
            value = 0;
        } else if i == content.len() - 1 {
            return None;
        }
    }
    let first = arcs[0];
    let (a, b) = if first < 40 {
        (0, first)
    } else if first < 80 {
        (1, first - 40)
    } else {
        (2, first - 80)
    };
    let mut out = format!("{a}.{b}");
    for arc in &arcs[1..] {
        out.push('.');
        out.push_str(&arc.to_string());
    }
    Some(out)
}

// ── writing ──────────────────────────────────────────────────────────────────

fn length(n: usize) -> Vec<u8> {
    if n < 0x80 {
        return vec![n as u8];
    }
    let bytes: Vec<u8> = n.to_be_bytes().iter().copied().skip_while(|&b| b == 0).collect();
    let mut out = vec![0x80 | bytes.len() as u8];
    out.extend(bytes);
    out
}

/// One element: an identifier octet and the DER length of `content`.
pub fn tlv(identifier: u8, content: &[u8]) -> Vec<u8> {
    let mut out = vec![identifier];
    out.extend(length(content.len()));
    out.extend_from_slice(content);
    out
}

pub fn sequence(members: &[Vec<u8>]) -> Vec<u8> {
    tlv(0x30, &members.concat())
}

pub fn set(members: &[Vec<u8>]) -> Vec<u8> {
    tlv(0x31, &members.concat())
}

/// `[n]` constructed, context-specific: an EXPLICIT tag, or an IMPLICIT one
/// over a constructed type.
pub fn context(n: u8, members: &[Vec<u8>]) -> Vec<u8> {
    tlv(0xa0 | n, &members.concat())
}

pub fn octet_string(bytes: &[u8]) -> Vec<u8> {
    tlv(0x04, bytes)
}

pub fn null() -> Vec<u8> {
    vec![0x05, 0x00]
}

pub fn boolean(value: bool) -> Vec<u8> {
    tlv(0x01, &[if value { 0xff } else { 0x00 }])
}

pub fn utf8_string(text: &str) -> Vec<u8> {
    tlv(0x0c, text.as_bytes())
}

/// A PrintableString, as `asn1js` writes one: the text's octets, unchecked.
pub(crate) fn printable_string(text: &str) -> Vec<u8> {
    tlv(0x13, text.as_bytes())
}

pub fn bit_string(unused: u8, bits: &[u8]) -> Vec<u8> {
    let mut content = vec![unused];
    content.extend_from_slice(bits);
    tlv(0x03, &content)
}

/// `new asn1js.Integer({ valueHex })`: the bytes as given.
pub fn integer_bytes(bytes: &[u8]) -> Vec<u8> {
    tlv(0x02, bytes)
}

/// `new asn1js.Integer({ value })` for a small non-negative value.
pub fn integer(value: u64) -> Vec<u8> {
    let mut bytes: Vec<u8> = value.to_be_bytes().iter().copied().skip_while(|&b| b == 0).collect();
    if bytes.is_empty() || bytes[0] & 0x80 != 0 {
        bytes.insert(0, 0);
    }
    integer_bytes(&bytes)
}

/// `toMinimalUnsignedInteger` (pkijs 4): an unsigned number's octets in
/// the fewest DER takes, with a zero in front when the top bit is set.
pub fn minimal_unsigned_integer(view: &[u8]) -> Vec<u8> {
    let mut start = 0;
    while start + 1 < view.len() && view[start] == 0 {
        start += 1;
    }
    let value = &view[start..];
    if value.first().is_some_and(|b| b & 0x80 != 0) {
        let mut out = vec![0];
        out.extend_from_slice(value);
        return out;
    }
    value.to_vec()
}

/// `Integer.convertToDER()`, exactly as asn1js does it: a set high bit gets
/// one zero byte in front, and otherwise ONE leading zero is dropped when
/// the next byte's high bit is clear. Further leading zeros stay.
pub fn integer_der(bytes: &[u8]) -> Vec<u8> {
    let first = bytes.first().copied().unwrap_or(0);
    let second = bytes.get(1).copied().unwrap_or(0);
    let out = if first & 0x80 != 0 {
        let mut out = vec![0];
        out.extend_from_slice(bytes);
        out
    } else if first == 0 && second & 0x80 == 0 && !bytes.is_empty() {
        bytes[1..].to_vec()
    } else {
        bytes.to_vec()
    };
    integer_bytes(&out)
}

/// `Integer.convertFromDER()` as asn1js 3.0.10 has it: one leading zero is
/// dropped, whatever follows it.
pub fn integer_from_der(content: &[u8]) -> Vec<u8> {
    match content.split_first() {
        Some((0, rest)) => rest.to_vec(),
        _ => content.to_vec(),
    }
}

pub fn oid(dotted: &str) -> Vec<u8> {
    let arcs: Vec<u128> = dotted.split('.').map(|a| a.parse().unwrap_or(0)).collect();
    let mut content = Vec::new();
    let mut push = |mut value: u128| {
        let mut chunk = vec![(value & 0x7f) as u8];
        value >>= 7;
        while value > 0 {
            chunk.push(0x80 | (value & 0x7f) as u8);
            value >>= 7;
        }
        chunk.reverse();
        content.extend(chunk);
    };
    push(arcs[0] * 40 + arcs.get(1).copied().unwrap_or(0));
    for &arc in arcs.iter().skip(2) {
        push(arc);
    }
    tlv(0x06, &content)
}

// ── time ─────────────────────────────────────────────────────────────────────

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// `(year, month, day, hour, minute, second)` of an instant, in UTC.
pub fn civil(ms: f64) -> (i64, i64, i64, i64, i64, i64) {
    let secs = (ms / 1000.0).floor() as i64;
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d, rem / 3600, rem % 3600 / 60, rem % 60)
}

pub fn epoch_ms(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> f64 {
    ((days_from_civil(y, mo, d) * 86_400 + h * 3600 + mi * 60 + s) * 1000) as f64
}

/// `new Date(ms).toISOString()`, or `None` where it throws its `RangeError`
/// (a time outside the `Date` range).
pub fn iso_string(ms: f64) -> Option<String> {
    if !ms.is_finite() || ms.abs() > 8.64e15 {
        return None;
    }
    let ms = ms.trunc();
    let (y, mo, d, h, mi, s) = civil(ms);
    let millis = ms.rem_euclid(1000.0) as i64;
    let year = if (0..=9999).contains(&y) {
        format!("{y:04}")
    } else {
        format!("{}{:06}", if y < 0 { '-' } else { '+' }, y.abs())
    };
    Some(format!("{year}-{mo:02}-{d:02}T{h:02}:{mi:02}:{s:02}.{millis:03}Z"))
}

/// `new Date(text).getTime()` over the ISO 8601 date-time forms V8 reads
/// (`YYYY`, `-MM`, `-DD`, `THH:mm`, seconds, a fraction, and `Z` or an
/// offset with or without its colon; a six-digit signed year), with V8's
/// leniencies: a lower-case `t` or `z`, a space for the `T`, and `24:00` as
/// the end of the day. Anything else is `NaN`, as are V8's legacy forms
/// (unpadded fields, month names). A date-time without an offset reads as
/// UTC, as it does where the vectors were generated.
pub fn date_from_iso(text: &str) -> f64 {
    fn number(s: &str, n: usize) -> Option<(i64, &str)> {
        if s.len() < n || !s.as_bytes()[..n].iter().all(u8::is_ascii_digit) {
            return None;
        }
        Some((s[..n].parse().ok()?, &s[n..]))
    }
    let parse = || -> Option<f64> {
        let (year, rest) = match text.as_bytes().first()? {
            b'+' | b'-' => {
                let (year, rest) = number(&text[1..], 6)?;
                // `-000000` is not a year.
                if year == 0 && text.starts_with('-') {
                    return None;
                }
                (if text.starts_with('-') { -year } else { year }, rest)
            }
            _ => number(text, 4)?,
        };
        let (month, day, mut rest) = match rest.strip_prefix('-') {
            Some(r) => {
                let (month, r) = number(r, 2)?;
                match r.strip_prefix('-') {
                    Some(r) => {
                        let (day, r) = number(r, 2)?;
                        (month, day, r)
                    }
                    None => (month, 1, r),
                }
            }
            None => (1, 1, rest),
        };
        if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
            return None;
        }
        let (mut hours, mut minutes, mut seconds, mut millis, mut offset) = (0, 0, 0, 0f64, 0i64);
        let mut fraction = false;
        if let Some(r) = rest.strip_prefix(['T', 't', ' ']) {
            let (h, r) = number(r, 2)?;
            let (m, r) = number(r.strip_prefix(':')?, 2)?;
            (hours, minutes, rest) = (h, m, r);
            if let Some(r) = rest.strip_prefix(':') {
                let (s, r) = number(r, 2)?;
                (seconds, rest) = (s, r);
                if let Some(r) = rest.strip_prefix('.') {
                    let len = r.bytes().take_while(u8::is_ascii_digit).count();
                    if len == 0 {
                        return None;
                    }
                    millis = (format!("0.{}", &r[..len]).parse::<f64>().ok()? * 1000.0).trunc();
                    fraction = r[..len].bytes().any(|b| b != b'0');
                    rest = &r[len..];
                }
            }
            if let Some(r) = rest.strip_prefix(['Z', 'z']) {
                rest = r;
            } else if rest.starts_with('+') || rest.starts_with('-') {
                let sign = if rest.starts_with('-') { -1 } else { 1 };
                let (oh, r) = number(&rest[1..], 2)?;
                let r = r.strip_prefix(':').unwrap_or(r);
                let (om, r) = number(r, 2)?;
                if oh > 23 || om > 59 {
                    return None;
                }
                (offset, rest) = (sign * (oh * 60 + om), r);
            }
            // 24:00 is the end of the day, and nothing past it.
            let end_of_day = hours == 24 && minutes == 0 && seconds == 0 && !fraction;
            if (hours > 23 && !end_of_day) || minutes > 59 || seconds > 59 {
                return None;
            }
        }
        if !rest.is_empty() {
            return None;
        }
        let ms = epoch_ms(year, month, day, hours, minutes, seconds) - (offset * 60_000) as f64;
        let ms = ms + millis;
        (ms.abs() <= 8.64e15).then_some(ms)
    };
    parse().unwrap_or(f64::NAN)
}

fn digits(text: &str, at: usize, n: usize) -> Option<i64> {
    let part = text.get(at..at + n)?;
    if !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse().ok()
}

/// asn1js reads `YYMMDDhhmmssZ`; a two-digit year of 50 or more is 19xx.
pub fn parse_utc_time(text: &str) -> Option<f64> {
    let yy = digits(text, 0, 2)?;
    let year = if yy >= 50 { 1900 + yy } else { 2000 + yy };
    Some(epoch_ms(
        year,
        digits(text, 2, 2)?,
        digits(text, 4, 2)?,
        digits(text, 6, 2)?,
        digits(text, 8, 2)?,
        digits(text, 10, 2)?,
    ))
}

/// `YYYYMMDDhhmmss[.fff]Z`. asn1js builds the date with `Date.UTC`, which
/// reads a year from 0 to 99 as 1900 to 1999.
pub fn parse_generalized_time(text: &str) -> Option<f64> {
    let year = digits(text, 0, 4)?;
    let base = epoch_ms(
        if year < 100 { 1900 + year } else { year },
        digits(text, 4, 2)?,
        digits(text, 6, 2)?,
        digits(text, 8, 2)?,
        digits(text, 10, 2)?,
        digits(text, 12, 2)?,
    );
    let fraction = text
        .get(14..)
        .and_then(|rest| rest.strip_prefix('.'))
        .map(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>())
        .filter(|f| !f.is_empty())
        .map(|f| format!("0.{f}").parse::<f64>().unwrap_or(0.0) * 1000.0)
        .unwrap_or(0.0);
    Some(base + fraction.floor())
}

/// `Date.UTC(year, month, day, hours, minutes, seconds, ms)`: a two-digit
/// year is 19xx, every field may overflow into the next, and a time past
/// ±8.64e15 ms is NaN.
pub fn js_date_utc(fields: [f64; 7]) -> f64 {
    if fields.iter().any(|f| !f.is_finite()) {
        return f64::NAN;
    }
    let [year, month, day, hours, minutes, seconds, ms] = fields.map(f64::trunc);
    let year = if (0.0..=99.0).contains(&year) { 1900.0 + year } else { year };
    let year = year + (month / 12.0).floor();
    let month = month.rem_euclid(12.0);
    if year.abs() > 400_000.0 {
        return f64::NAN;
    }
    let days = days_from_civil(year as i64, month as i64 + 1, 1) as f64 + day - 1.0;
    let time =
        days * 86_400_000.0 + hours * 3_600_000.0 + minutes * 60_000.0 + seconds * 1000.0 + ms;
    if time.abs() > 8.64e15 { f64::NAN } else { time }
}

/// `Number(text)` for a text that starts `0.` (`0` before a fraction):
/// trailing JavaScript white space is trimmed, and an exponent is allowed.
fn js_fraction(text: &str) -> Option<f64> {
    let text = text.trim_end_matches(['\t', '\n', '\u{b}', '\u{c}', '\r', ' ', '\u{a0}']);
    let rest = text.strip_prefix("0.")?;
    let (digits, exponent) = match rest.find(['e', 'E']) {
        Some(at) => (&rest[..at], Some(&rest[at + 1..])),
        None => (rest, None),
    };
    if !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut number = format!("0.{digits}0");
    if let Some(exponent) = exponent {
        let unsigned = exponent.strip_prefix(['+', '-']).unwrap_or(exponent);
        if unsigned.is_empty() || !unsigned.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        number.push('e');
        number.push_str(exponent);
    }
    number.parse().ok()
}

/// `parseInt(text, 10)`: leading white space, a sign, then the longest run
/// of digits; `None` (NaN) without one.
fn js_parse_int(text: &str) -> Option<f64> {
    let text = text.trim_start_matches(['\t', '\n', '\u{b}', '\u{c}', '\r', ' ', '\u{a0}']);
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1.0, rest),
        None => (1.0, text.strip_prefix('+').unwrap_or(text)),
    };
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<f64>().ok().map(|n| sign * n)
}

/// asn1js 3.0.10 `GeneralizedTime.fromString` then `toDate()`, in epoch
/// milliseconds (NaN for an Invalid Date), or `None` where `fromString`
/// throws "Wrong input string for conversion". Each content octet is one
/// character. Without a trailing `Z` asn1js builds the fields with the
/// host's local-time `Date` constructor (taking the month as zero-based and
/// the day as the weekday); this computes that for a host on UTC.
pub fn asn1js_generalized_time(content: &[u8]) -> Option<f64> {
    let input: String = content.iter().map(|&b| b as char).collect();
    let last = input.chars().last()?;
    let utc = last == 'Z';
    let mut time = if utc { input[..input.len() - 1].to_string() } else { input.clone() };
    let (mut hour_difference, mut minute_difference) = (0.0, 0.0);
    if utc {
        if time.contains(['+', '-']) {
            return None;
        }
    } else {
        // `new Number(lastCharacter)`: a digit, or white space (0).
        if !(last.is_ascii_digit() || "\t\n\u{b}\u{c}\r \u{a0}".contains(last)) {
            return None;
        }
        let (position, multiplier) = match time.find('+') {
            Some(at) => (Some(at), 1.0),
            None => (time.find('-'), -1.0),
        };
        if let Some(at) = position {
            let difference: Vec<char> = time[at + 1..].chars().collect();
            if difference.len() != 2 && difference.len() != 4 {
                return None;
            }
            let part =
                |range: std::ops::Range<usize>| -> String { difference[range].iter().collect() };
            hour_difference = multiplier * js_parse_int(&part(0..2))?;
            if difference.len() == 4 {
                minute_difference = multiplier * js_parse_int(&part(2..4))?;
            }
            time.truncate(at);
        }
    }
    let point = time.find('.').or_else(|| time.find(','));
    let mut fraction = 0.0;
    let date_time = match point {
        Some(at) => {
            fraction = js_fraction(&format!("0{}", &time[at..]))?;
            &time[..at]
        }
        None => time.as_str(),
    };
    let chars: Vec<char> = date_time.chars().collect();
    let (mut minute, mut second, mut millisecond) = (0.0, 0.0, 0.0);
    let groups: &[usize] = match chars.len() {
        8 if point.is_none() => &[4, 2, 2],
        10 => {
            if point.is_some() {
                let mut f = 60.0 * fraction;
                minute = f.floor();
                f = 60.0 * (f - minute);
                second = f.floor();
                millisecond = (1000.0 * (f - second)).floor();
            }
            &[4, 2, 2, 2]
        }
        12 => {
            if point.is_some() {
                let f = 60.0 * fraction;
                second = f.floor();
                millisecond = (1000.0 * (f - second)).floor();
            }
            &[4, 2, 2, 2, 2]
        }
        14 => {
            if point.is_some() {
                millisecond = (1000.0 * fraction).floor();
            }
            &[4, 2, 2, 2, 2, 2]
        }
        _ => return None,
    };
    if !chars.iter().all(char::is_ascii_digit) {
        return None;
    }
    let mut values = Vec::new();
    let mut at = 0;
    for width in groups {
        values.push(chars[at..at + width].iter().collect::<String>().parse::<f64>().ok()?);
        at += width;
    }
    let (year, month, day) = (values[0], values[1], values[2]);
    let mut hour = 0.0;
    if let Some(h) = values.get(3) {
        hour = h + hour_difference;
    }
    if let Some(m) = values.get(4) {
        minute = m + minute_difference;
    }
    if let Some(s) = values.get(5) {
        second = *s;
    }
    let fields = if utc {
        [year, month - 1.0, day, hour, minute, second, millisecond]
    } else {
        // `new Date(year, month, day, ...)` on UTC, read back with the
        // UTC getters, `getUTCDay()` (the weekday) for the day.
        let local = js_date_utc([year, month, day, hour, minute, second, millisecond]);
        if local.is_nan() {
            return Some(f64::NAN);
        }
        let days = (local / 86_400_000.0).floor();
        let (y, mo, _, h, mi, s) = civil(local);
        let weekday = (days + 4.0).rem_euclid(7.0);
        [
            y as f64,
            (mo - 1) as f64 - 1.0,
            weekday,
            h as f64,
            mi as f64,
            s as f64,
            local.rem_euclid(1000.0),
        ]
    };
    Some(js_date_utc(fields))
}

/// `new asn1js.UTCTime({ valueDate })`, asn1js 4: the year modulo 100, in
/// two digits.
pub fn utc_time(ms: f64) -> Vec<u8> {
    let (y, mo, d, h, mi, s) = civil(ms);
    let year = y.rem_euclid(100);
    tlv(0x17, format!("{year:02}{mo:02}{d:02}{h:02}{mi:02}{s:02}Z").as_bytes())
}

/// `new asn1js.GeneralizedTime({ valueDate })`, asn1js 4: a fraction of a
/// second only when the milliseconds are not zero, without trailing zeros.
pub fn generalized_time(ms: f64) -> Vec<u8> {
    let (y, mo, d, h, mi, s) = civil(ms);
    let millis = ms.rem_euclid(1000.0).floor() as i64;
    let fraction = if millis == 0 {
        String::new()
    } else {
        format!(".{}", format!("{millis:03}").trim_end_matches('0'))
    };
    // `String(year).padStart(4, "0")`: a negative year pads in front of
    // its sign.
    let year = format!("{y:0>4}");
    tlv(0x18, format!("{year}{mo:02}{d:02}{h:02}{mi:02}{s:02}{fraction}Z").as_bytes())
}

/// Whether `cms/time.ts` writes a time as UTCTime: the years 1950 to 2049.
fn fits_utc_time(ms: f64) -> bool {
    (1950..=2049).contains(&civil(ms).0)
}

/// The time to the second, as `toTheSecond` floors it.
fn to_the_second(ms: f64) -> f64 {
    (ms / 1000.0).floor() * 1000.0
}

/// `cmsTime` (`cms/time.ts`): a time as an attribute of a CMS carries it.
pub fn cms_time(ms: f64) -> Vec<u8> {
    let value = to_the_second(ms);
    if fits_utc_time(value) { utc_time(value) } else { generalized_time(value) }
}

/// `x509Time` (`cms/time.ts`): a time as a certificate or a CRL carries it.
/// pkijs's `Time` writes the same two types as `cmsTime`.
pub fn x509_time(ms: f64) -> Vec<u8> {
    cms_time(ms)
}

// ── texts ────────────────────────────────────────────────────────────────────

/// `TextEncodingName` (`cms/text.ts`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TextEncoding {
    Ascii,
    Utf8,
    Utf16Be,
}

/// `TEXT_ENCODINGS`: the encoding of the ASN.1 text whose tag is `tag`.
pub(crate) fn text_encoding(tag: u8) -> Option<TextEncoding> {
    match tag {
        // UTF8String.
        0x0c => Some(TextEncoding::Utf8),
        // NumericString, PrintableString, IA5String and VisibleString.
        0x12 | 0x13 | 0x16 | 0x1a => Some(TextEncoding::Ascii),
        // BMPString.
        0x1e => Some(TextEncoding::Utf16Be),
        _ => None,
    }
}

/// `decodeText`: `None` for bytes that aren't this encoding. A byte order
/// mark is part of the text.
pub(crate) fn decode_text(encoding: TextEncoding, bytes: &[u8]) -> Option<String> {
    match encoding {
        TextEncoding::Ascii if !bytes.is_ascii() => None,
        TextEncoding::Ascii | TextEncoding::Utf8 => {
            std::str::from_utf8(bytes).ok().map(str::to_string)
        }
        TextEncoding::Utf16Be => {
            let (pairs, []) = bytes.as_chunks::<2>() else { return None };
            let units: Vec<u16> = pairs.iter().map(|&pair| u16::from_be_bytes(pair)).collect();
            String::from_utf16(&units).ok()
        }
    }
}

// ── the strict reader ────────────────────────────────────────────────────────

/// What is wrong with the content of a primitive value of universal type
/// `number`, or `None`. `Err` for a type that has no rule (`CONTENT_RULES`).
fn content_problem(number: f64, content: &[u8]) -> Result<Option<String>, ()> {
    // `number` is whole: a tag number read octet by octet.
    let number = if number <= 30.0 { number as u8 } else { return Err(()) };
    let fixed = |problem: Option<&str>| Ok(problem.map(str::to_string));
    match number {
        1 => fixed((!matches!(content, [0x00 | 0xff])).then_some("a boolean that is not 00 or ff")),
        // An enumerated value is written as an integer.
        2 | 10 => fixed(integer_problem(content)),
        3 => fixed(bit_string_problem(content)),
        // An octet string holds any bytes.
        4 => Ok(None),
        5 => fixed((!content.is_empty()).then_some("a null with content")),
        // An object identifier and a relative one.
        6 | 13 => fixed(identifier_problem(content)),
        12 | 18 | 19 | 22 | 26 | 30 => {
            let encoding = text_encoding(number).ok_or(())?;
            let is_text = decode_text(encoding, content)
                .is_some_and(|text| text.chars().all(|c| text_holds(number, c)));
            Ok((!is_text).then(|| format!("bytes that are no text of universal type {number}")))
        }
        23 | 24 => fixed((!is_time(content, number == 24)).then_some("a time that is not one")),
        _ => Err(()),
    }
}

fn integer_problem(content: &[u8]) -> Option<&'static str> {
    match content {
        [] => Some("an integer of no bytes"),
        [0x00, second, ..] if second & 0x80 == 0 => Some("an integer with a spare leading byte"),
        [0xff, second, ..] if second & 0x80 != 0 => Some("an integer with a spare leading byte"),
        _ => None,
    }
}

/// The first byte counts the bits at the end that are not used; those are
/// zero.
fn bit_string_problem(content: &[u8]) -> Option<&'static str> {
    match content {
        [0, ..] => None,
        [unused @ 1..=7, .., last] => (last & ((1 << unused) - 1) != 0)
            .then_some("a bit string with an unused bit that is set"),
        _ => Some("a bit string with a wrong count of unused bits"),
    }
}

/// Numbers in groups of seven bits: every byte but the last of a number has
/// its high bit set.
fn identifier_problem(content: &[u8]) -> Option<&'static str> {
    if content.is_empty() {
        return Some("an object identifier of no bytes");
    }
    let mut started = false;
    for &octet in content {
        if !started && octet == 0x80 {
            return Some("an object identifier with a spare leading byte");
        }
        started = octet & 0x80 != 0;
    }
    started.then_some("an object identifier that stops inside a number")
}

/// Whether universal text type `number` has the character `c`.
fn text_holds(number: u8, c: char) -> bool {
    match number {
        // NumericString and PrintableString.
        18 => c.is_ascii_digit() || c == ' ',
        19 => c.is_ascii_alphanumeric() || " '()+,-./:=?".contains(c),
        // VisibleString.
        26 => (' '..='~').contains(&c),
        // BMPString: two bytes a character, so none that takes a surrogate
        // pair.
        30 => (c as u32) <= 0xffff,
        _ => true,
    }
}

/// A time of a day that exists, to the second, in UTC: `YYMMDDhhmmssZ`, or
/// `generalized`, `YYYYMMDDhhmmssZ` with a fraction that doesn't end in 0.
fn is_time(content: &[u8], generalized: bool) -> bool {
    let year_digits = if generalized { 4 } else { 2 };
    let Some((digits, rest)) = content.split_at_checked(year_digits + 10) else { return false };
    if !digits.iter().all(u8::is_ascii_digit) {
        return false;
    }
    let ends = match rest {
        [b'Z'] => true,
        [b'.', fraction @ .., b'1'..=b'9', b'Z'] if generalized => {
            fraction.iter().all(u8::is_ascii_digit)
        }
        _ => false,
    };
    let number = |digits: &[u8]| digits.iter().fold(0, |n, d| n * 10 + i64::from(d - b'0'));
    let (year, rest) = digits.split_at(year_digits);
    // Two digits of a year say 1950 to 2049. Read as 20xx, each keeps its
    // leap days.
    let year = if generalized { number(year) } else { 2000 + number(year) };
    let fields: Vec<i64> = rest.as_chunks::<2>().0.iter().map(|pair| number(pair)).collect();
    let [month, day, hour, minute, second] = fields[..] else { return false };
    if !ends || !(1..=12).contains(&month) || hour > 23 || minute > 59 || second > 59 {
        return false;
    }
    let days =
        days_from_civil(year + month / 12, month % 12 + 1, 1) - days_from_civil(year, month, 1);
    (1..=days).contains(&day)
}

/// One element as the strict reader sees it: where it starts, where its
/// content starts, and where it ends.
struct StrictElement {
    universal: bool,
    /// A JavaScript number: a long tag loses precision, as upstream's does.
    number: f64,
    constructed: bool,
    start: usize,
    content: usize,
    end: usize,
}

/// `readElement` (`cms/der.ts`): the element at `start`, which must end by
/// `limit`, or what is wrong with its header.
fn read_strict(bytes: &[u8], start: usize, limit: usize) -> Result<StrictElement, String> {
    let problem = |what: &str| Err(format!("{what} at byte {start}"));
    if start >= limit {
        return problem("nothing");
    }
    let first = bytes[start];
    let mut at = start + 1;
    let mut number = f64::from(first & 0x1f);
    if first & 0x1f == 0x1f {
        number = 0.0;
        if bytes.get(at) == Some(&0x80) {
            return problem("a tag with a spare leading byte");
        }
        loop {
            if at >= limit {
                return problem("a tag runs past the end");
            }
            let next = bytes[at];
            at += 1;
            number = number * 128.0 + f64::from(next & 0x7f);
            if next & 0x80 == 0 {
                break;
            }
        }
        if number < 31.0 {
            return problem("a tag below 31 in the long form");
        }
    }
    if at >= limit {
        return problem("no length");
    }
    let length_byte = bytes[at];
    at += 1;
    if length_byte == 0x80 {
        return problem("an indefinite length");
    }
    let mut length = usize::from(length_byte);
    if length_byte > 0x80 {
        let count = usize::from(length_byte & 0x7f);
        if count > limit - at {
            return problem("a length runs past the end");
        }
        if bytes[at] == 0 {
            return problem("a length with a spare leading byte");
        }
        // Past what an address holds, a length is past the end too.
        length = bytes[at..at + count].iter().fold(0usize, |length, &octet| {
            length.checked_mul(256).map_or(usize::MAX, |n| n.saturating_add(usize::from(octet)))
        });
        at += count;
        if length < 0x80 {
            return problem("a short length in the long form");
        }
    }
    if length > limit - at {
        return problem("content runs past the end");
    }
    Ok(StrictElement {
        universal: first >> 6 == UNIVERSAL,
        number,
        constructed: first & 0x20 != 0,
        start,
        content: at,
        end: at + length,
    })
}

/// A constructed element whose members are being read.
struct OpenElement {
    start: usize,
    at: usize,
    end: usize,
    is_set: bool,
    /// The member read last, by its offsets.
    last: Option<(usize, usize)>,
    /// Two members of a set are out of order. Said once every member is
    /// read, so a problem inside a later one is named first.
    out_of_order: bool,
}

/// `derProblem` (`cms/der.ts`): what makes `bytes` not one DER value, or
/// `None` when it is one.
///
/// [`from_ber`] and OpenSSL also read the looser encodings, so reading back
/// what was written never shows the difference; a strict reader refuses
/// them, and PAdES asks for DER in a signature's `/Contents`. This checks
/// that every length is definite and in its shortest form, that no string
/// or number is built of parts, that the members of a set are in ascending
/// order, and that each value is one its type can hold. A universal type
/// with no rule here is a problem too, so nothing passes unchecked. It does
/// not look inside an octet string or a bit string, and can't tell what a
/// value under a tag of its own is.
///
/// The bytes may be anybody's. Open elements are kept in a list and not on
/// the stack, so no depth of nesting overflows it.
pub fn der_problem(bytes: &[u8]) -> Option<String> {
    let root = match read_strict(bytes, 0, bytes.len()) {
        Ok(root) => root,
        Err(problem) => return Some(problem),
    };
    if root.end != bytes.len() {
        return Some(format!("{} bytes after the value", bytes.len() - root.end));
    }
    let mut open: Vec<OpenElement> = Vec::new();
    match opened(bytes, &root) {
        Ok(element) => open.extend(element),
        Err(problem) => return Some(problem),
    }
    while let Some(element) = open.last_mut() {
        if element.at >= element.end {
            if element.out_of_order {
                return Some(format!(
                    "the members of a set out of order at byte {}",
                    element.start
                ));
            }
            open.pop();
            continue;
        }
        let member = match read_strict(bytes, element.at, element.end) {
            Ok(member) => member,
            Err(problem) => return Some(problem),
        };
        if element.is_set
            && let Some((start, end)) = element.last
            && bytes[start..end] > bytes[member.start..member.end]
        {
            element.out_of_order = true;
        }
        element.last = Some((member.start, member.end));
        element.at = member.end;
        match opened(bytes, &member) {
            Ok(inner) => open.extend(inner),
            Err(problem) => return Some(problem),
        }
    }
    None
}

/// `elementProblem` up to an element's members: `Some` when it has members
/// left to read, `Err` for what is wrong with it.
fn opened(bytes: &[u8], element: &StrictElement) -> Result<Option<OpenElement>, String> {
    let &StrictElement { universal, number, constructed, start, content, end } = element;
    let built_of_members = number == f64::from(SEQUENCE) || number == f64::from(SET);
    if !constructed {
        if !universal {
            return Ok(None);
        }
        if built_of_members {
            return Err(format!("a sequence or set that is not built of members at byte {start}"));
        }
        return match content_problem(number, &bytes[content..end]) {
            Ok(None) => Ok(None),
            Ok(Some(problem)) => Err(format!("{problem} at byte {start}")),
            Err(()) => Err(format!(
                "a value of universal type {}, which has no rule here, at byte {start}",
                crate::number_text(number)
            )),
        };
    }
    if universal && !built_of_members {
        return Err(format!(
            "a value of universal type {} built of parts at byte {start}",
            crate::number_text(number)
        ));
    }
    Ok(Some(OpenElement {
        start,
        at: content,
        end,
        is_set: universal && number == f64::from(SET),
        last: None,
        out_of_order: false,
    }))
}

/// A malformed-input error shaped like asn1js's.
pub fn schema_error(target: &str) -> Error {
    Error::new(format!("Object's schema was not verified against input data for {target}"))
}
