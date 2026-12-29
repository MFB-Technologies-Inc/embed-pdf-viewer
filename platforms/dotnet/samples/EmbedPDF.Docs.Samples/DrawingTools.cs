using System.Text.Json;
using System.Text.Json.Nodes;
using EmbedPDF;

namespace DocsSamples;

public static class DrawingTools
{
    public static async Task Activate(PdfViewer viewer, DocumentInfo document)
    {
        #region activate
        using var interaction = await viewer.GetInteractionAsync(document);

        // False when the document or your scope doesn't let the user create annotations.
        if (await interaction.CanUseToolAsync(ToolId.Square))
        {
            await interaction.ActivateToolAsync(ToolId.Square);
        }

        // Back to selecting.
        await interaction.ActivateDefaultToolAsync();
        #endregion
    }

    public static void Forward(
        InteractionCapability interaction, PageRef page, PdfPoint onPage, PdfPoint inViewport,
        PointerPhase phase, PointerModifiers modifiers, int clicks, double pixelsPerPoint, double zoom, int rotation)
    {
        #region forward-pointer
        interaction.DispatchPointer(new PointerSample(phase, inViewport, modifiers)
        {
            Page = new PointerPageHit(page, onPage) { Scale = pixelsPerPoint, Zoom = zoom, Rotation = rotation },
            ClickCount = clicks, // 2 on a double-click, which ends a polygon and opens a text box
            PointerType = PointerKind.Mouse,
        });
        #endregion
    }

    public static async Task Defaults(AnnotationCapability annotations)
    {
        #region defaults
        using var tools = annotations.GetTools();

        // Merged over what the tool has. The next annotation it draws starts from them.
        await tools.UpdateDefaultsAsync(
            new InkAnnotationPatch { Color = new AnnotationColor(31, 111, 235), StrokeWidth = 3 },
            ToolId.Ink);

        var defaults = await tools.GetDefaultsAsync<InkAnnotationPatch>(ToolId.Ink);
        Console.WriteLine($"{defaults.Color?.Value}, {defaults.StrokeWidth}");
        #endregion
    }

    public static async Task<string> RememberDefaults(AnnotationToolsCapability tools, string? saved)
    {
        #region remember-defaults
        // At start, saved is what the last run stored, or null.
        if (saved is not null)
        {
            await tools.UpdateDefaultsAsync(saved, ToolId.Ink);
        }

        // After your color picker or slider changes them, store this string.
        var changed = await tools.GetDefaultsAsync(ToolId.Ink);
        #endregion
        return changed;
    }

    public static async Task MoreTools(AnnotationToolsCapability tools)
    {
        #region more-tools
        await tools.RegisterAsync("""
            {
                "id": "question",
                "extends": "note",
                "defaults": { "contents": "Please check this.", "icon": "help" }
            }
            """);
        await tools.RegisterAsync("""
            {
                "id": "sticky",
                "extends": "free-text",
                "defaults": { "interiorColor": "#fff3bf", "strokeWidth": 0, "fontSize": 14 },
                "clickCreate": { "width": 120, "height": 90, "anchor": "top-left" }
            }
            """);
        #endregion
    }

    public static PdfViewerOptions ToolbarLabels() =>
        #region toolbar-labels
        new()
        {
            Interaction = true,
            Annotation = """
                {
                    "tools": [
                        { "id": "square", "meta": { "label": "Rectangle" } },
                        { "id": "ink", "meta": { "label": "Pen" } },
                        { "id": "note", "meta": { "label": "Comment" } }
                    ]
                }
                """,
        };
        #endregion

    public static async Task ToolbarFromTools(
        AnnotationToolsCapability tools, InteractionCapability interaction, Action<string, Func<Task>> addButton)
    {
        #region toolbar-from-tools
        foreach (var tool in await tools.GetToolsAsync())
        {
            if ((string?)JsonNode.Parse(tool.ToolJson)?["meta"]?["label"] is not { } label) continue;
            if (!await interaction.CanUseToolAsync(tool.Id)) continue;

            addButton(label, () => interaction.ActivateToolAsync(tool.Id));
        }
        #endregion
    }

    public static async Task<IReadOnlyList<PdfPoint>> Handles(StageCapability stage, AnnotationInfo selected)
    {
        var points = new List<PdfPoint>();
        #region handles
        if (selected.Square is { } square)
        {
            var box = square.Box;
            var (centerX, centerY) = (box.X + box.Width / 2, box.Y + box.Height / 2);
            var (sin, cos) = Math.SinCos((square.Rotation ?? 0) * Math.PI / 180);

            foreach (var (x, y) in new[] { (-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0) })
            {
                var (dx, dy) = (x * box.Width / 2, y * box.Height / 2);
                var onPage = new PdfPoint(centerX + dx * cos - dy * sin, centerY + dx * sin + dy * cos);
                if (await stage.PageToViewportAsync(selected.Page, onPage) is { } inView) points.Add(inView);
            }
        }
        #endregion
        return points;
    }

    public static async Task TranslateLabels(PdfViewer viewer, AnnotationSelectionProps panel)
    {
        #region translate-labels
        using var i18n = await viewer.GetI18nAsync();
        foreach (var property in panel.Properties)
        {
            var label = property.LabelKey is { } key
                ? await i18n.TranslateAsync(key, fallback: property.Label)
                : property.Label;
            Console.WriteLine(label);
        }
        #endregion
    }

    public static void EditorLook(
        AnnotationInfo box, double zoom, Action<string, double, AnnotationColor, AnnotationTextAlignment> style)
    {
        #region editor-look
        if (box.FreeText is { } text)
        {
            var family = text.FontFamily switch
            {
                var name when name.StartsWith("times", StringComparison.Ordinal) => "Times New Roman",
                var name when name.StartsWith("courier", StringComparison.Ordinal) => "Courier New",
                _ => "Arial", // close to Helvetica
            };
            style(family, text.FontSize * zoom, text.FontColor, text.TextAlign);
        }
        #endregion
    }

    public static async Task SaveRuns(
        AnnotationCapability annotations, AnnotationDraftsCapability drafts, AnnotationRef box,
        IReadOnlyList<(string Text, bool Bold, string? Color)> runs)
    {
        #region save-runs
        var paragraphs = new List<AnnotationRichTextParagraph>();
        var line = new List<AnnotationRichTextRun>();
        foreach (var (text, bold, color) in runs)
        {
            if (text == "\n")
            {
                paragraphs.Add(new([.. line]));
                line.Clear();
                continue;
            }

            var style = new JsonObject();
            if (bold) style["weight"] = 700;
            if (color is not null) style["color"] = color; // "#rrggbb"
            line.Add(new(text) { Style = style });
        }

        paragraphs.Add(new([.. line]));

        await drafts.EndTextEditAsync();
        await annotations.UpdateAsync(box, new FreeTextAnnotationPatch { RichText = new AnnotationRichText(paragraphs) });
        #endregion
    }

    public static async Task SelectedReadout(
        AnnotationCapability annotations, MeasurementCapability measurement, Action<string?> show, CancellationToken stop)
    {
        #region selected-readout
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            if (change is not (AnnotationEvent.SelectionChanged or AnnotationEvent.Updated)) continue;

            var reading = await annotations.GetSelectedAsync(stop) is [var selected]
                ? await measurement.ReadoutAsync(selected, stop)
                : null;
            show(reading is MeasurementReading.Value value ? value.Readout.Label : null);
        }
        #endregion
    }

    public static async Task CreateWithTool(AnnotationCapability annotations, PageRef page)
    {
        #region create-with-tool
        // The tool's current defaults fill in what the draft leaves out, and the result is selected.
        await annotations.CreateAsync(
            new SquareAnnotationDraft(new PdfRect(72, 72, 144, 72)),
            page,
            new AnnotationCreateOptions { Tool = ToolId.Square, Select = true });
        #endregion
    }

    public static async Task<Registration> Register(AnnotationToolsCapability tools)
    {
        #region register
        var registration = await tools.RegisterAsync("""
            {
                "id": "red-arrow",
                "extends": "line",
                "defaults": {
                    "color": "#dc143c",
                    "strokeWidth": 2,
                    "lineEndings": { "start": "none", "end": "closed-arrow" }
                },
                "clickCreate": { "length": 80, "anchor": "end" },
                "afterCreate": { "select": false, "tool": "default" }
            }
            """);

        // Activate it like any other: ToolId redArrow = "red-arrow";
        // registration.Unregister() takes it away again.
        #endregion
        return registration;
    }

    public static async Task<PdfViewer> StartupDefaults()
    {
        #region startup-defaults
        var viewer = await PdfViewer.CreateAsync(new PdfViewerOptions
        {
            Interaction = true,
            Annotation = """
                {
                    "tools": [
                        { "id": "square", "defaults": { "interiorColor": "#fff3bf", "strokeWidth": 2 } },
                        { "id": "highlight", "defaults": { "opacity": 0.6 } },
                        { "id": "free-text", "defaults": { "fontFamily": "times-roman", "fontSize": 16 } }
                    ]
                }
                """,
        });
        #endregion
        return viewer;
    }

    public static async Task Settings(AnnotationCapability annotations)
    {
        #region settings
        // Members you leave out keep their values. ResetSettingsAsync goes back to the options'.
        await annotations.UpdateSettingsAsync("""
            {
                "afterCreate": { "tool": "default" },
                "snap": { "alignment": false },
                "editable": ["highlight", "ink"]
            }
            """);
        #endregion
    }

    public static async Task StylePanel(AnnotationCapability annotations)
    {
        #region style-panel
        using var selection = annotations.GetSelection();
        var panel = await selection.GetPropsAsync();
        using var values = JsonDocument.Parse(panel.ValuesJson);

        foreach (var property in panel.Properties)
        {
            var value = panel.Mixed.Contains(property.Key) ? "mixed"
                : values.RootElement.TryGetProperty(property.Key, out var current) ? current.GetRawText()
                : "not set";
            Console.WriteLine($"{property.Label} ({property.Control}): {value}");
        }

        // What a control does when the user picks a value.
        var result = await selection.UpdateAsync(new JsonObject { ["opacity"] = 0.5 }.ToJsonString());
        foreach (var failure in result.Failed)
        {
            Console.WriteLine($"{failure.AnnotationRef}: {failure.Error.Message}");
        }
        #endregion
    }

    public static async Task Polygon(AnnotationCapability annotations, Action<bool, bool> showDoneAndCancel, CancellationToken stop)
    {
        #region draft-buttons
        await foreach (var change in annotations.ObserveEvents(stop))
        {
            if (change is AnnotationEvent.DraftChanged { Draft: var draft })
            {
                // Done stays disabled until there are enough corners for the shape.
                var canFinish = draft is not null && (bool)JsonNode.Parse(draft.DraftJson)!["canFinish"]!;
                showDoneAndCancel(draft is not null, canFinish);
            }
        }
        #endregion
    }

    public static async Task FinishOrCancel(AnnotationCapability annotations, bool done)
    {
        #region finish-draft
        using var drafts = annotations.GetDrafts();
        if (done)
        {
            // A finished shape arrives as AnnotationEvent.Created.
            await drafts.FinishCreationDraftAsync();
        }
        else
        {
            await drafts.CancelAsync();
        }
        #endregion
    }

    public static async Task InkBehavior(AnnotationToolsCapability tools)
    {
        #region ink-behavior
        var behavior = await tools.SetInkBehaviorAsync(
            new InkToolBehavior(JoinWindow: TimeSpan.FromSeconds(2), Straightens: true),
            ToolId.Ink);
        #endregion
    }

    public static async Task<AnnotationRef> TextBox(AnnotationCapability annotations, PageRef page)
    {
        #region text-box
        var box = await annotations.CreateAsync(
            new FreeTextAnnotationDraft(new PdfRect(72, 212, 200, 60))
            {
                Contents = "Approved",
                FontFamily = "helvetica",
                FontSize = 18,
                TextAlign = AnnotationTextAlignment.Center,
                VerticalAlign = AnnotationVerticalAlignment.Middle,
                FontColor = new AnnotationColor(0, 0, 0), // the text
                Color = new AnnotationColor(0, 100, 0), // the border
                InteriorColor = new AnnotationColor(230, 255, 230), // the background
            },
            page);
        #endregion
        return box;
    }

    public static async Task Callout(AnnotationCapability annotations, PageRef page)
    {
        #region callout
        await annotations.CreateAsync(
            new FreeTextAnnotationDraft(new PdfRect(300, 132, 180, 60))
            {
                Contents = "This total is wrong",
                Intent = AnnotationFreeTextIntent.FreeTextCallout,
                // From what it points at, by way of a bend, to the edge of the box.
                CalloutLine = new AnnotationCalloutLine.Kneed(new(200, 272), new(250, 162), new(300, 162)),
                LineEnding = AnnotationLineEnding.OpenArrow,
            },
            page);
        #endregion
    }

    public static async Task RichText(AnnotationCapability annotations, AnnotationRef box)
    {
        #region rich-text
        await annotations.UpdateAsync(box, new FreeTextAnnotationPatch
        {
            RichText = new AnnotationRichText(
            [
                new([
                    new("Total is "),
                    new("wrong") { Style = new() { ["weight"] = 700, ["color"] = "#cc0000" } },
                    new(", see page 4."),
                ]),
            ]),
        });
        #endregion
    }

    public static async Task EditText(
        AnnotationCapability annotations, Action<AnnotationInfo> showEditor, Action hideEditor, CancellationToken stop)
    {
        #region text-editing
        // Subscribe before you ask, so no change falls between the two.
        var events = annotations.ObserveEvents(stop);
        using var drafts = annotations.GetDrafts();
        if (await drafts.GetEditingRefAsync(stop) is { } open && await annotations.GetAsync(open, stop) is { } current)
        {
            showEditor(current);
        }

        await foreach (var change in events)
        {
            if (change is not AnnotationEvent.EditingChanged editing) continue;
            var info = editing.AnnotationRef is { } edited ? await annotations.GetAsync(edited, stop) : null;
            if (info is null) hideEditor();
            else showEditor(info); // over info.Rect, holding info.Contents
        }
        #endregion
    }

    public static async Task TypeText(AnnotationDraftsCapability drafts, AnnotationRef box, string wholeText)
    {
        #region type-text
        // From a double-click of your own or an Edit button. The pointer tool starts one by itself.
        await drafts.BeginTextEditAsync(box);

        // On each change in your editor, with all of its text.
        await drafts.DraftContentsAsync(box, wholeText);

        // When the editor closes.
        await drafts.EndTextEditAsync();
        #endregion
    }

    public static async Task FormatWords(
        AnnotationDraftsCapability drafts, AnnotationSelectionCapability selection, AnnotationRef box, int start, int end)
    {
        #region format-words
        // On each selection change in your editor. Offsets count .NET chars.
        await drafts.SetTextSelectionAsync(box, start, end);

        // When the user presses Bold or Ctrl+B. There are Italic and Underline too.
        await selection.ToggleAsync(AnnotationTextFormat.Bold);
        #endregion
    }

    public static async Task Scale(PdfViewer viewer, DocumentInfo document, PageRef page)
    {
        #region scale
        using var measurement = await viewer.GetMeasurementAsync(document);
        if (!await measurement.CanCalibrateAsync()) return;

        // From the list: 1:100 on every page.
        await measurement.SetPresetAsync(new MeasurementPageTarget.All(), "metric-100");

        // From a length you know: these two points are 90 centimeters apart in reality.
        var reports = await measurement.CalibrateAsync(
            new MeasurementCalibrateInput(page, new PdfPoint(72, 100), new PdfPoint(216, 100), 90, "cm"));
        foreach (var failed in reports.OfType<ScaleChangeReport.ScaleFailed>())
        {
            Console.WriteLine($"no scale written: {failed.Error.Detail}");
        }

        // Another unit or number of decimals at the same scale.
        var here = new MeasurementPageTarget.Page(page);
        await measurement.SetUnitAsync(here, "m");
        await measurement.SetAreaUnitAsync(here, "m2");
        await measurement.SetPrecisionAsync(here, 100);
        #endregion
    }

    public static async Task FeetAndInches(MeasurementCapability measurement, PageRef page)
    {
        #region feet-and-inches
        // 1/4 inch on paper is 1 foot. The preset works out the feet in one point.
        var here = new MeasurementPageTarget.Page(page);
        await measurement.SetPresetAsync(here, "imperial-quarter");

        if ((await measurement.GetPageScaleAsync(page)).Measure is { } scale)
        {
            await measurement.SetScaleAsync(here, scale with
            {
                // Whole feet, then what's left in inches, to the nearest 1/16.
                Distance =
                [
                    new PdfNumberFormat("ft") { Conversion = 1 },
                    new PdfNumberFormat("in") { Conversion = 12, Fraction = MeasureFraction.Fraction, Precision = 16 },
                ],
            });
        }
        #endregion
    }

    public static async Task OwnRatio(MeasurementCapability measurement, PageRef page)
    {
        #region own-ratio
        // Paper and Real are lengths in the same unit. Unit is what the labels read in.
        // The list replaces the built-in presets, so name those you want to keep.
        await measurement.UpdateSettingsAsync(new MeasurementConfig
        {
            Presets = [new ScalePreset("detail-25", "1:25", Paper: 1, Real: 25, Unit: "mm")],
        });
        await measurement.SetPresetAsync(new MeasurementPageTarget.Page(page), "detail-25");
        #endregion
    }

    public static async Task Caption(AnnotationCapability annotations, AnnotationRef distance)
    {
        #region caption
        await annotations.UpdateAsync(distance, new LineAnnotationPatch
        {
            CaptionEnabled = true,
            CaptionPosition = AnnotationCaptionPosition.Top,
            Leader = new AnnotationLineLeader(20) { Extension = 5, Offset = 2 },
        });
        #endregion
    }

    public static async Task Calibrate(
        MeasurementCapability measurement, Func<Task<(double Value, string Unit)?>> askLength, CancellationToken stop)
    {
        #region calibration-tool
        var events = measurement.ObserveEvents(stop);
        await measurement.StartCalibrationAsync(stop); // the next line the user draws is the known length

        await foreach (var change in events)
        {
            if (change is not MeasurementEvent.CalibrationRequested { Request: var drawn }) continue;
            if (await askLength() is { Value: > 0 } length)
            {
                await measurement.CalibrateAsync(
                    new MeasurementCalibrateInput(drawn.Page, drawn.From, drawn.To, length.Value, length.Unit),
                    cancellationToken: stop);
            }
            else
            {
                await measurement.DismissCalibrationAsync(stop);
            }
            break;
        }
        #endregion
    }

    public static async Task OwnMeasurement(MeasurementCapability measurement, AnnotationCapability annotations, PageRef page)
    {
        #region own-measurement
        if ((await measurement.GetPageScaleAsync(page)).Measure is { } scale)
        {
            // The engine writes the label from the points and the scale.
            await annotations.CreateAsync(
                new LineAnnotationDraft(new(72, 200), new(216, 200))
                {
                    Intent = AnnotationLineIntent.LineDimension,
                    Measure = scale,
                    CaptionEnabled = true,
                    Color = new AnnotationColor(31, 111, 235),
                },
                page);
        }
        #endregion
    }

    public static async Task Measure(MeasurementCapability measurement, AnnotationCapability annotations, PageRef page)
    {
        #region measure
        if (!await measurement.CanMeasureAsync(page)) return;

        // Draws an annotation, as the tool would, and labels it.
        var room = await measurement.CreateMeasurementAsync(new CreateMeasurementInput(
            MeasurementKind.Area, page, [new(100, 100), new(300, 100), new(300, 250), new(100, 250)]));
        Print(await measurement.ReadoutAsync(room));

        // Draws nothing: for a label that follows the pointer.
        Print(await measurement.MeasureDistanceAsync(page, new PdfPoint(72, 100), new PdfPoint(216, 100)));
        Print(await measurement.MeasureAreaAsync(page, [new(100, 100), new(300, 100), new(300, 250)]));

        static void Print(MeasurementReading reading) => Console.WriteLine(reading switch
        {
            MeasurementReading.Value value => value.Readout.Label,
            MeasurementReading.Unavailable none => $"no value: {none.Reason}",
            _ => "",
        });
        #endregion
    }
}
