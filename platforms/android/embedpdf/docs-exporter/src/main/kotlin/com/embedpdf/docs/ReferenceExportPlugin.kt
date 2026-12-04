package com.embedpdf.docs

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.buildJsonArray
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.jetbrains.dokka.CoreExtensions
import org.jetbrains.dokka.DokkaConfiguration.DokkaSourceSet
import org.jetbrains.dokka.analysis.kotlin.KotlinAnalysisPlugin
import org.jetbrains.dokka.base.DokkaBase
import org.jetbrains.dokka.base.resolvers.local.LocationProvider
import org.jetbrains.dokka.base.signatures.SignatureProvider
import org.jetbrains.dokka.model.DClasslike
import org.jetbrains.dokka.model.DEnumEntry
import org.jetbrains.dokka.model.DFunction
import org.jetbrains.dokka.model.DModule
import org.jetbrains.dokka.model.DProperty
import org.jetbrains.dokka.model.DTypeAlias
import org.jetbrains.dokka.model.DisplaySourceSet
import org.jetbrains.dokka.model.Documentable
import org.jetbrains.dokka.model.WithConstructors
import org.jetbrains.dokka.model.doc.DocTag
import org.jetbrains.dokka.model.doc.DocumentationLink
import org.jetbrains.dokka.model.doc.NamedTagWrapper
import org.jetbrains.dokka.model.doc.Sample
import org.jetbrains.dokka.model.doc.TagWrapper
import org.jetbrains.dokka.model.doc.Text
import org.jetbrains.dokka.pages.ContentNode
import org.jetbrains.dokka.pages.ContentText
import org.jetbrains.dokka.pages.RootPageNode
import org.jetbrains.dokka.plugability.DokkaContext
import org.jetbrains.dokka.plugability.DokkaPlugin
import org.jetbrains.dokka.plugability.DokkaPluginApiPreview
import org.jetbrains.dokka.plugability.PluginApiPreviewAcknowledgement
import org.jetbrains.dokka.transformers.documentation.DocumentableTransformer
import org.jetbrains.dokka.transformers.pages.PageTransformer

@OptIn(DokkaPluginApiPreview::class)
class ReferenceExportPlugin : DokkaPlugin() {
    private lateinit var module: DModule

    val capture by extending {
        CoreExtensions.documentableTransformer providing {
            DocumentableTransformer { original, _ ->
                module = original
                original
            }
        }
    }

    val export by extending {
        CoreExtensions.pageTransformer providing { context ->
            PageTransformer { root ->
                ReferenceExport().write(module, context, root)
                root
            }
        }
    }

    override fun pluginApiPreviewAcknowledgement() = PluginApiPreviewAcknowledgement
}

private class ReferenceExport {
    fun write(original: DModule, context: DokkaContext, root: RootPageNode) {
        val module = context.configuration.moduleName
        val documents = sequenceOf(original).flatMap(::declarations)
            .sortedBy { it.dri.toString() }
            .toList()
        check(documents.isNotEmpty()) { "Dokka found no declarations for $module" }

        val matches = documents.flatMap { document ->
            document.documentation.flatMap { (source, docs) ->
                docs.children.filterIsInstance<Sample>().map { source to it.name }
            }
        }.distinct()
        val samples = if (matches.isEmpty()) emptyMap() else resolveSamples(context, matches)
        val base = checkNotNull(context.plugin(DokkaBase::class))
        val signatures = context.single(base.signatureProvider)
        val location = context.single(base.locationProviderFactory).getLocationProvider(root)
        val snapshot = buildJsonArray {
            documents.forEach { add(record(it, module, samples, signatures, location)) }
        }
        val output = context.configuration.outputDir.resolve("reference-model.json")
        output.parentFile.mkdirs()
        output.writeText(Json { prettyPrint = true }.encodeToString(snapshot) + "\n")
    }

    private fun resolveSamples(
        context: DokkaContext,
        matches: List<Pair<DokkaSourceSet, String>>,
    ): Map<Pair<DokkaSourceSet, String>, String> {
        val analysis = checkNotNull(context.plugin(KotlinAnalysisPlugin::class))
        return context.single(analysis.sampleAnalysisEnvironmentCreator).use {
            matches.associateWith { (source, name) ->
                val sample = checkNotNull(resolveSample(source, name)) { "Unresolved Dokka sample $name" }
                sample.body.lineSequence()
                    .filterNot { it.trimStart().matches(Regex("// (region [\\w-]+|endregion)")) }
                    .joinToString("\n")
            }
        }
    }

    private fun declarations(node: Documentable): Sequence<Documentable> = sequence {
        yield(node)
        val constructors = (node as? WithConstructors)?.constructors.orEmpty()
        (node.children + constructors).distinctBy { it.dri }.forEach { yieldAll(declarations(it)) }
    }

    private fun record(
        node: Documentable,
        module: String,
        samples: Map<Pair<DokkaSourceSet, String>, String>,
        signatures: SignatureProvider,
        location: LocationProvider,
    ) = buildJsonObject {
        put("id", node.dri.toString())
        put("module", module)
        put("kind", node.javaClass.simpleName)
        put("title", node.name)
        put("owner", node.dri.classNames)
        put("package", node.dri.packageName)
        put("callable", node.dri.callable?.toString())
        if (node is DClasslike || node is DEnumEntry || node is DFunction || node is DProperty || node is DTypeAlias) {
            put("declaration", buildJsonArray {
                signatures.signature(node).forEach { add(kotlinx.serialization.json.JsonPrimitive(signatureText(it))) }
            })
        }
        put("documentation", buildJsonObject {
            node.documentation.entries.sortedBy { it.key.sourceSetID.toString() }.forEach { (source, docs) ->
                put(source.sourceSetID.toString(), buildJsonArray {
                    docs.children.forEach { add(wrapper(source, it, samples, location)) }
                })
            }
        })
    }

    private fun signatureText(node: ContentNode): String =
        if (node is ContentText) node.text else node.children.joinToString("", transform = ::signatureText)

    private fun wrapper(
        source: DokkaSourceSet,
        tag: TagWrapper,
        samples: Map<Pair<DokkaSourceSet, String>, String>,
        location: LocationProvider,
    ): JsonObject = buildJsonObject {
        put("type", tag.javaClass.simpleName)
        if (tag is NamedTagWrapper) put("name", tag.name)
        if (tag is Sample) put("compiled", samples.getValue(source to tag.name))
        put("root", content(tag.root, DisplaySourceSet(source), location))
    }

    private fun content(tag: DocTag, source: DisplaySourceSet, location: LocationProvider): JsonObject = buildJsonObject {
        put("type", tag.javaClass.simpleName)
        if (tag is Text) put("text", tag.body)
        if (tag is DocumentationLink) {
            put("target", tag.dri.toString())
            put("resolved", location.resolve(tag.dri, setOf(source), null))
        }
        put("attributes", buildJsonObject {
            tag.params.toSortedMap().forEach { (key, value) -> put(key, value) }
        })
        put("children", buildJsonArray {
            tag.children.forEach { add(content(it, source, location)) }
        })
    }
}
