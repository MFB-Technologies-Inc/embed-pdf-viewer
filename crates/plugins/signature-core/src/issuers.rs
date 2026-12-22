//! `issuers.ts`: who issued whom among the certificates a file offers,
//! found through an index and checked once each, within limits. A file
//! decides how many certificates it carries and how they name each other,
//! so every search here has a bound, and reaching one is said, never
//! passed over.
//!
//! pkijs compares certificates by object identity; here a certificate is
//! its position in a `pool: &[Certificate]` that the caller owns, as
//! `trust.rs` has always modelled them.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

use unicode_normalization::UnicodeNormalization as _;

use crate::cert::{Certificate, Name, string_prep};
use crate::crypto;
use crate::oids;

/// `MAX_OFFERED_CERTIFICATES`: the most certificates a file may offer for
/// one certificate's path: what its signature carries, what the document's
/// validation data holds, and any fetched since. Past it, no path is
/// searched and the trust is unknown.
pub const MAX_OFFERED_CERTIFICATES: usize = 1000;

/// `MAX_ISSUER_CANDIDATES`: the most certificates a file may offer as one
/// certificate's issuer, by the issuer's name or its key identifier.
/// Anchors the trust port gives don't count.
pub const MAX_ISSUER_CANDIDATES: usize = 50;

/// `MAX_SIGNATURE_CHECKS`: the most checks, in one validation, of whether a
/// certificate's signature holds under another certificate's key.
pub const MAX_SIGNATURE_CHECKS: usize = 1000;

/// `SearchLimitReached`: a limit above was reached. Nothing more is
/// searched, and the message says which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchLimitReached(pub String);

/// `SignatureChecks`: whether one certificate's signature holds under
/// another's key, each pair checked once for a whole validation, within
/// [`MAX_SIGNATURE_CHECKS`]. A check depends only on the certificate and the
/// issuer's key, so certificates that share a key share their checks.
/// Upstream memoises a promise; verification here is synchronous, so the
/// answer itself is kept.
#[derive(Debug, Default)]
pub struct SignatureChecks {
    results: RefCell<HashMap<(String, String), bool>>,
    made: Cell<usize>,
}

impl SignatureChecks {
    pub fn new() -> SignatureChecks {
        SignatureChecks::default()
    }

    /// `signedBy`: does `issuer`'s key verify `certificate`'s signature?
    /// `Err` when this is a new check and the limit is spent.
    pub fn signed_by(
        &self,
        certificate: &Certificate,
        issuer: &Certificate,
    ) -> Result<bool, SearchLimitReached> {
        let key = (hex(&certificate.raw), hex(&issuer.spki.raw));
        if let Some(&result) = self.results.borrow().get(&key) {
            return Ok(result);
        }
        if self.made.get() >= MAX_SIGNATURE_CHECKS {
            return Err(SearchLimitReached(format!(
                "more than {MAX_SIGNATURE_CHECKS} certificate signatures would have to be checked: too many to check"
            )));
        }
        self.made.set(self.made.get() + 1);
        #[cfg(feature = "harness")]
        counted::bump(|c| c.checks += 1);
        // pkijs's `certificate.verify(issuer)`, a rejection read as false.
        let result = crypto::verify_with_public_key(
            &certificate.tbs,
            &certificate.signature,
            &issuer.spki,
            &certificate.signature_algorithm,
            None,
        ) == Ok(true);
        self.results.borrow_mut().insert(key, result);
        Ok(result)
    }
}

/// `OfferedCertificates`: the certificates a search may look through, in
/// the order offered, found by name and by key identifier.
pub struct OfferedCertificates<'a> {
    pool: &'a [Certificate],
    position: HashMap<usize, usize>,
    by_subject: HashMap<String, Vec<usize>>,
    by_key_identifier: HashMap<String, Vec<usize>>,
    /// Those the trust port gave rather than the file.
    anchors: HashSet<usize>,
}

impl<'a> OfferedCertificates<'a> {
    /// `certificates` are positions in `pool`, in the order offered; a
    /// position given twice counts once, where it first appears.
    pub fn new(
        pool: &'a [Certificate],
        certificates: &[usize],
        anchors: HashSet<usize>,
    ) -> OfferedCertificates<'a> {
        let mut offered = OfferedCertificates {
            pool,
            position: HashMap::new(),
            by_subject: HashMap::new(),
            by_key_identifier: HashMap::new(),
            anchors,
        };
        for (index, &id) in certificates.iter().enumerate() {
            if offered.position.contains_key(&id) {
                continue;
            }
            offered.position.insert(id, index);
            offered.by_subject.entry(name_key(&pool[id].subject)).or_default().push(id);
            if let Some(identifier) = key_identifier_of(&pool[id]) {
                offered.by_key_identifier.entry(identifier).or_default().push(id);
            }
        }
        offered
    }

    /// The certificates the positions point into.
    pub fn pool(&self) -> &'a [Certificate] {
        self.pool
    }

    /// `named`: the certificates whose subject is `name`, in the order
    /// offered.
    pub fn named(&self, name: &Name) -> &[usize] {
        self.by_subject.get(&name_key(name)).map_or(&[], Vec::as_slice)
    }

    /// `reachedFrom`: `certificate`, and every offered certificate reached
    /// up from it by issuer name.
    pub fn reached_from(&self, certificate: usize) -> HashSet<usize> {
        let mut order = vec![certificate];
        let mut reached = HashSet::from([certificate]);
        let mut looked = HashSet::new();
        let mut index = 0;
        while index < order.len() {
            let name = name_key(&self.pool[order[index]].issuer);
            index += 1;
            if !looked.insert(name.clone()) {
                continue;
            }
            for &other in self.by_subject.get(&name).map_or(&[][..], Vec::as_slice) {
                if reached.insert(other) {
                    order.push(other);
                }
            }
        }
        reached
    }

    /// `couldHaveIssued`: the certificates that could have issued
    /// `certificate`, in the order offered, before any signature is
    /// checked. When it names its issuer's key identifier, a certificate
    /// that states its own is one when the two agree, whatever its name,
    /// and one that states none is one when its subject is the issuer's
    /// name. When it names its issuer only by that issuer's own issuer and
    /// serial number, none is. Otherwise, one is when its subject is the
    /// issuer's name. `Err` when the file offers more than
    /// [`MAX_ISSUER_CANDIDATES`].
    pub fn could_have_issued(&self, certificate: usize) -> Result<Vec<usize>, SearchLimitReached> {
        let authority = authority_of(&self.pool[certificate]);
        if authority == Authority::IssuerAndSerial {
            return Ok(Vec::new());
        }
        let by_name = self.named(&self.pool[certificate].issuer).iter().copied().filter(|&c| {
            authority == Authority::Unnamed || key_identifier_of(&self.pool[c]).is_none()
        });
        let Authority::KeyIdentifier(key) = &authority else {
            return self.within_limit(certificate, by_name.collect());
        };
        let by_key = self.by_key_identifier.get(key).map_or(&[][..], Vec::as_slice);
        let mut seen = HashSet::new();
        let mut candidates: Vec<usize> =
            by_name.chain(by_key.iter().copied()).filter(|&id| seen.insert(id)).collect();
        candidates.sort_by_key(|id| self.position[id]);
        self.within_limit(certificate, candidates)
    }

    /// `namedAsIssuerOf`: the certificates named as `certificate`'s issuer,
    /// in the order offered. `Err` when the file offers more than
    /// [`MAX_ISSUER_CANDIDATES`].
    pub fn named_as_issuer_of(&self, certificate: usize) -> Result<Vec<usize>, SearchLimitReached> {
        let named = self.named(&self.pool[certificate].issuer).to_vec();
        self.within_limit(certificate, named)
    }

    fn within_limit(
        &self,
        certificate: usize,
        candidates: Vec<usize>,
    ) -> Result<Vec<usize>, SearchLimitReached> {
        let from_file = candidates.iter().filter(|c| !self.anchors.contains(c)).count();
        if from_file > MAX_ISSUER_CANDIDATES {
            return Err(SearchLimitReached(format!(
                "more than {MAX_ISSUER_CANDIDATES} certificates could have issued \"{}\": too many to check",
                name_of(&self.pool[certificate])
            )));
        }
        Ok(candidates)
    }
}

/// `IssuerGraph`: the verified issuers of every certificate reached up from
/// a target, each in the order offered. A certificate that signed itself
/// has none. Built once per target, whatever anchors its paths may end at.
pub struct IssuerGraph<'a> {
    pool: &'a [Certificate],
    /// Each certificate's issuers, in the order the certificates were
    /// reached.
    issuers: Vec<(usize, Vec<usize>)>,
    index: HashMap<usize, usize>,
    /// The certificates each one issued, the inverse of `issuers`.
    issued: HashMap<usize, Vec<usize>>,
}

impl<'a> IssuerGraph<'a> {
    /// `IssuerGraph.of`: every certificate reachable up from `target` among
    /// `offered`. `Err` when a certificate has more than
    /// [`MAX_ISSUER_CANDIDATES`] that could have issued it, or when the
    /// checks' limit is spent.
    pub fn of(
        target: usize,
        offered: &OfferedCertificates<'a>,
        checks: &SignatureChecks,
    ) -> Result<IssuerGraph<'a>, SearchLimitReached> {
        #[cfg(feature = "harness")]
        counted::bump(|c| c.graphs += 1);
        let pool = offered.pool();
        let mut issuers: Vec<(usize, Vec<usize>)> = Vec::new();
        let mut index: HashMap<usize, usize> = HashMap::new();
        let mut pending = vec![target];
        while let Some(certificate) = pending.pop() {
            if index.contains_key(&certificate) {
                continue;
            }
            if signed_itself(&pool[certificate], checks)? {
                index.insert(certificate, issuers.len());
                issuers.push((certificate, Vec::new()));
                continue;
            }
            let mut up = Vec::new();
            for candidate in offered.could_have_issued(certificate)? {
                if same_tbs(&pool[candidate], &pool[certificate]) {
                    continue;
                }
                if checks.signed_by(&pool[certificate], &pool[candidate])? {
                    up.push(candidate);
                }
            }
            index.insert(certificate, issuers.len());
            pending.extend(&up);
            issuers.push((certificate, up));
        }
        let mut issued: HashMap<usize, Vec<usize>> = HashMap::new();
        for (certificate, up) in &issuers {
            for &issuer in up {
                issued.entry(issuer).or_default().push(*certificate);
            }
        }
        Ok(IssuerGraph { pool, issuers, index, issued })
    }

    /// `pathTo`: the path from `target` to `anchor`, as each certificate's
    /// next one: at every step the first issuer, in the order offered, that
    /// is one step closer to the anchor, and the anchor itself for the last
    /// step. Empty when no path leads there. Walk it from `target` for the
    /// order.
    pub fn path_to(&self, target: usize, anchor: usize) -> HashMap<usize, usize> {
        let steps = self.steps_to(anchor);
        let mut next = HashMap::new();
        let mut current = target;
        let mut step = steps.get(&current).copied();
        while let Some(own) = step.filter(|&s| s > 0) {
            let up = if own == 1 {
                anchor
            } else {
                self.issuers[self.index[&current]]
                    .1
                    .iter()
                    .copied()
                    .find(|issuer| steps.get(issuer) == Some(&(own - 1)))
                    .expect("a certificate a step from the anchor has an issuer one step closer")
            };
            next.insert(current, up);
            current = up;
            step = Some(own - 1);
        }
        next
    }

    /// `stepsTo`: how many issuers up `anchor` is, for each certificate of
    /// the graph that leads to it.
    fn steps_to(&self, anchor: usize) -> HashMap<usize, usize> {
        let mut steps = HashMap::new();
        let mut queue: Vec<usize> = self
            .issuers
            .iter()
            .map(|(certificate, _)| *certificate)
            .filter(|&certificate| same_tbs(&self.pool[certificate], &self.pool[anchor]))
            .collect();
        for &certificate in &queue {
            steps.insert(certificate, 0);
        }
        let mut index = 0;
        while index < queue.len() {
            let issuer = queue[index];
            index += 1;
            for &certificate in self.issued.get(&issuer).map_or(&[][..], Vec::as_slice) {
                if steps.contains_key(&certificate) {
                    continue;
                }
                steps.insert(certificate, steps[&issuer] + 1);
                queue.push(certificate);
            }
        }
        steps
    }
}

/// `signedItself`: its issuer is its subject, and its own key verifies it.
pub fn signed_itself(
    certificate: &Certificate,
    checks: &SignatureChecks,
) -> Result<bool, SearchLimitReached> {
    Ok(same_name(&certificate.issuer, &certificate.subject)
        && checks.signed_by(certificate, certificate)?)
}

/// `sameName`: attribute by attribute, in order, the same type, and the
/// same text after pkijs's string preparation and Unicode normalization,
/// or, for a value that isn't text, the same bytes.
pub fn same_name(left: &Name, right: &Name) -> bool {
    name_key(left) == name_key(right)
}

/// `nameOf`: the certificate's common name, or what stands for one.
pub fn name_of(certificate: &Certificate) -> String {
    crate::signers::certificate_common_name(&certificate.raw)
        .ok()
        .flatten()
        .unwrap_or_else(|| "a certificate without a common name".into())
}

/// `nameKey`: a name as one string, the same for two names exactly when
/// [`same_name`] says so. The twelve string kinds pkijs compares as text
/// (`Node::is_string`) are `[type, "text", NFC(stringPrep(value))]`,
/// anything else `[type, "bytes", hex]`. pkijs compares prepared text by
/// collation, which holds composed and decomposed spellings equal; NFC
/// gives both one key.
fn name_key(name: &Name) -> String {
    let attributes: Vec<serde_json::Value> = name
        .attributes
        .iter()
        .map(|(kind, value)| match value.text() {
            Some(text) => {
                serde_json::json!([kind, "text", string_prep(&text).nfc().collect::<String>()])
            }
            None => serde_json::json!([kind, "bytes", hex(&value.raw)]),
        })
        .collect();
    serde_json::Value::Array(attributes).to_string()
}

/// `keyIdentifierOf`: the key identifier a certificate states for itself.
fn key_identifier_of(certificate: &Certificate) -> Option<String> {
    let extension = certificate
        .extensions
        .as_ref()?
        .iter()
        .find(|e| e.oid == oids::SUBJECT_KEY_IDENTIFIER && e.parsed().is_some())?;
    Some(hex(&extension.parsed()?.octets()))
}

/// How a certificate names its issuer beyond the issuer's name.
#[derive(Debug, PartialEq)]
enum Authority {
    KeyIdentifier(String),
    IssuerAndSerial,
    Unnamed,
}

/// `authorityOf`.
fn authority_of(certificate: &Certificate) -> Authority {
    match certificate.authority_key_identifier() {
        Some(aki) => match aki.key_identifier {
            Some(key) => Authority::KeyIdentifier(hex(&key)),
            None if aki.authority_cert_issuer => Authority::IssuerAndSerial,
            None => Authority::Unnamed,
        },
        None => Authority::Unnamed,
    }
}

/// `sameTbs`.
fn same_tbs(left: &Certificate, right: &Certificate) -> bool {
    left.tbs == right.tbs
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    })
}

/// What a validation did, counted on this thread, for tests that check how
/// much work a search does (upstream counts it with `vi.spyOn`). A test
/// harness item: a host that builds without `harness` has none of it.
#[cfg(feature = "harness")]
#[doc(hidden)]
pub mod counted {
    use std::cell::RefCell;

    #[derive(Clone, Debug, Default, PartialEq)]
    pub struct Counted {
        /// Signature checks made (`Certificate.prototype.verify`).
        pub checks: usize,
        /// Issuer graphs built (`IssuerGraph.of`).
        pub graphs: usize,
        /// How many certificates the chain engine was handed, per run
        /// (`CertificateChainValidationEngine.prototype.verify`).
        pub handed: Vec<usize>,
        /// Names compared one to one (`RelativeDistinguishedNames.isEqual`).
        pub names_compared: usize,
    }

    thread_local! {
        static COUNTED: RefCell<Counted> = RefCell::default();
    }

    pub(crate) fn bump(change: impl FnOnce(&mut Counted)) {
        COUNTED.with(|counted| change(&mut counted.borrow_mut()));
    }

    /// What was counted since the last `take`, and start again.
    pub fn take() -> Counted {
        COUNTED.with(|counted| std::mem::take(&mut *counted.borrow_mut()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::der;

    fn name(common_name: &str) -> Name {
        let encoded = der::sequence(&[der::set(&[der::sequence(&[
            der::oid("2.5.4.3"),
            der::utf8_string(common_name),
        ])])]);
        Name::read(&der::from_ber(&encoded).unwrap()).unwrap()
    }

    // The outcome cases of `path-limits.test.ts:576` and `:596` are vectors
    // (`core/signature-paths.json`); these pin the name rules they rest on.
    // ts: packages/core/signature/test/path-limits.test.ts:576
    #[test]
    fn a_composed_and_a_decomposed_spelling_are_one_name() {
        let (composed, decomposed) = (name("Caf\u{e9}"), name("Cafe\u{301}"));
        assert!(same_name(&composed, &decomposed));
        assert!(composed.is_equal(&decomposed));
        assert!(!same_name(&composed, &name("Cafe")));
    }

    // ts: packages/core/signature/test/path-limits.test.ts:596
    #[test]
    fn names_are_the_same_after_string_preparation() {
        assert!(same_name(&name("Prepared  Anchor"), &name(" prepared anchor ")));
    }
}
