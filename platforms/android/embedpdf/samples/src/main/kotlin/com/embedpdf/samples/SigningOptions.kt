package com.embedpdf.samples

import android.util.Base64
import com.embedpdf.DocumentInfo
import com.embedpdf.FormFieldRef
import com.embedpdf.HostFailure
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.SignatureEventSignRequested
import com.embedpdf.SignatureMarkSource
import com.embedpdf.SignaturePoliciesOn
import com.embedpdf.SignatureSignInput
import com.embedpdf.SignatureTransport
import com.embedpdf.SignatureTransportCompletion
import com.embedpdf.SignatureTransportRequest
import com.embedpdf.SignatureTrustAnchor
import com.embedpdf.SignatureTrustAnswer
import com.embedpdf.SignatureTrustGapReason
import com.embedpdf.SignatureTrustPeriod
import com.embedpdf.SignatureTrustPort
import com.embedpdf.SignatureTrustSource
import com.embedpdf.SignatureTrustSourceAdobeApproved
import com.embedpdf.SignatureTrustSourceEuTrustedList
import com.embedpdf.SignatureTrustSourceGap
import com.embedpdf.SignatureTrustSourceTrustList
import com.embedpdf.SignatureTrustUse
import com.embedpdf.SignatureTrustedCertificate
import com.embedpdf.foreignTrust
import com.embedpdf.form
import com.embedpdf.setTimestampTrust
import com.embedpdf.setTrust
import com.embedpdf.signatures
import com.embedpdf.trustedCertificates
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.util.concurrent.Executors
import java.util.concurrent.TimeUnit
import javax.net.ssl.HttpsURLConnection
import javax.net.ssl.SSLSocketFactory
import org.json.JSONArray
import org.json.JSONObject

// Signing choices an app makes itself: asking first, its own transport, and trust from a server.

enum class SignChoice { SIGN, DRAW, CANCEL }

/** Asks what to do with a mark somebody put in a signature field. */
suspend fun askBeforeSigning(viewer: PdfViewer, document: DocumentInfo, ask: suspend (FormFieldRef) -> SignChoice) {
    // region ask
    // For a viewer built with .signature(SignatureConfig(mode = SignatureMode.ASK)).
    val signatures = viewer.signatures(document)
    signatures.observeEvents().collect { event ->
        if (event !is SignatureEventSignRequested) return@collect
        try {
            when (ask(event.field)) {
                SignChoice.SIGN -> signatures.sign(SignatureSignInput(field = event.field, mark = event.mark))
                SignChoice.DRAW -> signatures.fill(event.field, event.mark)
                // The field stays as it was.
                SignChoice.CANCEL -> Unit
            }
        } catch (e: PdfException) {
            println("nothing was signed: ${e.detail}")
        }
    }
    // endregion
}

/** Draws a mark, or takes it out again with `null`. */
suspend fun drawMark(viewer: PdfViewer, document: DocumentInfo, field: FormFieldRef, bytes: ByteArray?) {
    // region fill-mark
    val signatures = viewer.signatures(document)
    if (!signatures.canFill(field)) return
    if (bytes != null) signatures.fill(field, SignatureMarkSource(bytes)) else signatures.clearField(field)
    // endregion
}

/** Accepts timestamps from one authority, whatever else the viewer trusts. */
suspend fun trustOneTimestampAuthority(viewer: PdfViewer, trustList: SignatureTrustPort, authorityRoot: ByteArray) {
    // region timestamp-trust
    viewer.setTrust(trustList)
    // Certificates the app carries. A source that asks a server could fail in the middle of a signing.
    viewer.setTimestampTrust(
        trustedCertificates(listOf(SignatureTrustedCertificate(authorityRoot, uses = listOf(SignatureTrustUse.TIMESTAMPS)))),
    )
    // endregion
}

// region own-transport
/** Sends the viewer's timestamp and revocation requests with the app's client certificate. */
class ClientCertificateTransport(private val sockets: SSLSocketFactory) : SignatureTransport {
    private val exchanges = Executors.newCachedThreadPool()
    private val deadlines = Executors.newSingleThreadScheduledExecutor()

    // Called on the viewer's thread: return at once. The first answer counts, and any later one is ignored.
    override fun post(request: SignatureTransportRequest, completion: SignatureTransportCompletion) {
        exchanges.execute {
            val connection = try {
                URL(request.url).openConnection() as HttpURLConnection
            } catch (e: IOException) {
                completion.failed(HostFailure(e).detail)
                return@execute
            }
            // A read timeout alone would start again with every byte.
            val deadline = deadlines.schedule({
                completion.timedOut()
                connection.disconnect()
            }, request.timeoutMs.toLong(), TimeUnit.MILLISECONDS)
            try {
                if (connection is HttpsURLConnection) connection.sslSocketFactory = sockets
                connection.connectTimeout = request.timeoutMs.toInt()
                connection.instanceFollowRedirects = false
                connection.requestMethod = "POST"
                connection.doOutput = true
                connection.setRequestProperty("Content-Type", request.contentType)
                for (header in request.headers) connection.setRequestProperty(header.name, header.value)
                connection.outputStream.use { it.write(request.body) }
                val status = connection.responseCode
                // The engine decides what another status means, and doesn't need its body.
                val body = if (status in 200..299) read(connection, request.maxReplyBytes.toLong()) else ByteArray(0)
                if (body == null) completion.tooLarge() else completion.replied(status.toUShort(), body)
            } catch (e: SocketTimeoutException) {
                completion.timedOut()
            } catch (e: Exception) {
                completion.failed(HostFailure(e).detail)
            } finally {
                deadline.cancel(false)
                connection.disconnect()
            }
        }
    }

    /** The reply, or `null` once it's longer than [limit]. */
    private fun read(connection: HttpURLConnection, limit: Long): ByteArray? {
        val reply = ByteArrayOutputStream()
        val buffer = ByteArray(8192)
        connection.inputStream.use { input ->
            while (reply.size() <= limit) {
                val count = input.read(buffer)
                if (count < 0) return reply.toByteArray()
                reply.write(buffer, 0, count)
            }
        }
        return null
    }
}
// endregion

/** Asks the app's own server which entries of the trust lists could vouch for a signer. */
suspend fun trustServerLists(viewer: PdfViewer, askServer: suspend (String) -> String) {
    // region server-lists
    fun base64(bytes: ByteArray) = Base64.encodeToString(bytes, Base64.NO_WRAP)
    fun bytes(text: String) = Base64.decode(text, Base64.DEFAULT)
    fun strings(list: JSONArray?) = List(list?.length() ?: 0) { list!!.getString(it) }
    fun <T> objects(list: JSONArray?, read: (JSONObject) -> T) = List(list?.length() ?: 0) { read(list!!.getJSONObject(it)) }

    // The server checked the list's own signature. This device didn't, and `publisherChecked` says so.
    fun source(json: JSONObject): SignatureTrustSource {
        val name = json.getString("name")
        return when (json.getString("kind")) {
            "eu-trusted-list" -> SignatureTrustSourceEuTrustedList(
                name, json.getString("country"), json.getString("provider"), json.getString("service"),
                json.getString("serviceType"), false, json.getString("issuedAt"), json.getString("refreshedAt"),
            )
            "adobe-approved" -> SignatureTrustSourceAdobeApproved(name, false, json.getString("issuedAt"), json.getString("refreshedAt"))
            else -> SignatureTrustSourceTrustList(name, json.optString("list", name))
        }
    }
    fun anchor(json: JSONObject) = SignatureTrustAnchor(
        certificate = bytes(json.getString("certificate")),
        uses = strings(json.getJSONArray("uses")).map { SignatureTrustUse.valueOf(it.uppercase()) },
        source = source(json.getJSONObject("source")),
        // An empty list would match nothing, so a missing one has to stay `null`.
        policies = json.optJSONArray("policies")?.let(::strings),
        policiesOn = if (json.optString("policiesOn") == "signer") SignaturePoliciesOn.SIGNER else SignaturePoliciesOn.PATH,
        periods = json.optJSONArray("periods")?.let { periods ->
            objects(periods) { SignatureTrustPeriod(it.getString("from"), if (it.isNull("until")) null else it.getString("until")) }
        },
    )
    fun gap(json: JSONObject) = SignatureTrustSourceGap(
        source(json.getJSONObject("source")),
        SignatureTrustGapReason.entries.find { it.name == json.getString("reason").uppercase().replace('-', '_') } ?: SignatureTrustGapReason.OTHER,
        json.optString("detail"),
    )

    val lists = foreignTrust { request ->
        val question = JSONObject()
            .put("use", request.use.name.lowercase())
            .put("at", request.at)
            .put("atKind", request.atKind.name.lowercase())
            .put("certificate", base64(request.certificate))
            .put("candidates", JSONArray(request.candidates.map(::base64)))
        // When this throws, the viewer counts it as a gap: the signer reads UNKNOWN, not UNTRUSTED.
        val answer = JSONObject(askServer(question.toString()))
        SignatureTrustAnswer(
            anchors = objects(answer.getJSONArray("anchors"), ::anchor),
            missing = objects(answer.getJSONArray("missing"), ::gap),
            candidates = strings(answer.optJSONArray("candidates")).map(::bytes),
            restrictions = objects(answer.optJSONArray("restrictions"), ::anchor),
        )
    }
    viewer.setTrust(lists)
    // endregion
}
