using System.Text.Json.Nodes;
using EmbedPDF;

namespace DocsSamples;

public static class Annotations
{
    public static async Task Create(PdfViewer viewer, DocumentInfo document, PageRef page)
    {
        #region create
        // Annotation needs the Interaction plugin installed beside it.
        using var annotations = await viewer.GetAnnotationAsync(document);

        // Wait for the plugin to finish reading the document's existing annotations.
        await annotations.WhenSyncedAsync();

        // Geometry is page space: PDF points from the top left, y down.
        var square = await annotations.CreateAsync(
            new SquareAnnotationDraft(new PdfRect(72, 72, 144, 72))
            {
                Color = new AnnotationColor(220, 40, 40),
                StrokeWidth = 2,
                Contents = "Check this figure",
            },
            page);

        var note = await annotations.CreateAsync(new NoteAnnotationDraft(new PdfRect(300, 72, 24, 24)) { Contents = "Approved" }, page);
        #endregion
    }

    public static async Task HighlightHit(AnnotationCapability annotations, SearchHit hit)
    {
        #region highlight-hit
        // One quad for each line of the match, so a match that wraps marks its own words only.
        // A segment's Quad follows turned text; its Rect is the upright box around it.
        if (hit.Segments.Count > 0)
        {
            await annotations.CreateAsync(
                new HighlightAnnotationDraft([.. hit.Segments.Select(segment => segment.Quad)])
                {
                    Color = new AnnotationColor(255, 220, 0),
                    Contents = "Check this total",
                },
                hit.Page);
        }
        #endregion
    }

    public static async Task MarkSelection(AnnotationCapability annotations)
    {
        #region mark-selection
        using var drafts = annotations.GetDrafts();

        // One annotation per page the selection covers; empty when no text is selected,
        // or when the text layout of the selected pages wasn't loaded.
        // This clears the text selection. Pass clear: false to keep it.
        var marks = await drafts.CreateFromSelectionAsync(ToolId.Underline);
        #endregion
    }

    public static async Task MarkSegments(AnnotationCapability annotations, SelectionCapability selection)
    {
        #region mark-segments
        foreach (var page in await selection.GetSelectedPagesAsync())
        {
            var segments = await selection.GetSegmentsAsync(page); // empty until the page's text is loaded
            if (segments.Count == 0) continue;
            await annotations.CreateAsync(new HighlightAnnotationDraft([.. segments.Select(segment => segment.Quad)]), page);
        }
        #endregion
    }

    public static async Task KeepWords(AnnotationCapability annotations, SelectionCapability selection)
    {
        #region keep-words
        var words = await selection.CanCopyAsync() ? await selection.ReadTextAsync() : null;

        using var drafts = annotations.GetDrafts();
        var marks = await drafts.CreateFromSelectionAsync(ToolId.Highlight);
        if (words is not null && marks.Count > 0)
        {
            // All the words go on the first mark when the selection runs over several pages.
            await annotations.UpdateAsync(marks[0], new HighlightAnnotationPatch { Contents = words });
        }
        #endregion
    }

    public static async Task SuggestReplacement(AnnotationCapability annotations, string replacement)
    {
        #region suggest-replacement
        using var drafts = annotations.GetDrafts();

        // Strikes the selected text out and puts a caret after it: one group per page it covers.
        var parts = await drafts.CreateFromSelectionAsync(ToolId.ReplaceText);
        foreach (var part in parts)
        {
            // The caret carries the suggestion: its comment is the new text.
            if (await annotations.GetAsync(part) is { Caret: not null })
            {
                await annotations.UpdateAsync(part, new CaretAnnotationPatch { Contents = replacement });
                break; // Once is enough when the selection runs over two pages.
            }
        }
        #endregion
    }

    public static async Task SuggestFromCode(
        AnnotationCapability annotations, PageRef page, PdfPoint after, PdfQuad oldText, string newWords)
    {
        #region suggest-from-code
        // An insertion: a caret centered on the place, at the bottom of the line.
        await annotations.CreateAsync(
            new CaretAnnotationDraft(new PdfRect(after.X - 4, after.Y - 8, 8, 8)) { Contents = "not " },
            page);

        // A replacement: a caret with the new words after the old ones, and the old ones struck out.
        var end = oldText.LowerRight;
        var caret = await annotations.CreateAsync(
            new CaretAnnotationDraft(new PdfRect(end.X - 4, end.Y - 8, 8, 8))
            {
                Intent = AnnotationCaretIntent.Replace,
                Contents = newWords,
            },
            page);
        await annotations.CreateAsync(
            new StrikeoutAnnotationDraft([oldText])
            {
                Intent = AnnotationStrikeoutIntent.StrikeoutTextEdit,
                Common = new AnnotationCommonFields
                {
                    Reply = new AnnotationReply(caret) { Type = AnnotationReplyType.Group },
                },
            },
            page);
        #endregion
    }

    public static async Task InkHighlighter(
        AnnotationCapability annotations, PageRef page, IReadOnlyList<IReadOnlyList<PdfPoint>> strokes)
    {
        #region ink-highlighter
        await annotations.CreateAsync(
            new InkAnnotationDraft(strokes) { Intent = AnnotationInkIntent.InkHighlight },
            page,
            new AnnotationCreateOptions { Tool = ToolId.InkHighlight }); // its color, width and Multiply
        #endregion
    }

    public static async Task Shapes(AnnotationCapability annotations, PageRef page)
    {
        #region shapes
        await annotations.CreateAsync(
            new LineAnnotationDraft(new PdfPoint(100, 400), new PdfPoint(320, 300))
            {
                Color = new AnnotationColor(220, 40, 40),
                StrokeWidth = 2,
                LineEndings = new AnnotationLineEndings(AnnotationLineEnding.None, AnnotationLineEnding.ClosedArrow),
                InteriorColor = new AnnotationColor(220, 40, 40), // fills the arrowhead
            },
            page);

        // A cloud around part of a drawing.
        await annotations.CreateAsync(
            new PolygonAnnotationDraft([new(70, 330), new(170, 330), new(120, 250)]) { CloudyIntensity = 2.0 },
            page);

        // Ink takes one list of points per stroke.
        await annotations.CreateAsync(
            new InkAnnotationDraft([[new(70, 700), new(120, 610), new(180, 690)], [new(200, 690), new(260, 630)]])
            {
                StrokeWidth = 3,
            },
            page);

        // A dashed ellipse with a fill, turned 30 degrees clockwise about the middle of its box.
        await annotations.CreateAsync(
            new CircleAnnotationDraft(new PdfRect(300, 100, 160, 80))
            {
                BorderStyle = AnnotationBorderStyle.Dashed,
                DashArray = new double[] { 6, 3 },
                InteriorColor = new AnnotationColor(255, 235, 150),
                Rotation = 30.0,
            },
            page);
        #endregion
    }

    public static async Task QuarterTurn(AnnotationCapability annotations, PageRef page)
    {
        #region quarter-turn
        // Fills 120 by 40 points of the page. The engine works out the box before the turn: 40 by 120.
        await annotations.CreateAsync("""
            {
                "subtype": "square",
                "rect": { "x": 100, "y": 200, "width": 120, "height": 40 },
                "rotation": 90
            }
            """, page);
        #endregion
    }

    public static async Task<PdfViewer> Author(string userId, string displayName)
    {
        #region author
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true,
            Annotation = "",
            // DisplayName is the author. UserId decides which annotations are the user's own.
            Identity = new SyncIdentity(userId) { DisplayName = displayName },
        });
        #endregion
        return viewer;
    }

    public static async Task<PdfViewer> OwnOnly(string userId, string displayName)
    {
        #region own-only
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true,
            Annotation = "",
            Identity = new SyncIdentity(userId) { DisplayName = displayName },
            Scope =
            [
                "doc.open", "doc.render", "doc.annotate.read",
                "annotations:create:self", "annotations:update:self", "annotations:delete:self",
            ],
        });
        #endregion
        return viewer;
    }

    public static async Task List(AnnotationCapability annotations, PageRef page)
    {
        #region list
        var squares = await annotations.ListAsync(new AnnotationFilter { Subtype = AnnotationSubtype.Square, Pages = [page] });
        foreach (var annotation in squares)
        {
            Console.WriteLine($"{annotation.Subtype.Value} at {annotation.Rect}: {annotation.Contents}");
        }
        #endregion
    }

    public static async Task LiveList(
        AnnotationCapability annotations, Action<IReadOnlyList<AnnotationInfo>> show, CancellationToken stop)
    {
        #region live-list
        var changes = annotations.ObserveEvents(stop); // before the first read, so nothing falls between
        await annotations.WhenSyncedAsync(stop);
        show(await annotations.ListAsync(cancellationToken: stop));

        await foreach (var change in changes)
        {
            if (change is AnnotationEvent.Created or AnnotationEvent.Updated or AnnotationEvent.Deleted
                or AnnotationEvent.Reordered or AnnotationEvent.Resynced)
            {
                show(await annotations.ListAsync(cancellationToken: stop));
            }
        }
        #endregion
    }

    public static async Task Update(AnnotationCapability annotations, AnnotationRef square)
    {
        #region update
        // A patch changes only the members you set. JsonNullable<T>.Null removes a value.
        await annotations.UpdateAsync(square, new SquareAnnotationPatch
        {
            Color = new AnnotationColor(40, 120, 220),
            InteriorColor = JsonNullable<AnnotationColor>.Null,
            Contents = "Checked",
        });

        await annotations.DeleteAsync(square);
        #endregion
    }

    public static async Task ReadEditSend(AnnotationCapability annotations, AnnotationRef square)
    {
        #region read-edit-send
        if (await annotations.GetAsync(square) is { } info)
        {
            var fields = JsonNode.Parse(info.FieldsJson)!;
            fields["opacity"] = 0.5;
            await annotations.UpdateAsync(square, fields.ToJsonString());
        }
        #endregion
    }

    public static async Task Flags(AnnotationCapability annotations, AnnotationRef square)
    {
        #region flags
        await annotations.UpdateAsync(square, new SquareAnnotationPatch
        {
            Common = new AnnotationCommonFields { Locked = true, Print = false, Subject = "Question" },
        });
        #endregion
    }

    public static async Task Move(AnnotationCapability annotations, AnnotationRef square)
    {
        #region move
        if (await annotations.GetAsync(square) is { Square.Box: var box })
        {
            // 40 points right and 20 down.
            await annotations.UpdateAsync(square, new SquareAnnotationPatch
            {
                Box = box with { X = box.X + 40, Y = box.Y + 20 },
            });
        }

        // Any kind moves by its rect, sent as JSON at the size it already has.
        if (await annotations.GetAsync(square) is { Rect: var rect })
        {
            var moved = new JsonObject
            {
                ["rect"] = new JsonObject
                {
                    ["x"] = rect.X + 40, ["y"] = rect.Y, ["width"] = rect.Width, ["height"] = rect.Height,
                },
            };
            await annotations.UpdateAsync(square, moved.ToJsonString());
        }
        #endregion
    }

    public static async Task ReplacementToHighlight(AnnotationCapability annotations, AnnotationRef strikeout)
    {
        #region replacement-kind
        // First on its own: the same patch as the subtype is refused.
        await annotations.UpdateAsync(strikeout, new StrikeoutAnnotationPatch
        {
            Intent = JsonNullable<AnnotationStrikeoutIntent>.Null,
        });

        // The capability's own update takes a subtype when another field comes with it.
        await annotations.UpdateAsync(strikeout, """{"subtype":"highlight","blendMode":"multiply"}""");
        #endregion
    }

    public static async Task CopyAndReorder(AnnotationCapability annotations, AnnotationRef first, AnnotationRef second)
    {
        #region copy-reorder
        if (await annotations.CanDuplicateAsync([first]))
        {
            var copies = await annotations.DuplicateAsync(
                [first],
                new AnnotationDuplicateOptions { Offset = new PdfPoint(10, 10), Select = true });
            Console.WriteLine($"{copies.Annotations.Count} copied, left out: {copies.DroppedJson}");
        }

        await annotations.ReorderAsync([first], new AnnotationPosition.Start()); // behind the rest
        await annotations.ReorderAsync([first], new AnnotationPosition.After(second)); // just above second
        #endregion
    }

    public static async Task<Registration> DuplicateCommand(PdfViewer viewer, CommandsCapability commands)
    {
        #region duplicate-command
        var registration = await commands.RegisterAsync(new CommandDefinition("edit:duplicate", "Duplicate")
        {
            Shortcuts = ["Mod+D"], // Ctrl, or Cmd on a Mac
            Handler = new CommandHandler(run: async context =>
            {
                var document = (await viewer.GetDocumentsAsync()).FirstOrDefault(open => open.Id == context.DocumentId);
                if (document is null) return;
                using var annotations = await viewer.GetAnnotationAsync(document);
                using var selection = annotations.GetSelection();
                if (await selection.CanDuplicateAsync()) await selection.DuplicateAsync();
            }),
        });
        #endregion
        return registration;
    }

    public static async Task LiveThreads(
        AnnotationCapability annotations, Action<IReadOnlyList<AnnotationCommentThread>> showThreads, CancellationToken stop)
    {
        #region live-threads
        using var threads = annotations.GetThreads();
        var changes = annotations.ObserveEvents(stop); // before the first read, so nothing falls between
        await annotations.WhenSyncedAsync(stop);
        showThreads(await threads.GetThreadsAsync(stop));

        await foreach (var change in changes)
        {
            if (change is AnnotationEvent.ThreadChanged or AnnotationEvent.Created or AnnotationEvent.Updated
                or AnnotationEvent.Deleted or AnnotationEvent.Resynced)
            {
                showThreads(await threads.GetThreadsAsync(stop));
            }
        }
        #endregion
    }

    public static async Task AnswerNotice(
        AnnotationCapability annotations, string displayName, Action<string> notify, CancellationToken stop)
    {
        #region answer-notice
        using var threads = annotations.GetThreads();
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            if (change is not AnnotationEvent.Created { Annotation: var answer } || answer.Author == displayName) continue;

            // Only real replies: statuses and the members of a group name another annotation too.
            if (await threads.GetThreadAsync(answer.AnnotationRef, stop) is { } thread
                && thread.Root.Author == displayName
                && thread.Replies.Any(reply => reply.AnnotationRef == answer.AnnotationRef))
            {
                notify($"{answer.Author ?? "Someone"} answered: {answer.Contents}");
            }
        }
        #endregion
    }

    public static async Task VerdictCommands(
        PdfViewer viewer, CommandsCapability commands, DocumentInfo document, Func<bool> done, Func<string, Task> setVerdict)
    {
        #region verdict-commands
        var approve = await commands.RegisterAsync(new CommandDefinition("review:approve", "Approve")
        {
            Handler = new CommandHandler(run: _ => setVerdict("approved"), enabled: _ => done()),
        });

        var requestChanges = await commands.RegisterAsync(new CommandDefinition("review:request-changes", "Request changes")
        {
            Handler = new CommandHandler(run: async _ =>
            {
                await setVerdict("changes-requested");
                using var interaction = await viewer.GetInteractionAsync(document);
                if (await interaction.CanUseToolAsync(ToolId.Note)) await interaction.ActivateToolAsync(ToolId.Note);
            }),
        });
        #endregion
    }

    public static async Task Comments(AnnotationCapability annotations)
    {
        #region threads
        await annotations.WhenSyncedAsync();
        using var threads = annotations.GetThreads();

        foreach (var thread in await threads.GetThreadsAsync())
        {
            // What's written on the other members of a group. These aren't replies.
            var parts = thread.GroupedParts.Where(part => !string.IsNullOrEmpty(part.Contents)).ToList();
            if (string.IsNullOrEmpty(thread.Root.Contents) && parts.Count == 0 && thread.Replies.Count == 0) continue;

            Console.WriteLine($"{thread.Root.Author}: {thread.Root.Contents} [{thread.Status}]");
            foreach (var part in parts)
            {
                Console.WriteLine($"  {part.Author}, on a grouped annotation: {part.Contents}");
            }
            foreach (var reply in thread.Replies)
            {
                Console.WriteLine($"  {reply.Author}: {reply.Contents}");
            }
        }
        #endregion
    }

    public static async Task Review(AnnotationCapability annotations, AnnotationRef comment)
    {
        #region review
        using var threads = annotations.GetThreads();
        var allowed = await threads.GetPermissionsAsync(comment);

        if (allowed.CanReply)
        {
            var reply = await threads.ReplyAsync(comment, "Checked, looks right.");
            await threads.SetTextAsync(reply, "Checked against the invoice, looks right.");
        }

        if (allowed.CanSetStatus)
        {
            await threads.SetStatusAsync(comment, AnnotationThreadStatus.Accepted);
            await threads.SetMarkedAsync(comment, true);
        }
        #endregion
    }

    public static async Task OwnReply(AnnotationCapability annotations, AnnotationRef comment)
    {
        #region own-reply
        if (await annotations.GetAsync(comment) is { } parent)
        {
            await annotations.CreateAsync(
                new NoteAnnotationDraft(new PdfRect(parent.Rect.X + parent.Rect.Width, parent.Rect.Y, 20, 20))
                {
                    Contents = "See page 4",
                    Icon = AnnotationNoteIcon.Comment,
                    Color = new AnnotationColor(120, 200, 120),
                    Common = new AnnotationCommonFields { Reply = new AnnotationReply(comment) },
                },
                parent.Page);
        }
        #endregion
    }

    public static async Task ReviewFile(
        PdfViewer viewer, string path, string reviewedPath,
        Func<AnnotationCommentThread, Task<(AnnotationThreadStatus Status, string? Answer)?>> decide)
    {
        #region review-file
        var document = await viewer.OpenFileAsync(path);
        using var annotations = await viewer.GetAnnotationAsync(document);
        await annotations.WhenSyncedAsync();
        using var threads = annotations.GetThreads();

        foreach (var thread in await threads.GetThreadsAsync())
        {
            var written = thread.GroupedParts.Prepend(thread.Root).Any(part => !string.IsNullOrEmpty(part.Contents));
            if (!written && thread.Replies.Count == 0) continue; // a drawing nobody commented on
            if (await decide(thread) is not { } decision) continue; // your reviewer left it open

            var comment = thread.Root.AnnotationRef;
            if (decision.Answer is { Length: > 0 } answer) await threads.ReplyAsync(comment, answer);
            await threads.SetStatusAsync(comment, decision.Status);
        }

        // The comments, replies and statuses are in the bytes, for any PDF reader.
        await File.WriteAllBytesAsync(reviewedPath, await viewer.SaveAsync(document));
        await viewer.CloseAsync(document);
        #endregion
    }

    public static async Task Verdicts(AnnotationCapability annotations, AnnotationRef comment)
    {
        #region verdicts
        using var threads = annotations.GetThreads();
        if (await threads.GetThreadAsync(comment) is not { } thread) return;

        // Oldest first, so each person's latest verdict is the one that stays.
        var statuses = (await annotations.ListAsync(new AnnotationFilter { Subtype = AnnotationSubtype.Text }))
            .Where(note => note.Note?.StateModel == "review")
            .OrderBy(note => note.ModifiedAt ?? note.CreatedAt);

        var verdicts = new Dictionary<string, string?>();
        foreach (var status in statuses)
        {
            var home = await threads.GetThreadAsync(status.AnnotationRef);
            if (home?.Root.AnnotationRef != thread.Root.AnnotationRef) continue; // of another comment
            verdicts[status.Author ?? "unknown"] = status.Note!.State;
        }

        foreach (var (reviewer, state) in verdicts) Console.WriteLine($"{reviewer}: {state}");
        #endregion
    }

    public static async Task DeleteThread(AnnotationCapability annotations, AnnotationRef comment)
    {
        #region delete-thread
        using var threads = annotations.GetThreads();

        // All of it or none. Failed names what stood in the way, such as somebody else's reply.
        var result = await threads.DeleteThreadAsync(comment);
        foreach (var failure in result.Failed)
        {
            // Message can be empty, so show a text of your own.
            Console.WriteLine($"{failure.AnnotationRef} can't be deleted: {failure.Error.Code}");
        }
        #endregion
    }

    public static async Task FormattedComment(AnnotationCapability annotations, PageRef page)
    {
        #region formatted-comment
        var comment = new AnnotationRichText(
        [
            new([
                new("Is this total "),
                new("right") { Style = new() { ["weight"] = 700 } },
                new("?"),
            ]),
            new([new("It looks low.") { Style = new() { ["italic"] = true } }]),
        ]);

        await annotations.CreateAsync(
            new NoteAnnotationDraft(new PdfRect(500, 72, 20, 20)) { RichText = comment, Icon = AnnotationNoteIcon.Help },
            page);
        #endregion
    }

    public static async Task Popup(AnnotationCapability annotations, AnnotationRef note, PageRef page)
    {
        #region popup
        if (await annotations.GetAsync(note) is { } info)
        {
            // A popup names the annotation it shows by the ref in that annotation's own record.
            var parent = JsonNode.Parse(info.FieldsJson)!["ref"]!.DeepClone();
            var popup = new JsonObject
            {
                ["subtype"] = "popup",
                ["parent"] = parent,
                ["rect"] = new JsonObject { ["x"] = 320, ["y"] = 92, ["width"] = 180, ["height"] = 100 },
                ["open"] = true,
            };
            await annotations.CreateAsync(popup.ToJsonString(), page);
        }
        #endregion
    }

    public static async Task Links(AnnotationCapability annotations, PageRef page, PageRef target)
    {
        #region links
        // To the top of another page, keeping the reader's zoom.
        var link = await annotations.CreateAsync(
            new LinkAnnotationDraft(
                new PdfRect(72, 77, 128, 15),
                new AnnotationLinkTarget.GoTo(new PageDestination.Xyz(target, null, 0, null))),
            page);

        // Point it at a website instead. JsonNullable<AnnotationLinkTarget>.Null would remove the target.
        await annotations.UpdateAsync(link, new LinkAnnotationPatch
        {
            Target = new AnnotationLinkTarget.Uri("https://example.com/pricing"),
        });
        #endregion
    }

    public static async Task AttachLink(AnnotationCapability annotations, AnnotationRef square, PageRef target)
    {
        #region attach-link
        using var threads = annotations.GetThreads();
        await threads.SetLinkAsync(square, new AnnotationLinkTarget.GoTo(new PageDestination.Fit(target)));

        await threads.ClearLinkAsync(square);
        #endregion
    }

    public static async Task FollowLink(
        AnnotationCapability annotations, AnnotationRef annotation, Func<PageDestination, Task> goTo, Func<Uri, Task> open)
    {
        #region follow-link
        using var threads = annotations.GetThreads();
        try
        {
            switch (await threads.GetLinkTargetAsync(annotation))
            {
                case AnnotationLinkTarget.GoTo there:
                    await goTo(there.Destination);
                    break;
                case AnnotationLinkTarget.Uri { Value: var value }
                    when Uri.TryCreate(value, UriKind.Absolute, out var uri)
                        && uri.Scheme is "http" or "https" or "mailto" or "tel":
                    await open(uri); // ask first: the document chose this address
                    break;
                case AnnotationLinkTarget.Uri refused:
                    Console.WriteLine($"not opened: {refused.Value}");
                    break;
                case AnnotationLinkTarget.Named named:
                    Console.WriteLine($"page command: {named.Verb}");
                    break;
            }
        }
        catch (PdfException error) when (error.Code == PdfErrorCode.OperationFailed)
        {
            // Another file, a program or a script. Read it if you need to, but don't run it.
            Console.WriteLine(await threads.GetLinkAsync(annotation));
        }
        #endregion
    }

    public static async Task Selecting(AnnotationCapability annotations, PageRef page)
    {
        #region selection
        using var selection = annotations.GetSelection();
        await selection.ClearAsync(); // a rectangle that touches nothing keeps the old selection
        await selection.SelectInRectAsync(page, new PdfRect(50, 50, 300, 200));

        if (await selection.CanGroupAsync())
        {
            await selection.GroupAsync(); // selects and moves as one from now on
        }

        await selection.RotateByAsync(90); // clockwise
        await selection.ResetRotationAsync();

        if (await selection.CanDuplicateAsync())
        {
            await selection.DuplicateAsync(); // the copies become the selection
        }

        // This doesn't throw for an annotation the engine refuses to delete: that one is in Failed.
        // One that's locked, or that the user may not delete, is skipped and is in Applied all the same,
        // unless it hangs off one that is deleted: a group member or a reply goes along.
        var deleted = await selection.DeleteAsync();
        foreach (var failure in deleted.Failed)
        {
            Console.WriteLine($"{failure.AnnotationRef}: {failure.Error.Message}");
        }

        await selection.ClearAsync();
        #endregion
    }

    public static async Task HitTest(AnnotationCapability annotations, PageRef page, PdfPoint point)
    {
        #region hit-test
        if (await annotations.HitTestAsync(page, point) is { } hit)
        {
            using var selection = annotations.GetSelection();
            await selection.SelectAsync([hit.AnnotationRef]);
        }
        #endregion
    }

    public static async Task<bool> AnnotationButton(
        AnnotationCapability annotations, InteractionCapability interaction, PageRef page, PdfPoint point,
        IReadOnlySet<AnnotationRef> buttons, Func<AnnotationRef, Task> press)
    {
        #region annotation-button
        if (await interaction.GetActiveToolIdAsync() == ToolId.Pan
            && await annotations.HitTestAsync(page, point) is { } hit
            && buttons.Contains(hit.AnnotationRef))
        {
            await press(hit.AnnotationRef);
            return true;
        }

        return false;
        #endregion
    }

    public static async Task HideWhileDragging(
        InteractionCapability interaction, Action<bool> setDragging, CancellationToken stop)
    {
        #region hide-while-dragging
        await foreach (var change in interaction.ObserveEvents(stop))
        {
            if (change is InteractionEvent.GestureStarted) setDragging(true);
            if (change is InteractionEvent.GestureEnded or InteractionEvent.GestureCancelled) setDragging(false);
        }
        #endregion
    }

    public static async Task AnnotationMenu(
        AnnotationCapability annotations, StageCapability stage,
        Action<AnnotationInfo, PdfRect> showMenu, Action hideMenu, CancellationToken stop)
    {
        #region annotation-menu
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            if (change is not (AnnotationEvent.SelectionChanged or AnnotationEvent.Updated)) continue;

            // One annotation, on a page that's laid out. A group has several members.
            if (await annotations.GetSelectedAsync(stop) is [var selected]
                && await stage.PageRectToViewportAsync(selected.Page, selected.Rect, stop) is { } place)
            {
                showMenu(selected, place);
            }
            else
            {
                hideMenu();
            }
        }
        #endregion
    }

    public static async Task HoverCard(
        AnnotationCapability annotations, StageCapability stage,
        Action<string, PdfRect> showCard, Action hideCard, CancellationToken stop)
    {
        #region hover-card
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            if (change is not AnnotationEvent.HoverChanged { AnnotationRef: var hovered }) continue;

            if (hovered is { } under
                && await annotations.GetAsync(under, stop) is { Contents: { Length: > 0 } comment } annotation
                && await stage.PageRectToViewportAsync(annotation.Page, annotation.Rect, stop) is { } place)
            {
                showCard($"{annotation.Author}: {comment}", place);
            }
            else
            {
                hideCard();
            }
        }
        #endregion
    }

    public static async Task ReplyBadges(
        AnnotationCapability annotations, StageCapability stage, Action<IReadOnlyList<(int Count, PdfRect Place)>> show)
    {
        #region reply-badges
        using var threads = annotations.GetThreads();
        var badges = new List<(int Count, PdfRect Place)>();
        foreach (var thread in await threads.GetThreadsAsync())
        {
            // Only the pages on screen need badges.
            if (thread.Replies.Count > 0
                && await annotations.GetAsync(thread.Root.AnnotationRef) is { } root
                && await stage.IsPageVisibleAsync(root.Page)
                && await stage.PageRectToViewportAsync(root.Page, root.Rect) is { } place)
            {
                badges.Add((thread.Replies.Count, place));
            }
        }

        show(badges);
        #endregion
    }

    public static async Task Events(AnnotationCapability annotations, CancellationToken stop)
    {
        #region events
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            switch (change)
            {
                case AnnotationEvent.Created created:
                    Console.WriteLine($"created {created.Annotation.Subtype.Value}");
                    break;
                case AnnotationEvent.Deleted deleted:
                    Console.WriteLine($"deleted {deleted.Refs.Count}");
                    break;
                case AnnotationEvent.WriteFailed failed:
                    Console.WriteLine($"a write failed: {failed.Error.Message}");
                    break;
            }
        }
        #endregion
    }
}
