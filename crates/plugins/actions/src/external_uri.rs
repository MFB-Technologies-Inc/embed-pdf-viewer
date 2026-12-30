//! `packages/framework/web/src/external-uri.ts`: URI hygiene for links a PDF
//! supplies. A document's `/URI` can carry anything (`javascript:`, `file:`,
//! `data:`, custom app schemes); only the allowlisted schemes may be opened.
//! A native host's `address_of` is this function, as the browser's is the
//! TypeScript one.

use epdf_acrojs::js;

/// The schemes a document link legitimately opens.
pub const DEFAULT_ALLOWED_URI_SCHEMES: [&str; 4] = ["http:", "https:", "mailto:", "tel:"];

/// `sanitizeExternalUri(uri, allowedSchemes)`: the absolute address to open
/// when its scheme is allowed, else `None`. A scheme-relative `//host` and a
/// bare `www.` host become https, as an address bar reads them. Anything else
/// without a scheme is relative to the document (`/help`, `page2.html`), which
/// has no address to resolve it against, so it opens nothing. A scheme may be
/// given with or without its trailing colon.
///
/// The TypeScript also refuses what `new URL` can't parse. This checks the
/// part of that which a web address needs, a host and a port that can be one.
/// It doesn't refuse a malformed IPv4 address (`https://1.2.3.4.5`) or a label
/// that isn't valid IDNA.
pub fn sanitize_external_uri(uri: &str, allowed_schemes: &[&str]) -> Option<String> {
    let address = absolute(js::trim(uri))?;
    let scheme = scheme_of(&address)?.to_ascii_lowercase();
    let allowed = allowed_schemes
        .iter()
        .any(|allowed| allowed.strip_suffix(':').unwrap_or(allowed).eq_ignore_ascii_case(&scheme));
    let parses = match scheme.as_str() {
        "http" | "https" => has_web_host(&address[scheme.len() + 1..]),
        _ => true,
    };
    (allowed && parses).then_some(address)
}

/// `absoluteUri(uri)`.
fn absolute(uri: &str) -> Option<String> {
    if scheme_of(uri).is_some() {
        Some(uri.to_owned())
    } else if uri.starts_with("//") {
        Some(format!("https:{uri}"))
    } else if uri.get(..4).is_some_and(|start| start.eq_ignore_ascii_case("www.")) {
        Some(format!("https://{uri}"))
    } else {
        None
    }
}

/// The scheme a URI names (RFC 3986: a letter, then letters, digits, `+`,
/// `-` or `.`), as written.
fn scheme_of(uri: &str) -> Option<&str> {
    let (scheme, _) = uri.split_once(':')?;
    let named = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
    named.then_some(scheme)
}

/// Whether the URL parser finds a host in what follows `https:`. It drops
/// tabs and newlines, and takes any run of slashes, of either kind, before it.
fn has_web_host(rest: &str) -> bool {
    let rest: String = rest.chars().filter(|c| !matches!(c, '\t' | '\n' | '\r')).collect();
    let rest = rest.trim_start_matches(['/', '\\']);
    let authority = rest.split(['/', '\\', '?', '#']).next().unwrap_or_default();
    let host_and_port = authority.rsplit('@').next().unwrap_or_default();
    let (host, port) = match host_and_port.rfind(']') {
        Some(end) => host_and_port.split_at(end + 1),
        None => host_and_port.split_at(host_and_port.find(':').unwrap_or(host_and_port.len())),
    };
    let port_fits = match port.strip_prefix(':') {
        None => port.is_empty(),
        Some(port) => {
            let digits = port.trim_start_matches('0');
            digits.is_empty()
                || digits.bytes().all(|b| b.is_ascii_digit()) && digits.parse::<u16>().is_ok()
        }
    };
    let host_fits = match host.strip_prefix('[') {
        Some(v6) => v6.strip_suffix(']').is_some_and(|v6| v6.parse::<std::net::Ipv6Addr>().is_ok()),
        None => percent_decoded(host).is_some_and(|host| {
            !host.is_empty()
                && !host.chars().any(|c| c <= ' ' || c == '\x7f' || "#/:<>?@[\\]^|%".contains(c))
        }),
    };
    port_fits && host_fits
}

/// The host with its percent escapes read; `None` when they aren't UTF-8. A
/// `%` that starts no escape stays, and no host has one.
fn percent_decoded(host: &str) -> Option<String> {
    let bytes = host.as_bytes();
    let hex = |at: usize| bytes.get(at).and_then(|b| (*b as char).to_digit(16));
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        match (bytes[at], hex(at + 1), hex(at + 2)) {
            (b'%', Some(high), Some(low)) => {
                out.push((high * 16 + low) as u8);
                at += 3;
            }
            (byte, ..) => {
                out.push(byte);
                at += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPENS: [&str; 7] = [
        "http://example.com/a",
        "https://example.com/a",
        "HTTPS://EXAMPLE.COM/a",
        "mailto:someone@example.com",
        "tel:+15551234567",
        "//example.com/scheme-relative",
        "www.example.com",
    ];

    const OPENS_NOTHING: [&str; 17] = [
        "javascript:alert(1)",
        " JavaScript:alert(1)",
        "java\tscript:alert(1)",
        "file:///etc/passwd",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:msgbox(1)",
        "blob:https://example.com/0f2a",
        "intent://scan#Intent;scheme=zxing;end",
        "acrobat:open",
        "",
        // Relative to the document: never read against the host page.
        "account/delete?id=1",
        "/admin",
        "../settings",
        "./help",
        "page2.html",
        "?tab=billing",
        "#top",
    ];

    fn sanitize(uri: &str) -> Option<String> {
        sanitize_external_uri(uri, &DEFAULT_ALLOWED_URI_SCHEMES)
    }

    // ts: packages/framework/web/test/external-uri.test.ts:52
    #[test]
    fn lets_http_https_mailto_and_tel_through() {
        for uri in OPENS {
            assert!(sanitize(uri).is_some(), "{uri}");
        }
    }

    // ts: packages/framework/web/test/external-uri.test.ts:56
    #[test]
    fn refuses_every_other_scheme_and_an_address_relative_to_the_document() {
        for uri in OPENS_NOTHING {
            assert_eq!(sanitize(uri), None, "{uri}");
        }
    }

    // ts: packages/framework/web/test/external-uri.test.ts:60
    #[test]
    fn opens_an_address_without_a_scheme_on_https_as_an_address_bar_does() {
        for (uri, address) in [
            ("//example.com/a", "https://example.com/a"),
            ("www.example.com", "https://www.example.com"),
            (" WWW.example.com/a?b=1 ", "https://WWW.example.com/a?b=1"),
            ("https://example.com/a", "https://example.com/a"),
        ] {
            assert_eq!(sanitize(uri).as_deref(), Some(address));
        }
    }

    #[test]
    fn refuses_a_web_address_without_a_host_or_with_a_port_that_is_none() {
        for uri in [
            "https:",
            "https://",
            "http://?q",
            "https://user@/a",
            "https://a b.test",
            "https://a%2Fb.test",
            "https://a%zz.test",
            "https://a.test:port",
            "https://a.test:65536",
            "https://[::1",
            "https://[nope]",
            "//",
        ] {
            assert_eq!(sanitize(uri), None, "{uri}");
        }
        for uri in [
            "https:a.test",
            "https:///a.test",
            "https://user:pw@a.test:8080/x?y#z",
            "https://a.test:",
            "https://a.test:0",
            "https://a.test:00080/",
            "https://[::1]:80/",
            "https://b\u{fc}cher.test/",
            "https://a%41.test/",
        ] {
            assert_eq!(sanitize(uri).as_deref(), Some(uri));
        }
    }

    #[test]
    fn a_custom_allowlist_takes_schemes_with_or_without_the_colon() {
        assert_eq!(
            sanitize_external_uri("myapp://open", &["myapp"]).as_deref(),
            Some("myapp://open")
        );
        assert_eq!(sanitize_external_uri("https://a.test", &["myapp:"]), None);
    }
}
