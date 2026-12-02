# Known gaps

These are the places where the .NET packages stop short today, and what to do about each.

NativeAOT publishing is validated on `linux-x64` and `linux-arm64` only. CI runs the packages
framework-dependent on `osx-arm64` and `win-x64`, and their NativeAOT runs are a later change. If
you publish NativeAOT there, test the published binary yourself.

`EmbedPDF.Scripting.Jint` reports six trim and AOT warnings when you publish NativeAOT: IL2104
and IL3053 for the Jint assembly, and IL2026 from four of Jint's own members. They come from
Jint's .NET interop and JSON paths, which the package never turns on, and scripts run in the
native binary. An app that needs no document JavaScript leaves the package out and publishes with
no warnings.

The duplicate, movability and remeasure members of
<xref:EmbedPDF.AnnotationCapability>, <xref:EmbedPDF.AnnotationSelectionCapability> and
<xref:EmbedPDF.FormCapability> have no counterpart in the Swift package yet. Code that you share
across both platforms can't rely on them.
