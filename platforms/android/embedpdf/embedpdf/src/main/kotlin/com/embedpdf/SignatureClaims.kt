package com.embedpdf

/**
 * One fact the holder of a key states inside a signature: its kind, a dotted object identifier
 * (`oid`), and its `values`, each one DER element.
 *
 * Make one with [claimedEmailAddress], [claimedText] or [claimedBytes], and read it with [text] or
 * [bytes].
 *
 * It's the signer's own word. A valid signature proves that the holder of the key wrote it, not that
 * it's true: anyone can state any email address. Say so wherever you show it.
 */
public typealias SignatureClaimedAttribute = uniffi.epdf_plugin_signature.SignatureClaimedAttribute
/**
 * Why a [SignatureVerdict]'s claims can't be read: the same kind is stated twice (`REPEATED`), or
 * they can't be decoded (`UNREADABLE`). It doesn't make the signature invalid.
 */
public typealias SignatureClaimedAttributesProblem = uniffi.epdf_plugin_signature.SignatureClaimedAttributesProblem
/**
 * States the facts a signature carries about its signer, beside the key: see [PdfViewer.setSigner],
 * [SignatureCapability.sign] and [SignatureCapability.finish].
 *
 * `claimedAttributes()` is called on the viewer's thread, once, as a signing starts. Return at once,
 * and don't wait there for a call to the viewer, which never ends. What it throws ends the signing
 * before the key is asked, and a [PdfException] keeps its code.
 *
 * `SignatureClaimsProvider { listOf(claimedEmailAddress(user.email)) }` makes one from a lambda.
 */
public typealias SignatureClaimsProvider = uniffi.epdf_plugin_signature.SignatureClaimsProvider

/** A [SignatureClaimsProvider] that states what [claims] returns as each signing starts. */
public fun SignatureClaimsProvider(claims: () -> List<SignatureClaimedAttribute>): SignatureClaimsProvider =
    object : SignatureClaimsProvider {
        override fun claimedAttributes(): List<SignatureClaimedAttribute> = claims()
    }

/**
 * States the signer's [email] address, the way other PDF apps read one.
 *
 * @throws PdfException with [PdfException.Code.INVALID_INPUT] for text that isn't an address a
 *   signature can hold.
 */
public fun claimedEmailAddress(email: String): SignatureClaimedAttribute = claimed("email address", email) {
    uniffi.epdf_plugin_signature.claimedEmailAddress(email)
}

/**
 * States [text] as the fact named [oid], a dotted object identifier.
 *
 * @throws PdfException with [PdfException.Code.INVALID_INPUT] for an [oid] that can't be used, or
 *   text with half of a surrogate pair, which has no UTF-8 form.
 */
public fun claimedText(oid: String, text: String): SignatureClaimedAttribute = claimed("text", oid, text) {
    uniffi.epdf_plugin_signature.claimedText(oid, text)
}

/**
 * States [bytes] as the fact named [oid], a dotted object identifier.
 *
 * @throws PdfException with [PdfException.Code.INVALID_INPUT] for an [oid] that can't be used.
 */
public fun claimedBytes(oid: String, bytes: ByteArray): SignatureClaimedAttribute = claimed("identifier", oid) {
    uniffi.epdf_plugin_signature.claimedBytes(oid, bytes)
}

/** The identifier of the claim [claimedEmailAddress] makes. */
public fun claimedEmailAddressOid(): String = uniffi.epdf_plugin_signature.claimedEmailAddressOid()

/** The text this states, or `null` when it states something else. The signer's own word: nothing verifies it. */
public fun SignatureClaimedAttribute.text(): String? = uniffi.epdf_plugin_signature.claimedTextOf(this)

/** The bytes this states, or `null` when it states something else. The signer's own word: nothing verifies it. */
public fun SignatureClaimedAttribute.bytes(): ByteArray? = uniffi.epdf_plugin_signature.claimedBytesOf(this)

/** Runs [make] once every string in [strings] can reach it whole. */
private fun claimed(what: String, vararg strings: String, make: () -> SignatureClaimedAttribute): SignatureClaimedAttribute {
    strings.forEach { requireWellFormed("the claimed $what", it) }
    return try {
        make()
    } catch (e: Exception) {
        throw PdfException.from(e)
    }
}

/**
 * Refuses half of a surrogate pair. The bindings' encoder throws for one too, but with
 * `operation-failed` and a message about input lengths.
 */
private fun requireWellFormed(what: String, value: String) {
    if (!Charsets.UTF_8.newEncoder().canEncode(value)) {
        throw PdfException(PdfException.Code.INVALID_INPUT, "$what has half of a surrogate pair", "EncodingError")
    }
}

/** [provider] with whatever it throws passed on under its own code: an exception the bindings don't know loses it. */
internal class GuardedClaims(private val provider: SignatureClaimsProvider) : SignatureClaimsProvider {
    override fun claimedAttributes(): List<SignatureClaimedAttribute> =
        try {
            provider.claimedAttributes().onEach { requireWellFormed("a claim's identifier", it.oid) }
        } catch (e: ViewerException) {
            throw e
        } catch (e: Throwable) {
            val error = PdfException.from(e)
            throw ViewerExceptionKernel(wellFormed(error.name), wellFormed(error.code.value), wellFormed(error.detail))
        }
}
