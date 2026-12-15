using System.Threading.Channels;
using Microsoft.Extensions.Logging;
using GF = uniffi.epdf_ffi;

namespace EmbedPDF;

/// <summary>
/// The kernel side of one plugin event stream. Each plugin subclasses it once
/// to implement its generated listener, forwarding <c>OnEvent</c> to
/// <see cref="Deliver"/> and <c>OnEnd</c> to <see cref="Finish"/>.
/// </summary>
/// <remarks>
/// The kernel calls it on its own thread. <see cref="Deliver"/> never blocks:
/// the stream is unbounded, as Swift's <c>AsyncStream</c> is, so a reader
/// that stops reading holds every later event in memory.
/// </remarks>
internal abstract class EventRelay<TFfi, TPublic>(Func<TFfi, TPublic> map)
{
    readonly Lock gate = new();
    ChannelWriter<TPublic>? writer;
    Action? end;
    ILogger? logger;
    GF.ISubscription? native;
    bool stopped;

    internal void Bind(ChannelWriter<TPublic> writer, Action end, ILogger logger)
    {
        this.writer = writer;
        this.end = end;
        this.logger = logger;
    }

    /// <summary>Maps and offers one event. A mapping that throws drops the event and logs it.</summary>
    protected void Deliver(TFfi @event)
    {
        TPublic mapped;
        try
        {
            mapped = map(@event);
        }
        catch (Exception error)
        {
            logger?.LogWarning(error, "Dropped a plugin event that did not map.");
            return;
        }
        writer?.TryWrite(mapped);
    }

    /// <summary>The kernel ended the subscription: the document closed or the viewer shut down.</summary>
    protected void Finish() => end?.Invoke();

    internal void Attach(GF.ISubscription subscription)
    {
        lock (gate)
        {
            if (!stopped)
            {
                native = subscription;
                return;
            }
        }
        Cancel(subscription);
    }

    /// <summary>Cancels the kernel subscription once, whichever side ended first.</summary>
    internal void Stop()
    {
        GF.ISubscription? attached;
        lock (gate)
        {
            stopped = true;
            attached = native;
            native = null;
        }
        if (attached is not null) Cancel(attached);
    }

    internal int CancelCountForTests;

    void Cancel(GF.ISubscription subscription)
    {
        Interlocked.Increment(ref CancelCountForTests);
        try
        {
            subscription.Cancel();
        }
        catch (Exception error) when (error is ObjectDisposedException or GF.ViewerException)
        {
            // The viewer shut down first.
        }
        (subscription as IDisposable)?.Dispose();
    }
}

/// <summary>
/// The viewer's live plugin streams. A stream's end callback captures this,
/// never the viewer: the kernel's callback table holds each relay until the
/// kernel ends it, and a path from there to the viewer would keep an
/// abandoned viewer from ever being finalized.
/// </summary>
internal sealed class StreamRegistry
{
    readonly Lock gate = new();
    readonly Dictionary<object, Action> ends = [];
    bool closed;

    /// <summary>Records a live stream; <see langword="false"/> once <see cref="Close"/> has run.</summary>
    internal bool TryAdd(object key, Action end)
    {
        lock (gate)
        {
            if (closed) return false;
            ends[key] = end;
            return true;
        }
    }

    internal void Remove(object key)
    {
        lock (gate) ends.Remove(key);
    }

    /// <summary>Ends every live stream; later <see cref="TryAdd"/> calls fail.</summary>
    internal void Close()
    {
        Action[] pending;
        lock (gate)
        {
            closed = true;
            pending = [.. ends.Values];
            ends.Clear();
        }
        foreach (var end in pending) end();
    }

    internal int Count
    {
        get { lock (gate) return ends.Count; }
    }
}

public sealed partial class PdfViewer
{
    readonly StreamRegistry streams = new();

    /// <summary>
    /// A plugin event stream, subscribed before this returns. It ends when the
    /// kernel ends it (<c>OnEnd</c>), when <paramref name="cancellationToken"/>
    /// fires, when the enumerator is disposed, or when the viewer is disposed;
    /// a stream opened after disposal ends at once. Nothing it keeps refers to
    /// the viewer, so a live stream never keeps an abandoned viewer alive.
    /// </summary>
    internal IAsyncEnumerable<TPublic> Stream<TFfi, TPublic>(
        EventRelay<TFfi, TPublic> relay, Func<EventRelay<TFfi, TPublic>, GF.ISubscription> subscribe, CancellationToken cancellationToken)
    {
        var key = new object();
        var registry = streams;
        var hub = new BroadcastHub<TPublic>(null);
        var subscription = hub.Subscribe(cancellationToken, () =>
        {
            registry.Remove(key);
            relay.Stop();
        });
        relay.Bind(subscription.Writer, subscription.End, logger);
        bool live;
        lock (gate) live = !closed;
        if (!live || subscription.HasEnded || !registry.TryAdd(key, subscription.End))
        {
            subscription.End();
            return subscription;
        }
        try
        {
            relay.Attach(subscribe(relay));
        }
        catch (Exception error)
        {
            logger.LogDebug(error, "A plugin subscription failed; its stream ends at once.");
            subscription.End();
        }
        return subscription;
    }

    /// <summary>
    /// <see cref="Stream"/> for a subscription the kernel answers
    /// asynchronously, such as <c>doc.sync</c>'s: the relay is bound before
    /// <paramref name="subscribe"/> runs, so nothing it sends is lost, and a
    /// refused subscription throws (as <see cref="PdfException"/>) instead of
    /// ending the stream.
    /// </summary>
    internal async Task<IAsyncEnumerable<TPublic>> StreamAsync<TFfi, TPublic>(
        EventRelay<TFfi, TPublic> relay, Func<Task<GF.ISubscription>> subscribe, CancellationToken cancellationToken)
    {
        var key = new object();
        var registry = streams;
        var hub = new BroadcastHub<TPublic>(null);
        var subscription = hub.Subscribe(cancellationToken, () =>
        {
            registry.Remove(key);
            relay.Stop();
        });
        relay.Bind(subscription.Writer, subscription.End, logger);
        bool live;
        lock (gate) live = !closed;
        if (!live || subscription.HasEnded || !registry.TryAdd(key, subscription.End))
        {
            subscription.End();
            return subscription;
        }
        try
        {
            relay.Attach(await subscribe().ConfigureAwait(false));
        }
        catch
        {
            subscription.End();
            throw;
        }
        return subscription;
    }

    /// <summary>Ends every plugin stream; disposal calls it.</summary>
    void EndStreams() => streams.Close();

    internal int StreamCountForTests => streams.Count;

    /// <summary>Runs a capability call that takes no cancel token.</summary>
    internal Task<T> Run<T>(Func<Task<T>> call, CancellationToken cancellationToken) => CallAsync(_ => call(), cancellationToken);

    internal Task Run(Func<Task> call, CancellationToken cancellationToken) => CallAsync(_ => call(), cancellationToken);

    /// <summary>Runs a capability call whose engine call takes a cancel token.</summary>
    internal Task<T> RunCancellable<T>(Func<GF.CancelToken, Task<T>> call, CancellationToken cancellationToken) =>
        CallCancellableAsync((_, token) => call(token), cancellationToken);

    internal Task RunCancellable(Func<GF.CancelToken, Task> call, CancellationToken cancellationToken) =>
        CallCancellableAsync(async (_, token) => { await call(token).ConfigureAwait(false); return true; }, cancellationToken);
}
