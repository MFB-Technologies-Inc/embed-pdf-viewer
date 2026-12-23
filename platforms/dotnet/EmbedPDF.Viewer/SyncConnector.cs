using System.Collections.Concurrent;
using Microsoft.Extensions.Logging;
using GF = uniffi.epdf_ffi;
using GH = uniffi.epdf_viewer_host;

namespace EmbedPDF;

/// <summary>
/// The annotation sync every document keeps unless its
/// <see cref="OpenDocumentOptions.Sync"/> says otherwise, and the connector
/// that connects each one to the app's transport.
/// </summary>
/// <param name="Order">Who orders the records of each document.</param>
public sealed record ViewerSyncOptions(SyncOrder Order)
{
    /// <summary>
    /// Connects each document opened without an <see cref="OpenDocumentOptions.Sync"/>
    /// of its own. A document whose open names one, this <see cref="Order"/>
    /// included, is not connected.
    /// <see langword="null"/> keeps the order alone, and the app calls
    /// <see cref="DocumentSync"/> itself.
    /// </summary>
    public ISyncConnector? Connector { get; init; }
}

/// <summary>
/// Connects one open document's annotation sync to the app's transport: a
/// room to join, a socket to open.
/// </summary>
/// <remarks>
/// <para>
/// <see cref="ConnectAsync"/> runs on the thread pool before the viewer
/// creates the document's plugins, so before any write; the document stays
/// loading until its task ends, so wait only for the initial setup. A task
/// that fails fails the open with <see cref="PdfErrorCode.OperationFailed"/>.
/// </para>
/// <para>
/// In client order, send changes from <see cref="DocumentSync.Client.OnChangeAsync"/>:
/// the close waits for each send that hasn't finished, up to its deadline,
/// before the connection's token fires, so the transport can close then.
/// <see cref="DocumentSync.Client.ObserveChangesAsync"/> and
/// <see cref="DocumentSync.Server.ObservePendingAsync"/> are not waited for: keep
/// the transport open until the connection is disposed for what they send. In
/// server order the close doesn't wait for submissions; those not answered
/// stay pending.
/// </para>
/// </remarks>
public interface ISyncConnector
{
    /// <summary>
    /// Connects <paramref name="documentId"/>. Get its sync with
    /// <see cref="PdfViewer.GetClientSync(string)"/> or
    /// <see cref="PdfViewer.GetServerSync(string)"/>. <paramref name="connectionEnded"/>
    /// fires when setup fails or is cancelled, and on close once the last edits
    /// have reached the document's observers and every
    /// <see cref="DocumentSync.Client.OnChangeAsync"/> send has finished (or the
    /// close deadline passed). The connection returned is disposed once, after
    /// that, when the document closes or its open is rolled back; the close
    /// waits for it up to its deadline (10 seconds for the whole close), and a
    /// failure is reported. <see langword="null"/> has nothing to end.
    /// </summary>
    Task<IAsyncDisposable?> ConnectAsync(string documentId, CancellationToken connectionEnded);
}

/// <summary>
/// Adapts an <see cref="ISyncConnector"/> to the kernel's callback interface.
/// The kernel calls it on its own thread: each call starts on the thread pool
/// and answers its completion exactly once.
/// </summary>
internal sealed class SyncConnectorAdapter(ISyncConnector connector, KernelMark mark, ILogger logger) : GH.SyncConnector
{
    // A document id has one connection at a time: the kernel ends one before
    // the same id connects again.
    readonly ConcurrentDictionary<string, IAsyncDisposable?> connections = new();

    public void Connect(string documentId, GH.SyncConnectCompletion completion, GH.SyncConnectSignal signal) => KernelCallback.RunOrFail(mark, () =>
    {
        var ended = new CancellationTokenSource();
        signal.OnAbort(new Aborted(ended, mark));
        signal.Dispose();
        _ = Task.Run(async () =>
        {
            GF.HostFailure? failure = null;
            try
            {
                var connecting = connector.ConnectAsync(documentId, ended.Token) ?? throw new InvalidOperationException("The sync connector returned no task.");
                connections[documentId] = await connecting.ConfigureAwait(false);
            }
            catch (Exception error)
            {
                logger.LogDebug(error, "A sync connection failed.");
                failure = FetcherAdapter.Failure(error, cancelled: false);
            }
            Settle(completion, failure);
        });
    });

    public void End(string documentId, GH.SyncConnectCompletion completion) => KernelCallback.RunOrFail(mark, () =>
    {
        connections.TryRemove(documentId, out var connection);
        _ = Task.Run(async () =>
        {
            GF.HostFailure? failure = null;
            try
            {
                if (connection is not null) await connection.DisposeAsync().ConfigureAwait(false);
            }
            catch (Exception error)
            {
                logger.LogDebug(error, "A sync connection failed to end.");
                failure = FetcherAdapter.Failure(error, cancelled: false);
            }
            Settle(completion, failure);
        });
    });

    static void Settle(GH.SyncConnectCompletion completion, GF.HostFailure? failure)
    {
        try
        {
            if (failure is null) completion.Finish();
            else completion.FailWith(failure);
        }
        catch (Exception)
        {
            // The viewer shut down first; nobody waits for this answer.
        }
        finally
        {
            completion.Dispose();
        }
    }

    /// <summary>Fires the connection's token. App code registered on it runs here, marked.</summary>
    sealed class Aborted(CancellationTokenSource ended, KernelMark mark) : GH.SyncConnectAbortListener
    {
        // Not disposed: the app may still hold the token, and a source with no
        // timer holds nothing the collector can't take.
        public void OnAbort() => KernelCallback.RunOrFail(mark, ended.Cancel);
    }
}
