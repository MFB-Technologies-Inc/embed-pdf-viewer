using System.Text.Json.Nodes;
using Xunit;

namespace EmbedPDF.Viewer.Tests;

public sealed class InkToolBehaviorTests
{
    static JsonObject Entry(InkToolBehavior behavior, bool already = false) =>
        (JsonObject)JsonNode.Parse(behavior.RegistrationJson(ToolId.InkHighlight, already))!;

    [Fact]
    public void ZeroWindowAndNoStraighteningWriteZeroAndNull()
    {
        var entry = Entry(new(TimeSpan.Zero, false));
        Assert.Equal("ink-highlight", (string?)entry["id"]);
        var ink = (JsonObject)entry["ink"]!;
        Assert.Equal(0.0, (double)ink["groupStrokesMs"]!);
        Assert.True(ink.ContainsKey("straighten"));
        Assert.Null(ink["straighten"]);
    }

    [Fact]
    public void StraighteningOnWritesTheDefaultOptionsUnlessAlreadyOn()
    {
        var on = (JsonObject)((JsonObject)Entry(new(TimeSpan.FromMilliseconds(800), true))["ink"]!)["straighten"]!;
        Assert.Equal(0.15, (double)on["deviationThreshold"]!);
        Assert.Equal(15, (int)on["axisSnapDegrees"]!);
        Assert.False(((JsonObject)Entry(new(TimeSpan.FromMilliseconds(800), true), already: true)["ink"]!).ContainsKey("straighten"));
    }

    [Fact]
    public void ReadsTheEnginesInkObject()
    {
        Assert.Equal(
            new InkToolBehavior(TimeSpan.FromMilliseconds(800), true),
            InkToolBehavior.FromJson("""{"groupStrokesMs":800,"straighten":{"deviationThreshold":0.15,"axisSnapDegrees":15}}"""));
        Assert.Equal(new InkToolBehavior(TimeSpan.Zero, false), InkToolBehavior.FromJson("""{"groupStrokesMs":0,"straighten":null}"""));
    }

    [Fact]
    public void ANegativeWindowIsInvalidInput()
    {
        var e = Assert.Throws<PdfException>(() => new InkToolBehavior(TimeSpan.FromMilliseconds(-1), false).RegistrationJson(ToolId.Ink, false));
        Assert.Equal(PdfErrorCode.InvalidInput, e.Code);
    }
}
