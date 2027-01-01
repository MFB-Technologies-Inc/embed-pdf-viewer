# Known limits

Check the limits that affect your app before you choose a reader or editing workflow.

## Files and output

| Limit | What to do instead |
|---|---|
| No printing | Check print rights and use the system print API with a saved copy. If restrictions prevent printing, review the tradeoffs of rendering or extracting pages in <doc:OpeningAndSaving>. |
| No flattened copy | ``PageEditCapability/extract(_:)`` keeps annotations editable. For a fixed picture, render each page instead. See <doc:Pages> and <doc:Rendering>. |
| The whole file is in memory on open and on save, with no streaming | Close documents you aren't showing: <doc:SeveralDocuments> |
| Page renders have opaque white backgrounds and no image encoder | Encode the `CGImage` with ImageIO: <doc:Rendering> |
| No server engine | Run the engine on the device. See <doc:Security>. |
| No call adds, changes or removes a password | Set passwords outside the package. See <doc:OpeningAndSaving>. |
| A thumbnail's long side is always 512 pixels | Render the page at the scale you want: <doc:Rendering> |
| The viewer refuses a `.rewrite` save when it detects a protected signature | Keep the signed original. Extract pages only if a separate copy without the original signature evidence will do. See <doc:Pages>. |
| Redacted words, pictures or drawings can survive a rewrite or extraction | Remove overlapping annotations and replies before applying marks. For sensitive material share only reviewed images of the result. See <doc:Redaction>. |
| Whole-page marks miss cropped margins | Share reviewed images of the visible pages. See <doc:Redaction>. |
| Marking search matches can miss some when another search starts meanwhile | Don't let the user search until ``RedactionCapability/markMatches(_:on:)`` returns: <doc:Redaction> |
| Marking a selection for redaction skips pages whose text isn't loaded, and on a long document returns only some of the marks | Load every selected page's text first. Review ``RedactionCapability/pending(on:)`` on each page before applying. See <doc:Redaction>. |
| Copied pages show the layers their PDF hides | Look through the result: <doc:Pages> |
| Most links from page to page break in copied pages | Test the links in the result: <doc:Pages> |
| A rewrite keeps a deleted page that an outline item, link, form field or tag still points to, and an extract or an insert can bring along pictures, drawings and words from pages you left out | Share pictures of the pages you keep: <doc:Pages> |
| A rewrite can keep removed attachments | Extract the pages to a new PDF and check the result. See <doc:AttachmentsAndMetadata>. |

## Fonts

| Limit | What to do instead |
|---|---|
| No font registration, fallback setting or list of fonts in a PDF | Choose a supported name for new text. See <doc:FreeText>. |
| Standard Latin text boxes cover Western European text. Hebrew or Arabic can show as empty boxes without warning | Check the rendered text before saving. Use a picture stamp if you can give up text editing. See <doc:Stamps>. |
| New text has no kerning or ligatures | Prepare the text in the original PDF if you need that typography. |
| Unembedded Western page text in Helvetica, Times or Courier uses built-in faces. Other names and scripts can depend on system fonts | Test on each device or ask the PDF producer to embed the fonts. See <doc:FreeText>. |

## Pages and viewing

| Limit | What to do instead |
|---|---|
| No page labels, page boxes, tab order, named pages or conversion to the file's bottom-up coordinates | Get those details from the PDF producer. Use the crop box to convert positions as in <doc:Concepts>. |
| One stage per document | Open separate copies for independent views. Edits won't automatically carry across. |
| No scrollbars, dark pages or lock for view settings | Build your own controls. See <doc:ViewingPages> and <doc:Theming>. |
| The reader draws permitted annotations and can't pass its page images to your drawing layer | Render pages yourself with the options in <doc:Rendering>. |
| The zoom tool needs a handler | Supply one as in <doc:ViewingPages>. |
| `SearchModel` uses the default options | Use ``SearchCapability`` for other searches. See <doc:Text>. |

## Editing

| Limit | What to do instead |
|---|---|
| Separate calls can't be joined into one undo step | Prefer a batch call. See <doc:UndoAndRedo>. |
| Most edits have no retry ID or check for an intervening change | Read again before retrying. For annotation and form field bundles, wait for the first import to settle. Reusing its `opId` can return a retained outcome and send events again. See <doc:UndoAndRedo>. |
| Metadata edits, form repair and applied redactions can't be undone | Keep an original copy. See <doc:UndoAndRedo>. |
| An attached file's bytes and a placed stamp's picture can't be replaced | Delete it and add another: <doc:Annotations>, <doc:Stamps> |
| No way to draw an annotation yourself in place of the engine | Lay a view over the page: <doc:ViewingPages> |
| No standard stamps in the package | Import a library: <doc:Stamps> |
| No call writes a total the way a scale does | Add up the values and write the text yourself: <doc:Measurements> |
| Clearing a scale can put wrong values on measurements | Undo the scale instead: <doc:Measurements> |

## Forms and signing

| Limit | What to do instead |
|---|---|
| You can't replace individual `FormLayer` controls. Only text boxes take the cursor | Build your own input UI with the calls in <doc:FormsAndSignatures>. |
| Some field settings require JSON. No helper converts a `Date` to field text | Supply JSON as in <doc:BuildingForms>. For date patterns, see <doc:FieldFormats>. |
| Box changes can go unreported | Refresh the form and read the boxes again. See <doc:FormsAndSignatures>. |
| A multi-box checkbox can turn “No” into “Yes” on a tap or value transfer | Use a radio group. See <doc:FormData>. |
| No FDF or XFDF exchange, and XFA forms don't run | Exchange values as JSON and request an AcroForm PDF. See <doc:FormData>. |
| No signature pad, test certificate authority or standalone document timestamp | Supply your own input and test credentials. Arrange standalone timestamping separately. See <doc:Signatures>. |
| No on-device EU or Adobe trust list reader. iOS can't list system root certificates | Supply trust anchors to the viewer. Your server can check the lists and choose the anchors. See <doc:TrustLists>. |
| Signature protection can't be disabled | Make restricted edits before signing. See <doc:Permissions>. |

## Permissions and sync

| Limit | What to do instead |
|---|---|
| Scope and identity are fixed per viewer. There's no read-only switch | Create a viewer per access policy. Omit edit permissions for readers. See <doc:Permissions>. |
| A thrown ``PDFError`` has no missing-permission field | Check permissions before offering an action. Keep `detail` out of logs. See <doc:Permissions>. |
| Sync covers annotations and omits form fields and stacking order | Supply transport and a server. Add ``SyncStorage`` for durable server-order submissions. See <doc:SyncingAnnotations>. |
| A change or snapshot can fail on a text box without a font or a highlight without lines | Check imported files before sharing a base. See <doc:SyncingAnnotations>. |

## Interface

| Limit | What to do instead |
|---|---|
| `PDFReaderView` takes no colors or layout options | Build your own layout. See <doc:ViewingPages> and <doc:Theming>. |
| No selection outlines or handles for annotations, text selection handles, link marks or text box editor | Add overlays. See <doc:Annotations>, <doc:Text>, <doc:LinksAndActions> and <doc:FreeText>. |
| No panels for comments, styles, stamps, signatures or page organizing | Build panels with the capabilities in <doc:Comments>, <doc:AnnotationTools>, <doc:Stamps>, <doc:Signatures> and <doc:Pages>. |
| Only `HistoryControls` and `AttachmentPanel` bind keys | Add your own shortcuts. See <doc:Commands>. |
| VoiceOver can't read page text, drawn annotations or links | Supply accessible text and controls alongside the page. Form fields have labels. See <doc:Concepts>. |
| Viewer setup takes no custom commands, form colors or list of fillable fields | Register commands after startup and call ``FormCapability/updateSettings(_:)`` after opening. See <doc:Commands> and <doc:FormsAndSignatures>. |
| No custom plugins | Add commands, tools, action executors or overlays. See <doc:Concepts>. |
