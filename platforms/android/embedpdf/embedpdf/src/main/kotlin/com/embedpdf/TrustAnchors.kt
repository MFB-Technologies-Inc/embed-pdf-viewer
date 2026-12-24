package com.embedpdf

import android.content.res.AssetManager
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.io.ByteArrayInputStream
import java.io.FileNotFoundException
import java.io.IOException
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate

/**
 * Trust anchors your app supplies, such as your organisation's CA certificate. Pass them to
 * [PdfViewer.setTrust]. The system's own roots aren't consulted. Without anchors a good signature
 * reads [uniffi.epdf_plugin_signature.SignatureSummary.VALID_UNTRUSTED].
 *
 * With [uses] or [name] and at least one certificate, [PdfViewer.setTrust] sets them as their
 * [port], so the anchors vouch only for those uses and a verdict calls them by that name; a
 * certificate the engine can't read then throws `invalid-input` from `setTrust`, where the plain
 * path makes it a gap in the verdict. Otherwise `setTrust` takes them as a plain
 * [SignatureTrust]: each vouches for every use, and an empty list, named or not, is the same as
 * none (`UNKNOWN` with `NONE_CONFIGURED`).
 *
 * @property certificates the anchors, in the order given. A chain can end at any supplied
 *   certificate, including an intermediate. A signer's own certificate counts only when it signed
 *   itself: for one somebody issued, list the issuer with [trustedCertificates] and name the
 *   certificate in its `signers`. The verifier checks the path at the validation time.
 * @property uses what the anchors may vouch for; `null` for every use.
 * @property name the source a verdict names; `null` for the name in each certificate.
 * @sample com.embedpdf.samples.validateSignatures
 */
public class TrustAnchors @JvmOverloads constructor(
    public val certificates: List<X509Certificate>,
    public val uses: List<SignatureTrustUse>? = null,
    public val name: String? = null,
) : SignatureTrust {
    /**
     * Encodes each of the [certificates] as DER for validation.
     *
     * @throws java.security.cert.CertificateEncodingException if a certificate can't be encoded.
     */
    override fun anchors(): List<ByteArray> = certificates.map { it.encoded }

    /**
     * The anchors as a [SignatureTrustPort]: one [trustedCertificates] entry each, with [uses]
     * and [name].
     *
     * @throws java.security.cert.CertificateEncodingException if a certificate can't be encoded.
     */
    public fun port(): SignatureTrustPort =
        trustedCertificates(certificates.map { SignatureTrustedCertificate(it.encoded, uses, null, name) })

    /**
     * Builds trust anchors from asset files, PEM text or DER bytes.
     */
    public companion object {
        /**
         * The certificates in the asset files at [paths], each PEM or DER (one
         * or more certificates a file). Throws `not-found` for a missing asset
         * and `invalid-input` for one that holds no certificate.
         */
        public fun fromAssets(assets: AssetManager, paths: List<String>): TrustAnchors =
            TrustAnchors(paths.flatMap { path -> certificates(assets, path) })

        /**
         * The certificates in [pem], one or more `BEGIN CERTIFICATE` blocks,
         * as Swift's `TrustAnchors` takes them. Throws `invalid-input` for
         * text that holds no certificate.
         */
        public fun fromPem(pem: String): TrustAnchors {
            // Each block on its own: a provider may stop after the first one.
            val blocks = pemBlock.findAll(pem).map { it.groupValues[1].filterNot(Char::isWhitespace) }.toList()
            if (blocks.isEmpty()) {
                throw PdfException(PdfException.Code.INVALID_INPUT, "the PEM text holds no certificate", "UnreadableCertificate")
            }
            return TrustAnchors(
                blocks.flatMap { body ->
                    val der = try {
                        // The Kotlin decoder, since java.util.Base64 needs API 26.
                        kotlin.io.encoding.Base64.Default.decode(body)
                    } catch (e: IllegalArgumentException) {
                        throw PdfException(PdfException.Code.INVALID_INPUT, "the PEM text is not base64: ${readable(e)}", "UnreadableCertificate", e)
                    }
                    certificates("the PEM text") { ByteArrayInputStream(der) }
                },
            )
        }

        private val pemBlock = Regex("-----BEGIN CERTIFICATE-----([^-]*)-----END CERTIFICATE-----")

        /**
         * The certificates in [der], DER bytes (one certificate, or several
         * one after another). Throws `invalid-input` for bytes that hold no
         * certificate.
         */
        public fun fromBytes(der: ByteArray): TrustAnchors =
            TrustAnchors(certificates("the bytes") { ByteArrayInputStream(der) })

        private fun certificates(assets: AssetManager, path: String): List<X509Certificate> =
            certificates(path) { assets.open(path) }

        private fun certificates(source: String, open: () -> java.io.InputStream): List<X509Certificate> {
            val found = try {
                open().use { CertificateFactory.getInstance("X.509").generateCertificates(it) }
            } catch (e: FileNotFoundException) {
                throw PdfException(PdfException.Code.NOT_FOUND, "no asset $source", "FileNotFoundException", e)
            } catch (e: CertificateException) {
                throw PdfException(PdfException.Code.INVALID_INPUT, "$source is not a certificate: ${readable(e)}", "UnreadableCertificate", e)
            } catch (e: IOException) {
                throw PdfException(PdfException.Code.OPERATION_FAILED, readable(e), e.javaClass.simpleName, e)
            }
            val certificates = found.filterIsInstance<X509Certificate>()
            if (certificates.isEmpty()) {
                throw PdfException(PdfException.Code.INVALID_INPUT, "$source holds no certificate", "UnreadableCertificate")
            }
            return certificates
        }
    }
}

/**
 * A port of your own certificates, each with what it may vouch for and for which signers. An
 * entry without `uses` vouches for every use; one without `name` is called by the name in its
 * certificate. Throws `invalid-input` for an entry whose certificate can't be read
 * (`trustedCertificates(): entry N holds no certificate that can be read: ...`).
 */
public fun trustedCertificates(entries: List<SignatureTrustedCertificate>): SignatureTrustPort = try {
    uniffi.epdf_plugin_signature.trustedCertificates(entries)
} catch (e: Exception) {
    throw PdfException.from(e)
}

/**
 * One port for several. Every anchor keeps its own source, uses and limits; the order decides
 * only which source a verdict names when several vouch. A port that fails is a gap, and the
 * others still answer. With none, trust is unknown.
 */
public fun combineTrust(ports: List<SignatureTrustPort>): SignatureTrustPort =
    uniffi.epdf_plugin_signature.combineTrust(ports)

/**
 * Your own source of anchors, asked for every signature and timestamp checked, such as a list
 * your server keeps. Wrap it with [foreignTrust]. [trustAnchors] runs in a coroutine on
 * [Dispatchers.Default], never on the viewer's thread, so it may suspend. A throw, an [Error] or
 * a cancellation is a source that couldn't answer: the verdict names it among its gaps with the
 * thrown message, and trust is unknown unless another source vouches. The viewer keeps working.
 */
public fun interface SignatureTrustProvider {
    /** The anchors that could end the path of `request.certificate`, with what each may vouch for and where it comes from. */
    public suspend fun trustAnchors(request: SignatureTrustRequest): SignatureTrustAnswer
}

/** A port over your own [provider], asked for every signature and every timestamp checked. */
public fun foreignTrust(provider: SignatureTrustProvider): SignatureTrustPort =
    uniffi.epdf_plugin_signature.foreignTrust(SignatureTrustProviderBridge(provider))

/**
 * A [SignatureTrustProvider] as the engine calls it. The engine asks on its own thread and
 * waits for the completion, so the call returns at once and the provider runs in a coroutine.
 * Nothing it throws crosses back: that would end the viewer's thread.
 */
internal class SignatureTrustProviderBridge(
    private val provider: SignatureTrustProvider,
) : uniffi.epdf_plugin_signature.SignatureTrustProvider {
    // Not a viewer's scope: one port can be set on several viewers and outlive each.
    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Default)

    override fun trustAnchors(request: SignatureTrustRequest, completion: uniffi.epdf_plugin_signature.SignatureTrustCompletion) {
        val job = scope.launch {
            try {
                completion.finish(provider.trustAnchors(request))
            } catch (e: CancellationException) {
                completion.failWith(HostFailure(e))
                throw e
            } catch (e: Throwable) {
                completion.failWith(HostFailure(e))
            }
        }
        // A job cancelled before it ran its body still answers.
        job.invokeOnCompletion { cause -> if (cause != null) completion.failWith(HostFailure(cause)) }
    }
}
