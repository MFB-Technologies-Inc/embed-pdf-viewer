# Document structure

The parts of a PDF around its page content: pages, outline, attachments, metadata and the history
of changes, and which article covers each.

Here `data` holds the bytes of a PDF you've read, from a file or the network:

@Snippet(path: "EmbedPDF/Snippets/DocumentStructure/OutlinePagesAndHistory")

| To | Capability | Article |
|---|---|---|
| rotate, move, delete, insert, copy and extract pages | ``PageEditCapability`` | <doc:Pages> |
| read, follow and edit the bookmarks | ``OutlineCapability`` | <doc:Outline> |
| list, add, download and remove embedded files | ``AttachmentCapability`` | <doc:AttachmentsAndMetadata> |
| read and change the title, author, dates and your own keys | ``MetadataCapability`` | <doc:AttachmentsAndMetadata> |
| undo and redo changes | ``HistoryCapability`` | <doc:UndoAndRedo> |

None of these plugins needs another beside it. Each works on one document and keeps its viewer
alive. Release its capabilities when you close the document. Calls on them can throw
``PDFError/Code/instanceClosed``.

The outline, the attachments and the metadata are read on demand: opening a document reads none of
them. Call the capability's `ensureLoaded()` before you read, or the outline and the file list come
back empty and the metadata `nil`. Pages need no load, because ``PDFViewer/pages(of:)`` has them as
soon as the document is ready.

`EmbedPDFModels` has `OutlineModel`, `AttachmentModel` and `HistoryModel`, and `EmbedPDFUI` has
the `OutlinePanel`, `AttachmentPanel` and `HistoryControls` views over them. The models load for
you. Page editing and metadata have no model or view.
