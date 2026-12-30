namespace EmbedPDF;

/// <summary>
/// How many calls the viewer still has out, and how many of them wait for a
/// file the app is storing. Disposal waits for the others only. The platform's
/// adapter shares this instead of the viewer, which the native side would
/// otherwise keep from being collected.
/// </summary>
internal sealed class CallsInFlight
{
    readonly Lock gate = new();
    readonly TaskCompletionSource settled = new(TaskCreationOptions.RunContinuationsAsynchronously);
    readonly TaskCompletionSource drained = new(TaskCreationOptions.RunContinuationsAsynchronously);
    int calls;
    int saves;
    bool closing;

    /// <summary>Ends once closing, with no call out but those that wait for the app.</summary>
    internal Task Settled => settled.Task;

    /// <summary>Ends once closing, with no call out at all.</summary>
    internal Task Drained => drained.Task;

    internal void Enter() => Change(1, 0);
    internal void Exit() => Change(-1, 0);
    internal void AppHasFile() => Change(0, 1);
    internal void AppAnswered() => Change(0, -1);

    internal void Close()
    {
        lock (gate) closing = true;
        Change(0, 0);
    }

    void Change(int call, int save)
    {
        lock (gate)
        {
            calls += call;
            saves += save;
            if (!closing) return;
            if (calls <= saves) settled.TrySetResult();
            if (calls == 0) drained.TrySetResult();
        }
    }
}
