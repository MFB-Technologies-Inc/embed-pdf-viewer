//! `revocation/pool.ts`: everything a document offers for checking its
//! signatures, certificates, OCSP responses and CRLs, wherever they sit.
//! Nothing in it is trusted for where it was found.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::bytes::Bytes;
use epdf_kernel::engine::DocumentHandle;
use serde_json::Value;

use super::addresses::cannot_be_revoked;
use super::answer::{AnswerCheck, AnswerKind, RevocationAnswer, check_revocation_answer};
use super::status::{Status, revocation_status_at};
use crate::cert::Certificate;
use crate::issuers::SignatureChecks;
use crate::parse::CarriedRevocation;
use crate::trust::HeldPath;

/// `PooledAnswer`: an answer, and whether the document already holds it.
#[derive(Clone, Debug, PartialEq)]
pub struct PooledAnswer {
    pub answer: RevocationAnswer,
    /// False for an answer from outside the file.
    pub in_file: bool,
}

/// What each answer says about one certificate, keyed by its DER and its issuer's.
type Checked = HashMap<(Vec<u8>, Vec<u8>), Vec<Rc<AnswerCheck>>>;

#[derive(Default)]
struct PoolState {
    /// In the order offered: DER, the certificate, whether it is in the file.
    certificates: Vec<(Vec<u8>, Certificate, bool)>,
    answers: Vec<Rc<PooledAnswer>>,
    /// What each answer says about one certificate, keyed by both DERs.
    checked: Checked,
}

/// `ValidationPool`.
#[derive(Clone, Default)]
pub struct ValidationPool {
    state: Rc<RefCell<PoolState>>,
    /// `storeLimit`: a store too large to read leaves every path unchecked,
    /// even if the CMS carries a chain. The engine's message when it was.
    pub store_limit: Option<String>,
    /// `checks`: whether one certificate's signature holds under another's
    /// key, as paths are searched. Each pair is checked once for every
    /// signature, timestamp and pass of one validation, within one limit,
    /// so every clone of the pool shares them.
    pub checks: Rc<SignatureChecks>,
}

impl ValidationPool {
    /// `new ValidationPool(storeLimit)`.
    pub fn new(store_limit: Option<String>) -> ValidationPool {
        ValidationPool { store_limit, ..ValidationPool::default() }
    }

    /// The signature checks every path search of this validation shares.
    pub fn checks(&self) -> &SignatureChecks {
        &self.checks
    }

    /// Every certificate offered, each once.
    pub fn certificates(&self) -> Vec<Certificate> {
        self.state.borrow().certificates.iter().map(|(_, c, _)| c.clone()).collect()
    }

    /// Whether a certificate with this DER was offered from the file.
    pub fn certificate_in_file(&self, der: &[u8]) -> Option<bool> {
        self.state.borrow().certificates.iter().find(|(d, _, _)| d == der).map(|(_, _, f)| *f)
    }

    /// `addCertificate`: bytes that are not a certificate are left out, and
    /// false comes back.
    pub fn add_certificate_der(&self, der: &[u8], in_file: bool) -> bool {
        if self.state.borrow().certificates.iter().any(|(d, _, _)| d == der) {
            return true;
        }
        match Certificate::from_ber(der) {
            Ok(certificate) => {
                self.state.borrow_mut().certificates.push((der.to_vec(), certificate, in_file));
                true
            }
            Err(_) => false,
        }
    }

    /// `addCertificate` with a parsed certificate.
    pub fn add_certificate(&self, certificate: &Certificate, in_file: bool) {
        let mut state = self.state.borrow_mut();
        if !state.certificates.iter().any(|(d, _, _)| d == &certificate.raw) {
            state.certificates.push((certificate.raw.clone(), certificate.clone(), in_file));
        }
    }

    /// `addAnswer`: an answer as it was stored or sent.
    pub fn add_answer(&self, kind: AnswerKind, der: &[u8], in_file: bool) -> Rc<PooledAnswer> {
        let mut state = self.state.borrow_mut();
        if let Some(found) =
            state.answers.iter().find(|a| a.answer.kind == kind && a.answer.der == der)
        {
            return found.clone();
        }
        let answer =
            Rc::new(PooledAnswer { answer: RevocationAnswer { kind, der: der.to_vec() }, in_file });
        state.answers.push(answer.clone());
        answer
    }

    /// `addCarried`: what a CMS carries itself.
    pub fn add_carried(&self, certificates: &[Certificate], revocation: &CarriedRevocation) {
        for certificate in certificates {
            self.add_certificate(certificate, true);
        }
        for der in &revocation.ocsp_responses {
            self.add_answer(AnswerKind::Ocsp, der, true);
        }
        for der in &revocation.crls {
            self.add_answer(AnswerKind::Crl, der, true);
        }
    }

    /// Every answer offered, in order.
    pub fn answers(&self) -> Vec<Rc<PooledAnswer>> {
        self.state.borrow().answers.clone()
    }

    /// `checksFor`: what each answer says about `certificate`, which
    /// `issuer` issued, each answer checked once.
    pub fn checks_for(
        &self,
        certificate: &Certificate,
        issuer: &Certificate,
    ) -> Vec<(Rc<PooledAnswer>, Rc<AnswerCheck>)> {
        let answers = self.answers();
        let key = (certificate.raw.clone(), issuer.raw.clone());
        let mut checks = self.state.borrow_mut().checked.remove(&key).unwrap_or_default();
        for answer in &answers[checks.len()..] {
            checks.push(Rc::new(check_revocation_answer(&answer.answer, certificate, issuer)));
        }
        let out = answers.into_iter().zip(checks.iter().cloned()).collect();
        self.state.borrow_mut().checked.insert(key, checks);
        out
    }
}

fn byte_list(value: &Value, key: &str) -> Vec<Vec<u8>> {
    value
        .get(key)
        .and_then(Value::as_array)
        .map(|list| {
            list.iter().map(|v| Bytes::from_json(v).map(|b| b.0).unwrap_or_default()).collect()
        })
        .unwrap_or_default()
}

/// What a pool is read for (`'validate' | 'collect'`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PoolPurpose {
    Validate,
    Collect,
}

/// `readValidationPool`: what a document's validation data holds (its
/// security store), read as the document is now. An engine that can't read
/// validation data offers none. An oversized store stops collection;
/// validation can still check the signed bytes and report why trust is
/// unknown, so for [`PoolPurpose::Validate`] a `PayloadTooLarge` read gives
/// a pool whose `store_limit` is the engine's message.
pub async fn read_validation_pool(
    doc: &Rc<dyn DocumentHandle>,
    purpose: PoolPurpose,
) -> Result<ValidationPool, Error> {
    let pool = ValidationPool::new(None);
    match doc.call("signatures.getValidationInfo", None, vec![]).await {
        Ok(stored) => {
            for der in byte_list(&stored, "certificates") {
                pool.add_certificate_der(&der, true);
            }
            for der in byte_list(&stored, "ocspResponses") {
                pool.add_answer(AnswerKind::Ocsp, &der, true);
            }
            for der in byte_list(&stored, "crls") {
                pool.add_answer(AnswerKind::Crl, &der, true);
            }
        }
        Err(error)
            if purpose == PoolPurpose::Validate && error.code() == Some("PayloadTooLarge") =>
        {
            return Ok(ValidationPool::new(Some(error.message)));
        }
        Err(error) if error.code() == Some("NotImplemented") => {}
        Err(error) => return Err(error),
    }
    Ok(pool)
}

/// `CertificateRevocation`: what the pool says about one certificate of a
/// path, at a moment.
#[derive(Clone, Debug)]
pub struct CertificateRevocation {
    pub status: Status,
    /// The answer that decided it; `None` for `unknown`.
    pub answer: Option<Rc<AnswerCheck>>,
    pub certificate: Vec<u8>,
    pub name: Option<String>,
    pub issuer: Vec<u8>,
    pub evidence: Option<Rc<PooledAnswer>>,
}

/// Which answers count: all of them, or only those in the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnswersFrom {
    Anywhere,
    File,
}

/// `pathRevocation`: what the pool's answers say at `at` about each
/// certificate of a validated path that can be withdrawn.
pub fn path_revocation(
    pool: &ValidationPool,
    path: &[Vec<u8>],
    at: f64,
    from: AnswersFrom,
) -> Result<Vec<CertificateRevocation>, Error> {
    // A certificate that is its own anchor comes back twice in a row.
    let links: Vec<&Vec<u8>> = path
        .iter()
        .enumerate()
        .filter(|(index, der)| *index == 0 || **der != path[index - 1])
        .map(|(_, der)| der)
        .collect();
    let certificates =
        links.iter().map(|der| Certificate::from_ber(der)).collect::<Result<Vec<_>, _>>()?;
    let mut rows = Vec::new();
    for index in 0..certificates.len().saturating_sub(1) {
        if cannot_be_revoked(&certificates[index]) {
            continue;
        }
        let checked: Vec<_> = pool
            .checks_for(&certificates[index], &certificates[index + 1])
            .into_iter()
            .filter(|(answer, _)| from == AnswersFrom::Anywhere || answer.in_file)
            .collect();
        let checks: Vec<&AnswerCheck> = checked.iter().map(|(_, c)| c.as_ref()).collect();
        let (status, decided) = revocation_status_at(&checks, at);
        rows.push(CertificateRevocation {
            status,
            answer: decided.map(|i| checked[i].1.clone()),
            certificate: links[index].clone(),
            name: crate::signers::certificate_common_name(links[index])?,
            issuer: links[index + 1].clone(),
            evidence: decided.map(|i| checked[i].0.clone()),
        });
    }
    Ok(rows)
}

/// `AskedPath`: a path that holds, as far as asking about it goes.
pub trait AskedPath {
    /// The validated certificates, the one judged first.
    fn path(&self) -> &[Vec<u8>];
    /// The certificates to ask about, the one judged first; `None` when
    /// nobody can be asked: a certificate trusted as it is whose issuer
    /// isn't at hand.
    fn asked(&self) -> Option<&[Vec<u8>]>;
}

impl AskedPath for HeldPath {
    fn path(&self) -> &[Vec<u8>] {
        &self.path
    }

    fn asked(&self) -> Option<&[Vec<u8>]> {
        self.asked.as_deref()
    }
}

/// `PathsRevocation`: what the answers say about the paths that hold, by the
/// rule that picks the one reported.
#[derive(Clone, Debug)]
pub struct PathsRevocation<'a, P> {
    /// The path whose answers count: the first that shows a withdrawal; else
    /// the first answered in full; else the first. `None` when no path
    /// holds.
    pub path: Option<&'a P>,
    /// Its rows, or `None` when nobody can be asked about it.
    pub rows: Option<Vec<CertificateRevocation>>,
    /// The rows of every path, for the code that fills in answers.
    pub all: Vec<CertificateRevocation>,
}

/// `pathsRevocation`: [`path_revocation`] for every path that holds, and the
/// one whose answers count. Adding a path can never hide a withdrawal
/// another one shows, and never turns an answered check into an unanswered
/// one.
pub fn paths_revocation<'a, P: AskedPath>(
    pool: &ValidationPool,
    paths: &'a [P],
    at: f64,
    from: AnswersFrom,
) -> Result<PathsRevocation<'a, P>, Error> {
    let mut each: Vec<Option<Vec<CertificateRevocation>>> = Vec::with_capacity(paths.len());
    for held in paths {
        each.push(match held.asked() {
            Some(asked) => Some(path_revocation(pool, asked, at, from)?),
            None => None,
        });
    }
    let index = counted(&each);
    let all = each.iter().flatten().flatten().cloned().collect();
    Ok(PathsRevocation { path: paths.get(index), rows: each.get(index).cloned().flatten(), all })
}

/// Which of the paths' rows count: the first that shows a withdrawal; else
/// the first answered in full; else the first. `None` is a path nobody can
/// be asked about.
fn counted(each: &[Option<Vec<CertificateRevocation>>]) -> usize {
    let showing = |test: &dyn Fn(&[CertificateRevocation]) -> bool| {
        each.iter().position(|rows| rows.as_deref().is_some_and(test))
    };
    let revoked = showing(&|rows| rows.iter().any(|row| row.status == Status::Revoked));
    let answered = showing(&|rows| rows.iter().all(|row| row.status == Status::Good));
    revoked.or(answered).unwrap_or(0)
}

/// `summarizeRevocation`: one answer for a whole path, with the reason
/// naming the certificate that decided it. `when` is "now" or a time.
pub fn summarize_revocation(
    rows: &[CertificateRevocation],
    when: &str,
) -> (Status, Option<String>) {
    let named = |row: &CertificateRevocation| {
        format!("\"{}\"", row.name.as_deref().unwrap_or("a certificate without a name"))
    };
    if let Some(revoked) = rows.iter().find(|r| r.status == Status::Revoked) {
        let (on, why) = match revoked.answer.as_deref() {
            Some(AnswerCheck::Revoked { revoked_at, reason, .. }) => (
                format!(" on {}", crate::der::iso_string(*revoked_at).unwrap_or_default()),
                reason.map(|r| format!(" ({r})")).unwrap_or_default(),
            ),
            _ => (String::new(), String::new()),
        };
        return (Status::Revoked, Some(format!("{} was withdrawn{on}{why}", named(revoked))));
    }
    if let Some(unknown) = rows.iter().find(|r| r.status == Status::Unknown) {
        return (
            Status::Unknown,
            Some(format!("no answer about {} speaks for {when}", named(unknown))),
        );
    }
    (Status::Good, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(statuses: &[Status]) -> Option<Vec<CertificateRevocation>> {
        Some(
            statuses
                .iter()
                .map(|&status| CertificateRevocation {
                    status,
                    answer: None,
                    certificate: Vec::new(),
                    name: None,
                    issuer: Vec::new(),
                    evidence: None,
                })
                .collect(),
        )
    }

    #[test]
    fn a_withdrawal_on_any_path_is_the_one_that_counts() {
        let each = [rows(&[Status::Good]), None, rows(&[Status::Good, Status::Revoked])];
        assert_eq!(counted(&each), 2);
    }

    #[test]
    fn without_a_withdrawal_the_first_path_answered_in_full_counts() {
        let each = [rows(&[Status::Unknown]), None, rows(&[Status::Good]), rows(&[])];
        assert_eq!(counted(&each), 2);
    }

    #[test]
    fn a_path_nobody_can_be_asked_about_is_never_answered_in_full() {
        assert_eq!(counted(&[None, rows(&[Status::Unknown])]), 0);
        assert_eq!(counted(&[None, rows(&[])]), 1);
    }

    #[test]
    fn with_nothing_answered_or_no_path_the_first_counts() {
        assert_eq!(counted(&[rows(&[Status::Unknown]), rows(&[Status::Good, Status::Unknown])]), 0);
        assert_eq!(counted(&[]), 0);
    }
}
