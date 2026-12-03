# Names that overlap Apple frameworks

Which of the package's type names clash with an Apple framework's, and how to write around them.

Only two names clash, and both are deprecated aliases:

| Name | Framework | What happens | Workaround |
|---|---|---|---|
| ``PDFDocument`` | PDFKit | ambiguous for type lookup | write `EmbedPDF.PDFDocument`, or use ``DocumentInfo`` |
| `Annotation` | MapKit with SwiftUI (iOS 17, macOS 14) | ambiguous for type lookup | write `EmbedPDF.Annotation`, or use ``AnnotationRecord`` |

Every other name has no clash, including ``Rect``, ``Point``, ``Size``, ``PageInfo``, ``Quad``
and `Camera`. None collides with the Swift standard library. ``Point``, ``Size`` and ``Rect``
aren't CoreGraphics' `CGPoint`, `CGSize` and `CGRect`, so they never meet them.

A clash only shows in a file that imports both modules. When one does, write the module name:
`EmbedPDF.Rect`.

## The two renamed types

The document record is ``DocumentInfo``. It was `PDFDocument` until 2026-10-16, which PDFKit also
declares, so any file that imported both modules got "'PDFDocument' is ambiguous for type lookup
in this context".

The annotation read record is ``AnnotationRecord`` for the same reason. It was `Annotation`, and
MapKit's SwiftUI overlay declares a generic `Annotation` view, so a file importing EmbedPDF,
SwiftUI and MapKit couldn't write `[Annotation]`. Reads now hand out ``AnnotationInfo``, a typed
struct over the record.

Both old names stay as deprecated aliases until a future release, not yet chosen. They keep old
code compiling only in files that don't import the clashing framework.

## How this was checked

We compiled a probe that imports `EmbedPDF` and one Apple framework and uses each unqualified
public type name in a type position. It covered the 600 top-level public names `EmbedPDF` and
`EmbedPDFUI` declare or re-export, and 687 further public names in the generated layer under
them. The frameworks were Foundation, CoreGraphics, CoreImage, CoreText, SwiftUI, PDFKit, AppKit,
UIKit (iOS 17 simulator SDK), MapKit, Combine, Observation, UniformTypeIdentifiers, Security and
Vision, then SwiftUI, MapKit, PDFKit and AppKit together.

> Note: The probe ran on Xcode 27.2 (Swift 6.4.2) against a stub module that declares the same
> names, so it tests name lookup and not the types themselves. A name added since then hasn't
> been probed.
