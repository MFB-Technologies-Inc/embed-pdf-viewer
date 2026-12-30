using System.Globalization;
using System.Reflection;
using System.Text.Json;
using System.Text.Json.Serialization;
using EmbedPDF;

namespace DocsSamples;

#region commands-platform
/// <summary>The clipboard and the save dialog, from your UI framework.</summary>
public sealed class AppCommandsPlatform(
    SynchronizationContext ui,
    Func<string, Task> setClipboardText,
    Func<byte[], Task> setClipboardPng,
    Action<byte[], string, string> offerFile) : IStandardCommandsPlatform
{
    // Runs on the viewer's own thread: hand the bytes over and return.
    public void SaveFile(byte[] bytes, string fileName, string contentType) =>
        ui.Post(_ => offerFile(bytes, fileName, contentType), null);

    // These two run on the thread pool. A task that faults fails the copy command.
    public Task CopyTextAsync(string text) => setClipboardText(text);

    public Task CopyImageAsync(byte[] png) => setClipboardPng(png);
}
#endregion

#region ruler-tool
/// <summary>Measures along a drag, in page points, while the ruler tool is active.</summary>
public sealed class RulerHandler(SynchronizationContext ui, Action<PageRef, PdfPoint, PdfPoint> show, Action hide) : IInteractionHandler
{
    PointerPageHit? start;

    public bool EnabledFor(InteractionTool tool) => tool.Enables.Contains("app-ruler");

    public bool OnDown(PointerSample sample)
    {
        start = sample.Page;
        return start is not null;
    }

    public void OnMove(PointerSample sample)
    {
        // The pointer can be over another page, or over none.
        if (start is { } from && sample.Page is { } to && to.Page == from.Page)
        {
            ui.Post(_ => show(from.Page, from.Point, to.Point), null);
        }
    }

    // The line stays after the drag. A cancelled one takes it away.
    public void OnUp(PointerSample sample) => OnMove(sample);

    public void OnCancel(PointerSample sample) => ui.Post(_ => hide(), null);
}
#endregion

#region panel-props
public sealed record CommentsProps(string? ThreadId);

[JsonSerializable(typeof(CommentsProps))]
[JsonSerializable(typeof(ShellSnapshot))]
public sealed partial class PanelJson : JsonSerializerContext;
#endregion

#region pin-tool
/// <summary>Drops a pin where the pointer comes up, while the pin tool is active.</summary>
public sealed class PinHandler(SynchronizationContext ui, Action<PageRef, PdfPoint> drop) : IInteractionHandler
{
    public bool EnabledFor(InteractionTool tool) => tool.Enables.Contains("app-pin");

    // True captures the gesture, so the matching up comes here too.
    public bool OnDown(PointerSample sample) => sample.Page is not null;

    // Runs on the viewer's own thread: hand the point over and return.
    public void OnUp(PointerSample sample)
    {
        if (sample.Page is { } hit) ui.Post(_ => drop(hit.Page, hit.Point), null);
    }

    // Left out, a cancelled gesture would call OnUp and drop a pin.
    public void OnCancel(PointerSample sample) { }
}
#endregion

public static class CommandsAndPanels
{
    public static async Task RegisterPin(InteractionCapability interaction, PinHandler handler)
    {
        #region register-tool
        ToolId pin = "pin";
        var tool = await interaction.RegisterToolAsync(new InteractionTool(pin, "crosshair", ["app-pin"]));
        var pointer = await interaction.RegisterHandlerAsync(handler, id: "app-pin", priority: 0);

        await interaction.ActivateToolAsync(pin);

        // When the feature goes away.
        await interaction.ActivateDefaultToolAsync();
        pointer.Dispose();
        tool.Dispose();
        #endregion
    }

    #region show-pins
    public sealed record Pin(PageRef Page, PdfPoint Point);

    static async Task FollowPinsAsync(
        StageCapability stage, Func<IReadOnlyList<Pin>> pins, Action<IReadOnlyList<PdfPoint>> show, CancellationToken stop)
    {
        // Call PlaceAsync once more yourself when a pin is dropped: that doesn't move the camera.
        var events = stage.ObserveEvents(stop);
        await PlaceAsync();
        await foreach (var change in events)
        {
            if (change is StageEvent.CameraChanged) await PlaceAsync();
        }

        async Task PlaceAsync()
        {
            var visible = (await stage.GetVisiblePagesAsync(stop)).Select(page => page.Page).ToHashSet();
            var placed = new List<PdfPoint>();
            foreach (var pin in pins().Where(pin => visible.Contains(pin.Page)))
            {
                if (await stage.PageToViewportAsync(pin.Page, pin.Point, stop) is { } point) placed.Add(point);
            }
            show(placed);
        }
    }
    #endregion

    public static async Task PinCommand(PdfViewer viewer, CommandsCapability commands, I18nCapability i18n)
    {
        #region tool-command
        await i18n.AddTranslationsAsync("en", new Dictionary<string, string> { ["commands.tool.pin"] = "Drop a pin" });

        await commands.RegisterAsync(new CommandDefinition("app:pin", "Drop a pin")
        {
            Shortcuts = ["P"],
            Handler = new CommandHandler(run: async context =>
            {
                var documents = await viewer.GetDocumentsAsync();
                if (documents.FirstOrDefault(document => document.Id == context.DocumentId) is not { } document) return;
                using var interaction = await viewer.GetInteractionAsync(document);
                await interaction.ActivateToolAsync("pin");
            }),
        });
        #endregion
    }

    #region shortcut-text
    static string ShortcutText(string shortcut)
    {
        // The key itself can be a plus, as in "Mod++".
        var end = shortcut.Length > 1 ? shortcut.LastIndexOf('+', shortcut.Length - 2) + 1 : 0;
        var modifiers = shortcut[..end].Split('+', StringSplitOptions.RemoveEmptyEntries);
        var key = shortcut[end..] switch
        {
            "ArrowLeft" => "←",
            "ArrowRight" => "→",
            "NumpadAdd" => "Num +",
            "NumpadSubtract" => "Num -",
            var other => other,
        };
        // A Mac menu puts the signs in this order, whatever order the shortcut has.
        const string macOrder = "⌃⌥⇧⌘";
        return OperatingSystem.IsMacOS()
            ? string.Concat(modifiers
                .Select(name => name switch { "Mod" or "Meta" => '⌘', "Shift" => '⇧', "Alt" => '⌥', _ => '⌃' })
                .OrderBy(sign => macOrder.IndexOf(sign))) + key
            : string.Join("+", modifiers.Select(name => name == "Mod" ? "Ctrl" : name).Append(key));
    }
    #endregion

    public static string Tooltip(string shortcut) => ShortcutText(shortcut);

    public static Task ShowPins(StageCapability stage, Func<IReadOnlyList<Pin>> pins, Action<IReadOnlyList<PdfPoint>> show, CancellationToken stop) =>
        FollowPinsAsync(stage, pins, show, stop);

    public static async Task Install(IStandardCommandsPlatform platform)
    {
        #region standard-commands
        var options = new PdfViewerOptionsBuilder()
            .Stage(new StageConfig())
            .Interaction()
            .Selection()
            .Annotation()
            .History()
            .Commands()
            // Name the lists whose plugins you install.
            .StandardCommands(
            [
                StandardCommandList.Stage, StandardCommandList.Interaction, StandardCommandList.Selection,
                StandardCommandList.Annotation, StandardCommandList.History, StandardCommandList.Document,
            ])
            .Build();

        await using var viewer = await PdfViewer.CreateAsync(options);
        viewer.SetCommandsPlatform(platform);
        using var commands = await viewer.GetCommandsAsync();
        #endregion
    }

    #region toolbar
    static async Task FollowToolbarAsync(
        PdfViewer viewer, CommandsCapability commands, DocumentInfo document,
        Action<IReadOnlyList<ResolvedCommand>> show, CancellationToken stop)
    {
        // Subscribe first, so a change made during the first read isn't missed.
        var revisions = viewer.ObserveStateRevisions(stop);
        try
        {
            await ShowAsync();
            await foreach (var _ in revisions) await ShowAsync();
        }
        catch (OperationCanceledException)
        {
            // The toolbar went away.
        }

        async Task ShowAsync()
        {
            var all = await commands.GetCommandsAsync(document, stop);
            show([.. all.Where(command => command.Visible && command.Id != "document:print")]);
        }
    }
    #endregion

    #region modes
    static readonly Dictionary<string, string[]> Modes = new()
    {
        ["read"] = ["zoom:out", "zoom:in", "tool:pointer", "tool:pan"],
        ["review"] = ["tool:pointer", "tool:highlight", "tool:ink", "history:undo", "history:redo"],
    };

    static async Task<IReadOnlyList<ResolvedCommand>> SwitchModeAsync(
        string mode, CommandsCapability commands, InteractionCapability interaction, DocumentInfo document)
    {
        await interaction.ActivateDefaultToolAsync();
        var bar = await Task.WhenAll(Modes[mode].Select(id => commands.ResolveAsync(id, document)));
        return [.. bar.OfType<ResolvedCommand>().Where(command => command.Visible)];
    }
    #endregion

    public static Task<IReadOnlyList<ResolvedCommand>> Mode(string mode, CommandsCapability commands, InteractionCapability interaction, DocumentInfo document) =>
        SwitchModeAsync(mode, commands, interaction, document);

    public static Task Toolbar(PdfViewer viewer, CommandsCapability commands, DocumentInfo document, Action<IReadOnlyList<ResolvedCommand>> show, CancellationToken stop) =>
        FollowToolbarAsync(viewer, commands, document, show, stop);

    public static async Task Run(CommandsCapability commands, DocumentInfo document)
    {
        #region run-command
        try
        {
            switch (await commands.ExecuteAsync("zoom:fit-width", document))
            {
                case CommandExecuteResult.Executed:
                    break;
                case CommandExecuteResult.Rejected rejected:
                    Console.WriteLine($"Didn't run: {rejected.Reason}"); // NotFound, Disabled or Hidden
                    break;
            }
        }
        catch (PdfException error)
        {
            Console.WriteLine($"Ran and failed: {error.Message}");
        }
        #endregion
    }

    public static async Task Keys(CommandsCapability commands, CommandKeyStroke stroke, bool editing)
    {
        #region match-stroke
        // For Ctrl+Z, stroke is new CommandKeyStroke("z", Ctrl: true).
        var match = await commands.MatchStrokeAsync(stroke, isMac: OperatingSystem.IsMacOS(), inTextField: editing);
        if (match is { Refusal: null })
        {
            await commands.ExecuteAsync(match.CommandId);
        }
        else if (match is { Refusal: { } refusal })
        {
            Console.WriteLine(refusal.Message); // "Download isn't allowed", say
        }
        #endregion
    }

    public static async Task Palette(CommandsCapability commands, DocumentInfo document, string query)
    {
        #region palette
        foreach (var command in await commands.SearchAsync(query, document))
        {
            Console.WriteLine($"{command.Label}  {string.Join(", ", command.Shortcuts)}");
        }
        #endregion
    }

    #region own-command
    static Task<Registration> RegisterApproveAsync(CommandsCapability commands, Func<string?, Task> approve) =>
        commands.RegisterAsync(new CommandDefinition("review:approve", "Approve")
        {
            Icon = "check",
            Shortcuts = ["Mod+Shift+A"],
            Categories = ["review"],
            Handler = new CommandHandler(
                run: context => approve(context.DocumentId),
                enabled: context => StatusIs(context, "review"),
                active: context => StatusIs(context, "approved")),
        });

    static bool StatusIs(CommandContext context, string status)
    {
        using var state = JsonDocument.Parse(context.AppStateJson);
        return state.RootElement.ValueKind == JsonValueKind.Object
            && state.RootElement.TryGetProperty("status", out var value)
            && value.ValueKind == JsonValueKind.String
            && value.GetString() == status;
    }
    #endregion

    public static async Task Permission(CommandsCapability commands, Func<string?, Task> approve)
    {
        #region command-permission
        // Once, when your app starts.
        await commands.RegisterAsync(new CommandDefinition("review:approve", "Approve")
        {
            Handler = new CommandHandler(
                run: context => approve(context.DocumentId),
                enabled: context =>
                {
                    using var state = JsonDocument.Parse(context.AppStateJson);
                    return state.RootElement.TryGetProperty("mayApprove", out var ids)
                        && ids.EnumerateArray().Any(id => id.GetString() == context.DocumentId);
                }),
        });
        #endregion
    }

    public static async Task PermissionOfDocument(PdfViewer viewer, DocumentInfo document, CommandsCapability commands, List<string> mayApprove)
    {
        #region command-permission-document
        // For every document, once it's open. This replaces the whole app state, so add your other values.
        if (await viewer.AllowsAsync(DocumentPermission.AnnotationsCreate, document)) mayApprove.Add(document.Id);
        await commands.SetAppStateAsync(JsonSerializer.Serialize(new { mayApprove }));
        #endregion
    }

    public static async Task Own(CommandsCapability commands, Func<string?, Task> approve)
    {
        #region app-state
        var registration = await RegisterApproveAsync(commands, approve);
        await commands.SetAppStateAsync("""{"status":"review"}""");

        // When the feature goes away. The command goes with it.
        registration.Dispose();
        #endregion
    }

    public static async Task ToolCursor(InteractionCapability interaction)
    {
        #region tool-cursor
        await interaction.SetToolCursorAsync(ToolId.Ink, new Dictionary<string, string> { ["crosshair"] = "my-pen" });
        #endregion
    }

    public static async Task PrintCommand(CommandsCapability commands, Func<string?, Task> printAsync)
    {
        #region print-command
        await commands.RegisterAsync(
            new CommandDefinition("document:print", "Print")
            {
                Icon = "print",
                Shortcuts = ["Mod+P"],
                Categories = ["document"],
                Handler = new CommandHandler(
                    run: context => printAsync(context.DocumentId),
                    enabled: context => context.DocumentId is not null),
            },
            replace: true);
        #endregion
    }

    public static async Task Replace(CommandsCapability commands, Func<string?, Task> saveToServer)
    {
        #region replace-command
        var ours = await commands.RegisterAsync(
            new CommandDefinition("document:download", "Save to server")
            {
                Icon = "download",
                Shortcuts = ["Mod+S"],
                Categories = ["document"],
                Handler = new CommandHandler(run: context => saveToServer(context.DocumentId)),
            },
            replace: true);

        // Later: the standard command comes back.
        ours.Dispose();
        #endregion
    }

    public static async Task TurnOff(CommandsCapability commands, DocumentInfo document)
    {
        #region turn-off
        await commands.DisableCategoryAsync("annotation");
        await commands.DisableCommandAsync("view:rotate-clockwise");

        // Show what this document doesn't allow, greyed, instead of hiding it.
        await commands.UpdateSettingsAsync(new CommandsSettingsPatch { NotAllowed = NotAllowedMode.Disable });

        if (await commands.GetRefusalAsync("document:download", document) is { } refusal)
        {
            Console.WriteLine($"{refusal.Reason}: {refusal.Message}");
        }
        #endregion
    }

    public static async Task Panels(PdfViewer viewer, DocumentInfo document, string threadId)
    {
        #region panels
        using var shell = await viewer.GetShellAsync(document);

        // One panel on the left at a time: opening one closes the other.
        await shell.OpenAsync("thumbnails", exclusive: "left");
        await shell.OpenAsync("comments", new CommentsProps(threadId), PanelJson.Default.CommentsProps, exclusive: "left");

        // What your comments panel reads.
        if (await shell.GetSurfaceAsync("comments") is { Open: true } panel)
        {
            var thread = panel.GetProps(PanelJson.Default.CommentsProps)?.ThreadId;
            Console.WriteLine($"show {thread}");
        }
        #endregion
    }

    public static async Task PanelCommand(CommandsCapability commands)
    {
        #region panel-command
        // No handler: running it opens the panel, or closes it when it's open.
        await commands.RegisterAsync(new CommandDefinition("panel:search", "Search")
        {
            Icon = "search",
            Shortcuts = ["Mod+F"],
            Panel = new CommandPanel("search") { Exclusive = "left", Focus = true },
        });
        #endregion
    }

    public static async Task PanelLayout(ShellCapability shell, ShellCapability other)
    {
        #region panel-layout
        var layout = await shell.GetSnapshotAsync();
        var json = JsonSerializer.Serialize(layout, PanelJson.Default.ShellSnapshot);

        // Later, for this document or another one:
        if (JsonSerializer.Deserialize(json, PanelJson.Default.ShellSnapshot) is { } saved)
        {
            await other.ApplySnapshotAsync(saved with { OpenMenus = [] });
        }
        #endregion
    }

    public static async Task Panes(PdfViewer viewer, DocumentInfo left, DocumentInfo right)
    {
        #region panes
        using var panes = await viewer.GetViewManagerAsync();

        // Both documents opened into one pane, as tabs. Give the second a pane of its own.
        var rightPane = await panes.SplitPaneAsync(right);

        foreach (var pane in await panes.ListPanesAsync())
        {
            Console.WriteLine($"{pane.Id}: {pane.DocumentIds.Count} tabs, showing {pane.ActiveDocumentId}");
        }

        // Dragging a tab from one strip to the other.
        if (await panes.GetPaneOfDocumentAsync(left) is { } leftPane)
        {
            await panes.MoveDocumentAsync(left, leftPane, rightPane, index: 0);
        }
        #endregion
    }

    public static async Task Languages(Assembly assembly)
    {
        #region languages
        var options = new PdfViewerOptionsBuilder()
            .Commands()
            .Stage(new StageConfig())
            .StandardCommands([StandardCommandList.Stage])
            .I18n(new I18nConfig
            {
                // Dutch and Arabic load from embedded files the first time you switch to them.
                Locales = [new LocalePack("en", "English", new Dictionary<string, string> { ["review:approve"] = "Approve" })],
                LazyLocales = ["nl", "ar"],
                Loader = new EmbeddedResourceLocaleLoader(assembly, "MyApp.Locales."),
            })
            .Build();
        #endregion
        await using var viewer = await PdfViewer.CreateAsync(options);
    }

    #region pick-language
    static async Task FollowSystemLanguageAsync(I18nCapability i18n)
    {
        var locales = await i18n.GetLocalesAsync();
        // nl-BE, then nl.
        for (var culture = CultureInfo.CurrentUICulture; culture.Name.Length > 0; culture = culture.Parent)
        {
            var match = locales.FirstOrDefault(locale => string.Equals(locale.Code, culture.Name, StringComparison.OrdinalIgnoreCase));
            if (match is null) continue;
            try
            {
                await i18n.SetLocaleAsync(match.Code);
            }
            catch (PdfException error)
            {
                // The pack didn't load. The language in use stays.
                Console.WriteLine(error.Message);
            }
            return;
        }
    }
    #endregion

    public static Task PickLanguage(I18nCapability i18n) => FollowSystemLanguageAsync(i18n);

    public static async Task Strings(I18nCapability i18n, int count)
    {
        #region strings
        await i18n.AddTranslationsAsync("en", new Dictionary<string, string>
        {
            ["comments.count.one"] = "{count} comment",
            ["comments.count.other"] = "{count} comments",
            ["commands.zoom.in"] = "Closer", // replaces the built-in label
        });

        var title = await i18n.TranslateAsync("comments.count", new Dictionary<string, I18nParam> { ["count"] = count });
        #endregion
        Console.WriteLine(title);
    }

    public static async Task Theme(PdfViewer viewer, SearchCapability search)
    {
        #region theme
        await viewer.UpdateSettingsAsync(new ViewerSettingsPatch { Accent = "#0a7d5a", PageShadow = "none" });
        await search.UpdateSettingsAsync(new SearchSettingsPatch
        {
            Highlight = new SearchHighlightPatch { Color = "#b9e6d3", ActiveColor = "#0a7d5a" },
        });

        // Your view reads them back and paints with them.
        var accent = (await viewer.GetSettingsAsync()).Accent;
        var hits = (await search.GetSettingsAsync()).Highlight;
        #endregion
        Console.WriteLine($"{accent} {hits.Color}");
    }

    public static async Task HoldToPan(InteractionCapability interaction)
    {
        #region hold-tool
        // Space goes down. Ignore the key's repeats: each push needs its own pop.
        await interaction.PushToolAsync(ToolId.Pan);

        // Space comes up: the tool from before is back.
        await interaction.PopToolAsync();
        #endregion
    }
}
