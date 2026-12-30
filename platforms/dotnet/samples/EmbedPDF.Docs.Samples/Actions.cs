using System.Diagnostics;
using System.Text.Json;
using EmbedPDF;
using EmbedPDF.Scripting.Jint;

namespace DocsSamples;

#region web-links
public static class WebLinks
{
    static readonly string[] Schemes = ["http", "https", "mailto", "tel"];

    /// <summary>Opens an address a document supplied, once the person has seen it and agreed.</summary>
    public static async Task<bool> OpenAsync(string address, Func<Uri, Task<bool>> confirm)
    {
        // Uri lowercases the scheme. An address without one isn't absolute and is refused.
        if (!Uri.TryCreate(address, UriKind.Absolute, out var uri) || !Schemes.Contains(uri.Scheme)) return false;
        if (!await confirm(uri)) return false;

        Process.Start(new ProcessStartInfo(uri.AbsoluteUri) { UseShellExecute = true });
        return true;
    }
}
#endregion

#region app-links
public static class AppLinks
{
    public static async Task OpenAsync(string address, Func<Uri, Task<bool>> confirm, Action<string> showInApp)
    {
        // Compare the whole host: app.example.com.evil.test ends differently.
        if (Uri.TryCreate(address, UriKind.Absolute, out var uri)
            && uri.Scheme == Uri.UriSchemeHttps && uri.IdnHost == "app.example.com" && uri.IsDefaultPort)
        {
            showInApp(uri.PathAndQuery);
            return;
        }
        await WebLinks.OpenAsync(address, confirm);
    }
}
#endregion

#region ui-handler
public sealed class DocumentUi(SynchronizationContext ui, Func<Uri, Task<bool>> confirm) : IActionUiHandler
{
    public void OpenUri(string uri, ActionUriOptions options) =>
        ui.Post(_ => { _ = WebLinks.OpenAsync(uri, confirm); }, null);

    public void Alert(string message, ActionAlertOptions options) =>
        ui.Post(_ => Console.WriteLine($"The document says: {message}"), null);

    public void Print(ActionUiContext? context)
    {
        // No context: a Print action, which the policy has let through. Otherwise a script asks, for a person or by itself.
        if (context is null or { Origin: ActionOrigin.User, Phase: ScriptPhase.User })
        {
            ui.Post(_ => Console.WriteLine("Show your print dialog"), null);
        }
    }

    public void GotoPage(double page, ActionUiContext context) =>
        ui.Post(_ => Console.WriteLine($"Go to page index {page}"), null);
}
#endregion

#region self-printing-ui
/// <summary>Your usual handler, for a PDF that may print by itself. Only a script that the passing pointer runs still can't.</summary>
public sealed class SelfPrintingUi(DocumentUi usual, Action showPrintDialog) : IActionUiHandler
{
    public void OpenUri(string uri, ActionUriOptions options) => usual.OpenUri(uri, options);

    public void Alert(string message, ActionAlertOptions options) => usual.Alert(message, options);

    public void GotoPage(double page, ActionUiContext context) => usual.GotoPage(page, context);

    // Go to your UI thread in showPrintDialog, and return at once.
    public void Print(ActionUiContext? context)
    {
        if (context?.Origin is not ActionOrigin.Hover) showPrintDialog();
    }
}
#endregion

public sealed class QuietAlerts(SynchronizationContext ui)
{
    #region quiet-alerts
    public void Alert(string message, ActionAlertOptions options)
    {
        if (options is not { Origin: ActionOrigin.User, Phase: ScriptPhase.User }) return;
        ui.Post(_ => Console.WriteLine($"The document says: {message}"), null);
    }
    #endregion
}

#region submit-handler
public sealed class FormInbox(HttpClient http, Uri endpoint) : IActionSubmitHandler
{
    public void Submit(ActionSubmitRequest request)
    {
        // Return at once. The request's own Url is the document's, so it's ignored here.
        _ = Task.Run(() => SendAsync(request));
    }

    async Task SendAsync(ActionSubmitRequest request)
    {
        var values = new List<KeyValuePair<string, string>>();
        foreach (var entry in request.Entries)
        {
            switch (entry.Value)
            {
                case FormSubmissionValue.Text text:
                    values.Add(new(entry.Name, text.Value));
                    break;
                case FormSubmissionValue.List list:
                    values.AddRange(list.Values.Select(value => new KeyValuePair<string, string>(entry.Name, value)));
                    break;
                case FormSubmissionValue.NameOnly: // an empty field the form asked to include
                    values.Add(new(entry.Name, ""));
                    break;
            }
        }

        try
        {
            using var response = await http.PostAsync(endpoint, new FormUrlEncodedContent(values));
            response.EnsureSuccessStatusCode();
        }
        catch (Exception error) when (error is HttpRequestException or TaskCanceledException)
        {
            Console.WriteLine($"The form wasn't sent: {error.Message}");
        }
    }
}
#endregion

#region executor
public sealed class LoggedNamedActions : IActionExecutor
{
    public Task<ActionExecutorResult> ExecuteAsync(PdfActionNode node, ActionContext context)
    {
        Console.WriteLine($"{context.Origin} asked for {node.Json}");
        return Task.FromResult<ActionExecutorResult>(new ActionExecutorResult.Inert("this app has no named actions"));
    }
}
#endregion

public static class Actions
{
    public static async Task Options()
    {
        #region options
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Link()
            .Form(new FormConfig())
            .Actions(new ActionsConfig())
            .Build());
        #endregion
    }

    public static async Task List(LinkCapability links, PageRef page)
    {
        #region list
        await links.EnsureLoadedAsync(page);
        foreach (var link in await links.GetLinksAsync(page))
        {
            Console.WriteLine($"{link.Bounds}: {await links.GetLabelAsync(link)}");
        }
        #endregion
    }

    public static async Task LinkList(
        PdfViewer viewer, DocumentInfo document, LinkCapability links, Action<string, Func<Task>> addRow, CancellationToken stop)
    {
        #region link-list
        // Page by page, so the first rows show at once and a cancel stops the reading.
        foreach (var info in await viewer.GetPagesAsync(document, stop))
        {
            await links.EnsureLoadedAsync(info.Page, stop);
            foreach (var link in await links.GetLinksAsync(info.Page, stop))
            {
                var label = await links.GetLabelAsync(link, stop);
                addRow($"Page {info.Index + 1}: {label}", () => links.ActivateAsync(link));
            }
        }
        #endregion
    }

    public static async Task LinkLog(LinkCapability links, Action<string> log, CancellationToken stop)
    {
        #region link-log
        await foreach (var e in links.ObserveEvents(stop))
        {
            if (e is not LinkEvent.Activated activated) continue;
            using var target = JsonDocument.Parse(activated.TargetJson);
            var kind = target.RootElement.GetProperty("kind").GetString();
            var host = kind == "uri" && Uri.TryCreate(target.RootElement.GetProperty("uri").GetString(), UriKind.Absolute, out var uri)
                ? uri.Host
                : "";
            log($"link: {kind} {host}");
        }
        #endregion
    }

    public static async Task TryRule(ActionsCapability actions)
    {
        #region try-rule
        await actions.UpdatePolicyAsync(new ActionPolicyPatch
        {
            Named = new PartialActionPolicyRow { User = ActionPolicyDecision.Block },
        });

        var result = await actions.ExecuteNamedAsync("NextPage");
        foreach (var node in result.Nodes) Console.WriteLine($"{node.NodeType}: {node.Status} {node.Detail}");
        #endregion
    }

    public static async Task NamedButtons(ActionsCapability actions, Action<string, bool, Func<Task>> addButton)
    {
        #region named-buttons
        foreach (var name in new[] { "FirstPage", "PrevPage", "NextPage", "LastPage", "Print" })
        {
            addButton(name, await actions.CanExecuteNamedAsync(name), () => actions.ExecuteNamedAsync(name));
        }
        #endregion
    }

    public static async Task Total(FormCapability form)
    {
        #region total
        await form.SetValueAsync(new FormFieldRef.Fqn("subtotal"), new FormValueInput.Value("100"));
        if (await form.GetFieldAsync(new FormFieldRef.Fqn("total")) is { Detail: FormFieldDetail.Text total })
        {
            Console.WriteLine(total.Value);
        }
        #endregion
    }

    public static async Task PrintOnOpen(PdfViewer viewer, string path, SelfPrintingUi selfPrinting)
    {
        #region print-on-open
        var document = await viewer.OpenFileAsync(path);
        var actions = await viewer.GetActionsAsync(document);

        // The policy is the viewer's, so every document it opens may print by itself from now on.
        await actions.UpdatePolicyAsync(new ActionPolicyPatch
        {
            Print = new PartialActionPolicyRow { Lifecycle = ActionPolicyDecision.Allow },
        });

        // This starts the opening actions, so the rule has to be there first. So does the stage when it shows
        // the first page: give it a size only after this, or the print is dropped and doesn't come again.
        await actions.SetUiHandlerAsync(selfPrinting);
        #endregion
    }

    public static async Task Follow(LinkCapability links, PageRef page, PdfPoint point, Func<Uri, Task<bool>> confirm)
    {
        #region follow
        await links.EnsureLoadedAsync(page);
        switch (await links.ActivateAtAsync(page, point))
        {
            // Never open an OpenedUri: your viewer platform has that address already.
            case LinkActivation.Uri link:
                await WebLinks.OpenAsync(link.Value, confirm);
                break;
            case LinkActivation.Destination destination:
                Console.WriteLine($"No stage to move. The link goes to {destination.DestinationJson}");
                break;
            case LinkActivation.Named named:
                Console.WriteLine($"The document asked for {named.Name}");
                break;
            case LinkActivation.Reported reported:
                Console.WriteLine($"Not followed: {reported.TargetJson}");
                break;
        }
        #endregion
    }

    public static async Task Taps(LinkCapability links, Func<Uri, Task<bool>> confirm, CancellationToken stop)
    {
        #region taps
        using Registration taps = await links.RegisterTapHandlerAsync();
        await foreach (var e in links.ObserveEvents(stop))
        {
            // With the Actions plugin an address goes to its UI handler instead, and with a viewer platform to that.
            if (e is LinkEvent.Activated { Activation: LinkActivation.Uri link })
            {
                await WebLinks.OpenAsync(link.Value, confirm);
            }
        }
        #endregion
    }

    public static async Task Handlers(ActionsCapability actions, DocumentUi documentUi, FormInbox inbox)
    {
        #region handlers
        Registration ui = await actions.SetUiHandlerAsync(documentUi);
        Registration submit = await actions.SetSubmitHandlerAsync(inbox);
        #endregion
    }

    public static async Task Policy(ActionsCapability actions)
    {
        #region policy
        // Web addresses and form submissions do nothing in any document, whatever the handlers are.
        var never = new PartialActionPolicyRow
        {
            User = ActionPolicyDecision.Block,
            Hover = ActionPolicyDecision.Block,
            Lifecycle = ActionPolicyDecision.Block,
        };
        await actions.UpdatePolicyAsync(new ActionPolicyPatch { Uri = never, SubmitForm = never });
        #endregion
    }

    public static async Task Execute(ActionsCapability actions, LoggedNamedActions executor)
    {
        #region execute
        ActionDispatchResult next = await actions.ExecuteNamedAsync("NextPage");
        Console.WriteLine(next.Status);

        // Read what the document does on open, without running it.
        using PdfActionTree? open = await actions.GetActionTreeAsync(new ActionTreeSource.Document(null));
        Console.WriteLine(open is null ? "nothing on open" : $"on open: {open.RootType}");

        // From now on this executor answers every named action except Print. Keep the registration:
        // disposing it doesn't bring the viewer's own handling back.
        Registration registration = await actions.RegisterExecutorAsync("named", executor);
        #endregion
    }

    public static async Task Scripting()
    {
        #region scripting
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Interaction()
            .Form(new FormConfig())
            .Actions(ActionsConfig.ForCurrentTimeZone() with
            {
                JavaScript = new ActionsJavaScriptConfig(Enabled: true)
                {
                    Engine = new JintScriptEngineFactory(),
                },
            })
            .Build());
        #endregion
    }

    public static ActionsJavaScriptConfig ScriptTime()
    {
        #region script-time
        var javaScript = new ActionsJavaScriptConfig(Enabled: true)
        {
            Engine = new JintScriptEngineFactory(),
            // Only the time differs from the defaults. A budget has to name all five.
            Budget = new ActionsScriptBudget(
                MaxExecutionMs: 1000, MaxMemoryBytes: 16_777_216, MaxStackBytes: 524_288, MaxEffects: 256, MaxOutputBytes: 1_048_576),
        };
        #endregion
        return javaScript;
    }

    public static async Task Identity(ActionsCapability actions)
    {
        #region identity
        await actions.UpdateSettingsAsync(new ActionsSettingsPatch
        {
            JavaScript = new ActionsJavaScriptSettingsPatch
            {
                Identity = new ActionsScriptIdentity { Name = "Applicant", LoginName = "" },
            },
        });
        #endregion
    }

    public static async Task NoLifecycle()
    {
        #region no-lifecycle
        // Nothing runs on its own. Clicks still work.
        await using var viewer = await PdfViewer.CreateAsync(new PdfViewerOptionsBuilder()
            .Actions(new ActionsConfig
            {
                OpenSequence = OpenSequence.Off,
                Triggers = new TriggerGates { Document = false, Page = false, Annotation = false },
            })
            .Build());
        #endregion
    }

    public static async Task Close(PdfViewer viewer, DocumentInfo document, ActionsCapability actions)
    {
        #region close
        await actions.PrepareCloseAsync();
        await viewer.CloseAsync(document);
        #endregion
    }

    public static async Task Events(ActionsCapability actions, CancellationToken cancellationToken)
    {
        #region events
        await foreach (var e in actions.ObserveEvents(cancellationToken))
        {
            switch (e)
            {
                case ActionsEvent.Executed executed:
                    foreach (var node in executed.Result.Nodes)
                    {
                        if (node.Status != ActionNodeStatus.Executed) Console.WriteLine($"{node.NodeType}: {node.Status} {node.Detail}");
                    }
                    break;
                case ActionsEvent.DiagnosticReported diagnostic:
                    Console.WriteLine($"{diagnostic.Action}: {diagnostic.Code}");
                    break;
                case ActionsEvent.ScriptFailed failed:
                    Console.WriteLine($"{failed.Error.Kind}: {failed.Error.Message}");
                    break;
            }
        }
        #endregion
    }
}
