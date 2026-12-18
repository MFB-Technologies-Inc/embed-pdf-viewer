using System.Globalization;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace EmbedPDF;

/// <summary>
/// How an ink tool joins strokes and whether it straightens them. Read it with
/// <see cref="AnnotationToolsCapability.GetInkBehaviorAsync"/> and change it with
/// <see cref="AnnotationToolsCapability.SetInkBehaviorAsync"/>.
/// Out of the box <see cref="ToolId.Ink"/> joins strokes drawn within 800 ms into one
/// annotation and doesn't straighten, and <see cref="ToolId.InkHighlight"/> does the
/// same and straightens a nearly straight stroke.
/// </summary>
/// <param name="JoinWindow">
/// How long a finished stroke waits for the next one to join it. While it waits the
/// drawing isn't committed. <see cref="TimeSpan.Zero"/> makes each stroke its own
/// annotation, committed when the stroke ends.
/// </param>
/// <param name="Straightens">
/// Whether a nearly straight stroke becomes a straight line. The stroke's deviation
/// from a line must stay under 15% of its length, and a line within 15 degrees of
/// horizontal or vertical snaps to it.
/// </param>
public readonly record struct InkToolBehavior(TimeSpan JoinWindow, bool Straightens)
{
    internal static InkToolBehavior? FromJson(string json)
    {
        if (JsonNode.Parse(json) is not JsonObject ink) return null;
        var ms = ink["groupStrokesMs"] is JsonValue v && v.TryGetValue<double>(out var d) ? d : 0.0;
        return new(TimeSpan.FromMilliseconds(ms), ink["straighten"] is JsonObject);
    }

    internal string RegistrationJson(ToolId tool, bool alreadyStraightens)
    {
        if (JoinWindow < TimeSpan.Zero)
            throw new PdfException("RangeError", PdfErrorCode.InvalidInput, $"the join window of {tool.Value} must be zero or more: {JoinWindow}");
        var ink = new JsonObject { ["groupStrokesMs"] = JoinWindow.TotalMilliseconds };
        if (!Straightens)
            ink["straighten"] = null;
        else if (!alreadyStraightens)
            ink["straighten"] = new JsonObject { ["deviationThreshold"] = 0.15, ["axisSnapDegrees"] = 15 };
        return new JsonObject { ["id"] = tool.Value, ["ink"] = ink }.ToJsonString(new JsonSerializerOptions());
    }
}
