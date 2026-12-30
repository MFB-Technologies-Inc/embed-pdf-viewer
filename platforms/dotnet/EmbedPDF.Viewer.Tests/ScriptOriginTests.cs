using System.Text;
using EmbedPDF.Scripting.Jint;
using Xunit;

namespace EmbedPDF.Viewer.Tests;

/// <summary>
/// Who asked for what a document's scripts do, on a real script engine: the
/// print and message scenarios of <c>crates/plugins/form/tests/script_origin.rs</c>,
/// and two tests of upstream's script prelude
/// (<c>packages/core/acrojs/test/annots.test.ts:118</c> and
/// <c>prelude.test.ts:131</c>).
/// </summary>
public sealed class ScriptOriginTests
{
    /// <summary>
    /// Two pages. <c>quantity</c> is on the first; <c>total</c> is on both and
    /// doubles it, says so and prints; <c>nowhere</c> has no box.
    /// </summary>
    static byte[] Order(string openAction = "", string startUp = "", string pageOpen = "", string total = "event.value = 2 * this.getField('quantity').value; app.alert('asked'); this.print();", string quantityLeft = "")
    {
        static string Js(string source) => $"<< /S /JavaScript /JS ({source.Replace("\\", "\\\\").Replace("(", "\\(").Replace(")", "\\)")}) >>";
        string[] objects =
        [
            $"<< /Type /Catalog /Pages 2 0 R /AcroForm << /Fields [5 0 R 6 0 R 9 0 R] /CO [6 0 R] /DA (/Helv 12 Tf 0 g) /DR << /Font << /Helv 10 0 R >> >> >>"
                + (openAction == "" ? "" : $" /OpenAction {Js(openAction)}")
                + (startUp == "" ? "" : $" /Names << /JavaScript << /Names [(start) {Js(startUp)}] >> >>") + " >>",
            "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [5 0 R 7 0 R]" + (pageOpen == "" ? "" : $" /AA << /O {Js(pageOpen)} >>") + " >>",
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 300 300] /Annots [8 0 R] >>",
            "<< /Type /Annot /Subtype /Widget /FT /Tx /T (quantity) /V (1) /F 4 /P 3 0 R /Rect [20 200 120 220]" + (quantityLeft == "" ? "" : $" /AA << /Bl {Js(quantityLeft)} >>") + " >>",
            $"<< /FT /Tx /T (total) /V (2) /Kids [7 0 R 8 0 R] /AA << /C {Js(total)} >> >>",
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /F 4 /P 3 0 R /Rect [20 150 120 170] >>",
            "<< /Type /Annot /Subtype /Widget /Parent 6 0 R /F 4 /P 4 0 R /Rect [20 150 120 170] >>",
            "<< /FT /Tx /T (nowhere) /V (x) >>",
            "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
        ];
        var pdf = new StringBuilder("%PDF-1.7\n");
        var offsets = new List<int>();
        for (var i = 0; i < objects.Length; i++)
        {
            offsets.Add(pdf.Length);
            pdf.Append($"{i + 1} 0 obj\n{objects[i]}\nendobj\n");
        }
        var xref = pdf.Length;
        pdf.Append($"xref\n0 {objects.Length + 1}\n0000000000 65535 f \n");
        foreach (var offset in offsets) pdf.Append($"{offset:D10} 00000 n \n");
        pdf.Append($"trailer\n<< /Size {objects.Length + 1} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n");
        return Encoding.Latin1.GetBytes(pdf.ToString());
    }

    /// <summary>What an app's own handler is told.</summary>
    sealed class Told : IActionUiHandler
    {
        readonly Lock gate = new();
        readonly List<(string What, ActionOrigin? Origin, ScriptPhase? Phase)> all = [];
        readonly List<string> messages = [];

        public IReadOnlyList<(string What, ActionOrigin? Origin, ScriptPhase? Phase)> Sorted { get { lock (gate) return [.. all.OrderBy(t => t.What, StringComparer.Ordinal)]; } }
        public IReadOnlyList<string> Messages { get { lock (gate) return [.. messages]; } }

        public void OpenUri(string uri, ActionUriOptions options) { }
        public void Print(ActionUiContext? context) { lock (gate) all.Add(("print", context?.Origin, context?.Phase)); }
        public void Alert(string message, ActionAlertOptions options)
        {
            lock (gate)
            {
                all.Add(("alert", options.Origin, options.Phase));
                messages.Add(message);
            }
        }
        public void GotoPage(double page, ActionUiContext context) { }
    }

    static readonly PartialActionPolicyRow Everyone = new()
    {
        User = ActionPolicyDecision.Adapter, Hover = ActionPolicyDecision.Adapter, Lifecycle = ActionPolicyDecision.Adapter,
    };

    static PdfViewerOptions Options(ActionPolicyPatch policy) => new()
    {
        Interaction = true, Annotation = "", Form = new FormConfig(), Stage = new StageConfig(),
        Actions = new() { Policy = policy, JavaScript = new ActionsJavaScriptConfig(true) { Engine = new JintScriptEngineFactory() } },
    };

    static async Task<(PdfViewer Viewer, DocumentInfo Document, ActionsCapability Actions, FormCapability Form, Told App)> Shown(byte[] pdf, ActionPolicyPatch? policy = null)
    {
        var viewer = await PdfViewer.CreateAsync(Options(policy ?? new ActionPolicyPatch { Alert = Everyone, Print = Everyone }));
        var document = await viewer.OpenAsync(pdf);
        var actions = await viewer.GetActionsAsync(document);
        var form = await viewer.GetFormAsync(document);
        await form.RefreshAsync();
        var app = new Told();
        using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(20));
        var events = actions.ObserveEvents(timeout.Token);
        await actions.SetUiHandlerAsync(app);
        await foreach (var e in events)
        {
            if (e is ActionsEvent.OpenSequenceCompleted) break;
        }
        var stage = await viewer.GetStageAsync(document);
        await stage.SetViewportSizeAsync(new PdfSize(300, 300));
        return (viewer, document, actions, form, app);
    }

    static async Task Until(Func<bool> done)
    {
        for (var i = 0; i < 500 && !done(); i++) await Task.Delay(20);
    }

    static readonly (string, ActionOrigin?, ScriptPhase?)[] ByTheUser =
        [("alert", ActionOrigin.User, ScriptPhase.User), ("print", ActionOrigin.User, ScriptPhase.User)];

    static readonly (string, ActionOrigin?, ScriptPhase?)[] ByTheDocument =
        [("alert", ActionOrigin.Lifecycle, ScriptPhase.User), ("print", ActionOrigin.Lifecycle, ScriptPhase.User)];

    [Fact]
    public async Task ACalculationCountsForWhoeverWroteTheValueItFollows()
    {
        foreach (var pdf in new[] { Order(openAction: "this.getField('quantity').value = 3;"), Order(pageOpen: "this.getField('quantity').value = 3;") })
        {
            var (viewer, _, _, _, app) = await Shown(pdf);
            await using var _v = viewer;
            await Until(() => app.Sorted.Count >= 2);
            Assert.Equal(ByTheDocument, app.Sorted);
        }
        var (own, _, _, form, asked) = await Shown(Order());
        await using var _o = own;
        await form.SetValueAsync(new FormFieldRef.Fqn("quantity"), new FormValueInput.Value("3"));
        await Until(() => asked.Sorted.Count >= 2);
        Assert.Equal(ByTheUser, asked.Sorted);
        Assert.Equal(["asked"], asked.Messages);
    }

    /// <summary>
    /// What a control does when the cursor goes from its box to the next: it
    /// starts the write, the blur and the next box's focus in that order,
    /// without waiting in between. The blur's script sees the written value,
    /// and counts for what moved the cursor, here a script of the document. Told
    /// after the focus, the same blur counts as the user's.
    /// </summary>
    [Fact]
    public async Task ABlurToldBeforeTheNextFocusCountsForWhatMovedTheCursor()
    {
        foreach (var (blurFirst, expected) in new[] { (true, ActionOrigin.Lifecycle), (false, ActionOrigin.User) })
        {
            var (viewer, document, actions, form, app) = await Shown(
                Order(total: "event.value = 1;", quantityLeft: "app.alert('left at ' + this.getField('quantity').value);"), new ActionPolicyPatch());
            await using var _v = viewer;
            var page = (await viewer.GetPagesAsync(document))[0].Page;
            var items = await form.GetFillItemsAsync(page);
            var quantity = items.Single(i => i.Label == "quantity");
            var total = items.Single(i => i.Label == "total");
            var asked = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
            await form.AttachFocusTargetAsync(quantity.AnnotationRef!, new Target(() => { }));
            await form.AttachFocusTargetAsync(total.AnnotationRef!, new Target(asked.SetResult));
            await form.NotifyWidgetEventAsync(quantity.FieldRef, quantity.AnnotationRef!, FormWidgetEvent.Focus);

            var byTheDocument = ActionsTests.User with { Origin = ActionOrigin.Lifecycle };
            await actions.ExecuteAsync(ActionsTests.ScriptTree("this.getField('total').setFocus();"), byTheDocument);
            await asked.Task.WaitAsync(TimeSpan.FromSeconds(20));

            Task Written() => form.SetValueAsync(quantity.FieldRef, new FormValueInput.Value("7"));
            Task Left() => form.NotifyWidgetEventAsync(quantity.FieldRef, quantity.AnnotationRef!, FormWidgetEvent.Blur);
            Task Entered() => form.NotifyWidgetEventAsync(total.FieldRef, total.AnnotationRef!, FormWidgetEvent.Focus);
            await Task.WhenAll(blurFirst ? [Written(), Left(), Entered()] : [Written(), Entered(), Left()]);
            await Until(() => app.Messages.Count > 0);
            Assert.Equal(["left at 7"], app.Messages);
            Assert.Equal(expected, app.Sorted.Single(t => t.What == "alert").Origin);
        }
    }

    sealed class Target(Action focused) : IFormFocusTarget
    {
        public bool Focus(bool select) { focused(); return true; }
    }

    /// <summary>
    /// An app's own handler gets every request of a script, whatever the policy
    /// says, with who asked for it. The policy decides for the viewer's own way.
    /// </summary>
    [Fact]
    public async Task AHandlerHearsWhatAnOpeningDocumentAsksForAndThePolicyDecidesForThePlatform()
    {
        const string asks = "this.print(); app.alert('hello');";
        var (viewer, _, _, _, app) = await Shown(Order(openAction: asks), new ActionPolicyPatch());
        await using var _v = viewer;
        Assert.Equal(ByTheDocument, app.Sorted);

        foreach (var (policy, shown) in new (ActionPolicyPatch, string[])[]
        {
            (new ActionPolicyPatch(), []),
            (new ActionPolicyPatch { Alert = new() { Lifecycle = ActionPolicyDecision.Allow } }, ["hello"]),
        })
        {
            await using var other = await PdfViewer.CreateAsync(Options(policy));
            var alerter = new RecordingAlertPresenter();
            other.SetPlatform(alerter);
            var document = await other.OpenAsync(Order(openAction: asks));
            using var actions = await other.GetActionsAsync(document);
            using var timeout = new CancellationTokenSource(TimeSpan.FromSeconds(20));
            var events = actions.ObserveEvents(timeout.Token);
            // With no handler, the opening starts when the Stage shows the first page.
            using var stage = await other.GetStageAsync(document);
            await stage.SetViewportSizeAsync(new PdfSize(300, 300));
            await foreach (var e in events)
            {
                if (e is ActionsEvent.OpenSequenceCompleted) break;
            }
            await actions.ExecuteAsync(ActionsTests.ScriptTree("app.alert('last')"), ActionsTests.User);
            await Until(() => alerter.Shown.Any(a => a.Message == "last"));
            Assert.Equal([.. shown, "last"], alerter.Shown.Select(a => a.Message));
        }
    }

    /// <summary>
    /// The guide's rule for a PDF that prints itself: print for a request with
    /// no context, and for every script but a hover one. The action needs the
    /// policy's word, the script doesn't.
    /// </summary>
    [Fact]
    public async Task APdfThatPrintsItselfAsksBeforeItsPageShows()
    {
        foreach (var (openAction, rule, prints) in new[]
        {
            ("/S /Named /N /Print", ActionPolicyDecision.Allow, 1),
            ("/S /Named /N /Print", ActionPolicyDecision.Block, 0),
            ("/S /JavaScript /JS (this.print\\(\\);)", ActionPolicyDecision.Block, 1),
        })
        {
            var pdf = Encoding.Latin1.GetString(Order(openAction: "placeholder")).Replace("/S /JavaScript /JS (placeholder)", openAction);
            var (viewer, _, _, _, app) = await Shown(Encoding.Latin1.GetBytes(pdf), new ActionPolicyPatch { Print = new() { Lifecycle = rule } });
            await using var _v = viewer;
            Assert.Equal(prints, app.Sorted.Count(t => t.What == "print" && t.Origin is not ActionOrigin.Hover));
        }
    }

    /// <summary>The document's own Print action is already allowed, and comes with no context.</summary>
    [Fact]
    public async Task ThePrintActionItselfComesWithNoContext()
    {
        var (viewer, _, actions, _, app) = await Shown(Order(), new ActionPolicyPatch());
        await using var _v = viewer;
        var print = PdfActionTree.FromJson(
            """{"root":{"type":"named","subtype":"Named","name":"Print","next":[]},"incomplete":false,"warningFlags":0,"warnings":[]}""");
        Assert.Equal(ActionNodeStatus.Executed, (await actions.ExecuteAsync(print, ActionsTests.User)).Nodes[0].Status);
        await actions.ExecuteAsync(ActionsTests.ScriptTree("this.print()"), ActionsTests.User);
        Assert.Equal([("print", null, null), ("print", ActionOrigin.User, ScriptPhase.User)], app.Sorted);
    }

    [Fact]
    public async Task AlertRowsAreReadAndChanged()
    {
        var (viewer, _, actions, _, app) = await Shown(Order(), new ActionPolicyPatch());
        await using var _v = viewer;
        var alert = (await actions.GetPolicyAsync()).Alert;
        Assert.Equal(new ActionPolicyRow(ActionPolicyDecision.Allow, ActionPolicyDecision.Allow, ActionPolicyDecision.Report), alert);
        await actions.UpdatePolicyAsync(new ActionPolicyPatch { Alert = new() { User = ActionPolicyDecision.Block } });
        Assert.Equal(alert with { User = ActionPolicyDecision.Block }, (await actions.GetPolicyAsync()).Alert);
        // For the platform, which this handler leaves its messages to.
        var alerter = new RecordingAlertPresenter();
        viewer.SetPlatform(alerter);
        await actions.SetUiHandlerAsync(null);
        await actions.ExecuteAsync(ActionsTests.ScriptTree("app.alert('blocked')"), ActionsTests.User);
        await actions.UpdatePolicyAsync(new ActionPolicyPatch { Alert = new() { User = ActionPolicyDecision.Allow } });
        await actions.ExecuteAsync(ActionsTests.ScriptTree("app.alert('shown')"), ActionsTests.User);
        await Until(() => alerter.Shown.Count > 0);
        Assert.Equal(["shown"], alerter.Shown.Select(a => a.Message));
        Assert.Empty(app.Messages);
    }

    /// <summary>The port of <c>prelude.test.ts:131</c>, over a document's own fields.</summary>
    [Fact]
    public async Task AFieldsPageIsANumberOrOnePerWidget()
    {
        var (viewer, _, actions, _, app) = await Shown(Order(), new ActionPolicyPatch());
        await using var _v = viewer;
        await actions.ExecuteAsync(ActionsTests.ScriptTree(
            "var doc = this; var page = function (name) { return JSON.stringify(doc.getField(name).page); };"
            + "app.alert([page('quantity'), page('total'), page('nowhere')].join(' '));"), ActionsTests.User);
        Assert.Equal(["0 [0,1] -1"], app.Messages);
    }

    /// <summary>The port of <c>annots.test.ts:118</c>, over a document's own annotations.</summary>
    [Fact]
    public async Task AnnotationsAreAskedForInOrderOrWithOneObject()
    {
        var (viewer, document, actions, _, app) = await Shown(Order(), new ActionPolicyPatch());
        await using var _v = viewer;
        var pages = await viewer.GetPagesAsync(document);
        using var annotations = await viewer.GetAnnotationAsync(document);
        var names = new List<string>();
        foreach (var (page, name) in pages.Zip(["here", "there"]))
        {
            await annotations.CreateAsync($$"""{"subtype": "square", "nm": "{{name}}", "box": {"x": 72, "y": 72, "width": 100, "height": 50} }""", page.Page);
            names.Add(name);
        }
        var there = names[1];
        // A script reads the annotations of its own page and of the page that shows, its own first.
        var onTheSecondPage = ActionsTests.User with { Source = new ActionSource.Page(pages[1].Page) };
        await actions.ExecuteAsync(ActionsTests.ScriptTree(
            "var names = function (annots) { return (annots || []).filter(function (a) { return a.type === 'Square'; }).map(function (a) { return a.name; }).join(); };"
            + "var name = function (annot) { return annot ? annot.name : 'none'; };"
            + $"app.alert([names(this.getAnnots(1)), names(this.getAnnots({{nPage: 1}})), names(this.getAnnots()), names(this.getAnnots([0, 1])), name(this.getAnnot(1, '{there}')),"
            + $"name(this.getAnnot({{nPage: 1, cName: '{there}'}})), name(this.getAnnot(0, '{there}')), name(this.getAnnot(undefined, '{there}')), name(this.getAnnot([0, 1], '{there}'))].join('|'));"), onTheSecondPage);
        Assert.Equal([$"{there}|{there}|{there},{names[0]}||{there}|{there}|none|none|none"], app.Messages);
    }

    /// <summary>A submit goes to whoever listens for submits, and is refused with nobody there.</summary>
    [Fact]
    public async Task ASubmitGoesToWhoListensForSubmits()
    {
        var (viewer, document, actions, form, _) = await Shown(Order(), new ActionPolicyPatch());
        await using var _v = viewer;
        Assert.Equal(ActionNodeStatus.Blocked, (await actions.ExecuteAsync(ActionsTests.SubmitTree(), ActionsTests.User)).Nodes[0].Status);
        using var stop = new CancellationTokenSource(TimeSpan.FromSeconds(20));
        var submits = form.ObserveSubmits(stop.Token);
        Assert.Equal(ActionNodeStatus.Executed, (await actions.ExecuteAsync(ActionsTests.SubmitTree(), ActionsTests.User)).Nodes[0].Status);
        await viewer.CloseAsync(document);
        var sent = new List<FormSubmission>();
        await foreach (var submission in submits) sent.Add(submission);
        var only = Assert.Single(sent);
        Assert.Equal(("https://home.test/submit", "post", "html"), (only.Url, only.Method, only.Format));
        Assert.Contains(new FormSubmissionEntry("quantity", new FormSubmissionValue.Text("1")), only.Entries);
    }
}
