# Getting started

Add the package and show a PDF in a SwiftUI reader, then add a tool picker, an outline and form
input one step at a time.

The engine runs inside your app. This example opens a local PDF offline without uploading it.
See <doc:Security> for the requests your configuration can make.

Each screen holds one document. Give it `.id(url)` where you present it, as in
`ReaderScreen(url: url).id(url)`, with the PDF's file URL. Open only while the model is idle.
The screen can reappear with edits still in memory. Save them before changing the URL.
Changing it gives the file a new model and cancels the old view's task.

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/ShowAReader")

## Choose where to start

| You want | Use | Your part |
|---|---|---|
| a reader that works now | `PDFReaderView`, as above | the toolbar and panels around it |
| your own layout | `StageReaderView` and the other views in `EmbedPDFUI`, or the models in `EmbedPDFModels` with UIKit or AppKit | every view, and running the models |
| no interface | ``PDFViewer`` from `EmbedPDF` | everything the user sees |

You can start with the first and drop down later, since all three share the same viewer.

## Add the package

> Important: The package needs Xcode 27.1 or later.

Add `https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git` in Xcode or in
your `Package.swift`. Choose an exact version, such as `0.0.0-swift.23`. The
[Swift package tags](https://github.com/MFB-Technologies-Inc/embed-pdf-swift/tags) list newer ones.

In a `Package.swift`:

```swift
// In the package's dependencies
.package(url: "https://github.com/MFB-Technologies-Inc/embed-pdf-swift.git", exact: "0.0.0-swift.23")
// In the target's dependencies
.product(name: "EmbedPDF", package: "embed-pdf-swift"),
.product(name: "EmbedPDFUI", package: "embed-pdf-swift"),
```

The package runs on iOS 17 and macOS 14 or later. An Intel Mac can't run the iOS simulator build.
Choose from three products:

- `EmbedPDF`, the viewer and its typed capabilities. Every app imports it.
- `EmbedPDFModels`, observable models on the main actor. It imports no SwiftUI, so a UIKit or
  AppKit app can drive them too.
- `EmbedPDFUI`, the SwiftUI reader and the views it's built from. It re-exports
  `EmbedPDFModels` but not `EmbedPDF`, so a SwiftUI app imports `EmbedPDF` and `EmbedPDFUI`.

> Note: With the upcoming feature `MemberImportVisibility` on
> (`SWIFT_UPCOMING_FEATURE_MEMBER_IMPORT_VISIBILITY` in Xcode), also add `import EmbedPDFBindings` to
> each file that uses a member of a type such as ``DocumentInfo`` or ``Point``. Those types are
> declared in that module, and without the import the compiler reports "property 'id' is not available
> due to missing import of defining module 'EmbedPDFBindings'". The snippets in these articles leave
> it out. There's no product to add: the module comes with `EmbedPDF`.

## Let a macOS app read the file

A sandboxed macOS app opens a file only where its entitlements reach. Turn them on under
Signing & Capabilities, App Sandbox:

- User Selected File, Read Only or Read/Write, for a file the user picks with `fileImporter` or
  an open panel.
- The folder's own entitlement when the file sits in a protected folder, such as Downloads
  Folder for a file in `~/Downloads`. User Selected File alone doesn't reach it.
- Outgoing Connections (Client) to open a remote URL.

Use HTTPS for remote documents. With the standard URL session, App Transport Security can block
a plain HTTP request unless your app has an exception for that host in `Info.plist`.

On iOS there's no entitlement to add, but a file the user picks needs security-scoped access around
the open. <doc:OpeningAndSaving> shows it.

Without the entitlements the open ends in `.failed`, and the error's `detail` carries the reason
the read was refused.

## Show a PDF

`PDFReaderModel` starts its own viewer on the first open. You can't start it earlier through the
model. It reuses the viewer for one document at a time and builds the models a reader shows.
`PDFReaderView` follows the model's `phase`. It shows progress while loading, a password prompt
for a locked PDF, the error after a failure and the pages once the document is ready.

`open` never throws. The outcome is the model's `phase`, so there's nothing to catch. To open
bytes you already hold, call `open(data, name:)` instead of `open(url)`.

`PDFReaderModel()` turns on the default features, `.all`: search, text selection, tools and
links. Each feature installs only the plugins it needs. The `EmbedPDFUI` documentation's article
on the reader covers what each feature does to touch, and how to handle a tapped web link.

A UIKit or AppKit app shows the same reader by hosting `PDFReaderView` in a `UIHostingController`
or an `NSHostingView`. To draw the pages with your own views instead, start from the
`EmbedPDFModels` article on using the models with UIKit and AppKit.

## Add a tool picker

You choose which tools to offer and where to put the picker. With the default features, a ready
session already has a `ToolModel`. Give it to a `ToolPicker`:

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/AddAToolPicker")

`.tools` installs interaction (`pointer`, `pan`, `zoom`) and annotation (`ink`, `square`, `freeText`
and `note`, among others). You don't make a `ToolModel` or an `InteractionCapability` yourself.

Keep `.selection` with `.tools` for highlighting and other text tools. Without selection the
reader skips `highlight`, `underline`, `strikeout`, `squiggly`, `insertText`, `replaceText` and
`redact`, even for area redaction. Their buttons stay disabled.

`ToolPicker` shows each tool you name with your label. It disables unregistered tools, such as
form tools without `.forms`. ``ToolID/builtIn`` lists more tools than any one reader registers.
For custom buttons, run the `ToolModel`'s `task()` in your view's `.task` or `isDisabled(_:)`
stays `true` for every tool.

## Add zoom and share buttons

The session's viewer has the rest. ``PDFViewer/pageZoom(for:)`` gives the zoom steps and the level, and
``PDFViewer/save(_:mode:)`` the edited PDF as bytes.

This example uses the default reader, which has no form editors. For a reader with `.forms`,
finish and verify the field writes before offering the saved copy.

The system requests the PDF bytes when it prepares the transfer. Edits after the tap can be
included. For a copy fixed at the tap, prepare the bytes first.

> Warning: This incremental copy includes the original PDF, even after you remove content.
> If earlier content must stay private, follow <doc:OpeningAndSaving> and verify the saved
> copy before sharing.

Keep one `SharedPDF` with the open reader. The toolbar can disappear and return while the
system prepares the transfer. Keep the document open and the reader alive until it finishes.

@Snippet(path: "EmbedPDF/Snippets/PanelsAndToolbars/ZoomAndShareToolbar")

<doc:PanelsAndToolbars> goes on from here, and <doc:Commands> gives an action of your own a label, a
state and a shortcut.

## Add an outline

The features cover search, selection, tools, links and forms. For any other plugin, add it with
`configure:` and build its model from the session's viewer. Here the outline plugin feeds an
`OutlinePanel` in a sidebar:

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/AddAnOutline")

The outline belongs to one reader. Wait for its session to become ready, even if the user has
to unlock the PDF first. Looking up the capability takes one more async step per open. The
sidebar shows progress while it waits.

Undo and redo follow the same pattern. `.tools` makes edits but doesn't install history.
Add `history()` in `configure:` and keep the model and any error on the screen.

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/AddUndoAndRedo", slice: "setup")

Put the reader in a `NavigationStack` and attach the toolbar to `PDFReaderView`.

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/AddUndoAndRedo", slice: "controls")

Alongside the task that opens the file, watch for a ready session and make its `HistoryModel`.

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/AddUndoAndRedo", slice: "observe")

`HistoryControls` binds Command-Z to undo and Shift-Command-Z to redo, and runs the model's
`task()` itself. A menu command or button of your own calls `undo()` and `redo()` on the same
model; don't run `task()` a second time.

Attachments follow the same steps: add `attachment()` in `configure:`, then make an
`AttachmentModel(viewer:attachments:)` for `AttachmentPanel`. <doc:Plugins> has a table of
every plugin, its model and its view.

## Make it yours

<doc:Plugins> has one configuration that sets the layout, the colors, the features and a button together.

| Change | How |
|---|---|
| Your brand color | `AccentColor` in the asset catalog, and `.tint(_:)` for the controls (<doc:Theming>) |
| Selection, search and field colors | <doc:Theming> |
| The words in the controls | your app's string catalog (<doc:Translations>) |
| What the reader can do | `features:` and `configure:` |
| Something over each page | the reader's page overlay |
| Buttons, panels and tools | your own, around the reader (<doc:PanelsAndToolbars>) |

The search bar's place and its buttons are fixed. To move them, leave `.search` out and lay out a
`SearchBar` yourself, as the `EmbedPDFUI` article on building your own reader describes.

## What the package includes

SwiftPM downloads the prebuilt `EmbedPDFBindings.xcframework.zip` (about 125 MiB) from the
pinned release and checks its checksum. You don't need to build Rust. It includes `ios-arm64`,
`ios-arm64-simulator` and `macos-arm64_x86_64`.

The engine adds about 48 MB to an iOS app, or 21 MB zipped. Disabling features or plugins
doesn't shrink the binary. App Store Connect shows each device's size after upload.

### Upgrade the package

> Important: These are preview versions, numbered `0.0.0-swift.<n>`, and any of them can rename or remove a
> call. That's why the version is exact. Before you move to a newer one, read `RELEASE_NOTES.md` in the package's
> repository, at the tag of each version you skip as well: a "Breaking changes" section, when there is one, says what to
> rewrite, and "Changed" and "Corrected" can matter too. Then build, since most breaks are compiler errors, and try your own documents.

Check any command, tool, category or panel IDs you store when you upgrade. They're strings, so a
renamed ID can break a saved toolbar even when the app still compiles.

## Take form input

Use `PDFReaderModel(features: [.all, .forms])` to show form controls on each page.
`.forms` isn't part of `.all`. Tapping an enabled signature box sets a target.
Your app supplies the signing step (see <doc:Signatures>).

A field can take another edit while a write is pending. In your own controls, call
``FormCapability/setValue(_:for:)`` for one change at a time in the order you received them.
Handle errors and check the result's `status`. A form can return `.rejected` without throwing.

Pause input before saving. Await the field writes your app started. Call
`await session.form?.commitDrafts()` to finish pending text drafts. That call doesn't wait for
every button or choice action.

Check `draft(for:)` for text the layer kept. A failed write can leave no draft if its
page unloaded or its box became disabled. Keep the answers you need and compare them with
`FormCapability.value(of:)` before saving. For a checkbox with several boxes, check each
widget's `toggle?.checked` against the intended answer. Resolve any differences first.
A later write can clear `error` or `lastRejection`. See <doc:FormsAndSignatures>.

## Work with the viewer directly

Under the reader is ``PDFViewer``, your handle to the engine. It isn't a view. Use it for work
with no interface, such as reading or searching a document on a background task, or to reach a
capability the reader's models don't wrap. A reader's viewer is the session's `viewer`.

Here `url` is the file URL of an unlocked PDF.

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/SearchADocument")

You build a viewer from a ``ViewerConfigBuilder`` that names the plugins you want, then call
``PDFViewer/start()`` once before you open anything.

`open(_:name:password:activate:sync:syncStorage:annotationNamePrefix:)` gives you a ``DocumentInfo``, a tab in the viewer.
Check `document.status` before using it. A locked file can return `.locked` without throwing.
<doc:OpeningAndSaving> shows how to unlock it and check for `.ready`. Pass the ready document
to every call that works on one document, including each plugin's accessor, such as
``PDFViewer/search(for:)``. The accessor returns a capability, here a
``SearchCapability``, that keeps the viewer alive for as long as you hold it.

Call ``PDFViewer/destroy()`` when you're done. It closes every document and finishes every
stream the viewer handed out. After destruction, calls that need the running viewer throw
``PDFError/Code/instanceClosed``. The immediate stage movement calls in <doc:ViewingPages> do nothing.

You can make the viewer and start it before you have a document, such as at launch, so that the first open has less to wait for.

In a unit test, use the real engine: it runs on the Mac and in a simulator. Make a viewer, `start()` it, open a small PDF from the
test bundle, and `destroy()` it, once per test. A test of scrolling or zoom also calls ``StageCapability/setViewportSize(_:)``, because
without a view the stage has no size.

> Note: Most document calls are `async` and safe from any task or actor. The engine runs on a
> thread of its own and starts your calls in the order you make them, but a call that waits on
> document work, such as an open, a save or a close, can finish after a later call.

A plugin you don't name isn't installed, and its accessor throws ``PDFError/Code/unsupported``.
Here `data` holds a PDF's bytes from a file or the network. Add a builder method for each plugin
you call.

@Snippet(path: "EmbedPDF/Snippets/Plugins/ConfigureAndNavigate")

<doc:Plugins> lists every plugin, what it needs beside it, and what your app provides.

## From a PDF to a saved copy

Here is one document without a view, from opening it to saving a copy. `url` is the PDF and `output` is where
the copy goes. Use a new output URL so the write can't overwrite the original or an earlier copy.
This example assumes an unlocked PDF.

@Snippet(path: "EmbedPDF/Snippets/GettingStarted/WalkThroughADocument")

Each step has a guide: <doc:OpeningAndSaving>, <doc:Rendering>, <doc:Text> for reading and searching, and
<doc:Annotations>.

## When something doesn't show up

| You see | The mistake | The fix |
|---|---|---|
| Making the ``PDFViewer`` throws ``PDFError/Code/operationFailed``, with `requires capability "interaction"` | A plugin is missing that another one needs | Add the one it names. <doc:Plugins> has the list. Use `interaction()` for the `interactionPlugin()` named in the message |
| An accessor throws ``PDFError/Code/unsupported``, with `No capability "search"` | The plugin isn't in the configuration | Add its builder method |
| A failed tab, or `.failed` in a reader, for a file that's there | On macOS, no sandbox entitlement. On iOS, no security-scoped access | The section on macOS above, or <doc:OpeningAndSaving> |
| Tool buttons that stay disabled, or a panel that stays empty | Nothing runs the model's `task()` | Run it in a `.task` of your view. The package's own views do it for their model |
| `activateTool(_:)` throws ``PDFError/Code/notFound`` even though `canMark()` allows redaction | The tool isn't registered | Include `.selection` with `.tools` |
| Nothing at all | A document was opened before ``PDFViewer/start()`` returned | Await `start()` first |

The last one is easy to miss. An open before `start()` isn't refused, and much of the viewer works anyway, but the
plugins do their setup in it.

## Run the sample app

The project's repository has a small SwiftUI app for iOS around `PDFReaderView`, with a tool picker, notes, undo, an
outline, attachments and metadata. The Swift package doesn't include it. [Tuist](https://tuist.dev/) 4.218.5 makes its
Xcode project:

```sh
git clone --depth 1 https://github.com/MFB-Technologies-Inc/embed-pdf-viewer.git
cd embed-pdf-viewer/platforms/apple/EmbedPDFDemo
tuist generate
```

Run the `EmbedPDFDemo` scheme on an iPhone simulator. The clone takes about 525 MB, and the app builds the package from
the same checkout, which can be ahead of the latest release. For a device, set your team in `Project.swift`.

## License and help

The package is licensed under the
[Apache License 2.0](https://github.com/MFB-Technologies-Inc/embed-pdf-swift/blob/main/LICENSE). Its engine contains PDFium,
which has [its own license](https://github.com/MFB-Technologies-Inc/embed-pdf-runtime/blob/embedpdf/main/LICENSE). That
notice isn't in the download, so copy it into your app's credits.

Report a bug or ask a question in the
[project's issues](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues). Name the version you use, and
attach a small PDF that shows the problem if you may share it, since issues are public. For a security
problem, <doc:Security> says what to do instead.

## Next steps

- <doc:OpeningAndSaving>: URLs, passwords, save modes and your own fetcher.
- <doc:Concepts>: coordinates, identity, permissions, events, errors and cancelling.
- <doc:LinksAndActions>: what a document's links, buttons and scripts may do.
- <doc:Text>, <doc:Annotations>, <doc:FormsAndSignatures> and <doc:DocumentStructure> for each
  plugin family.
