using Microsoft.Extensions.Logging;

namespace EmbedPDF;

/// <summary>
/// The app's logger with its own failures dropped. The viewer logs on the
/// kernel's thread, where a throw ends the viewer, and before it answers a
/// save or a pick, where one leaves the document waiting for good. Every
/// adapter gets this one from the viewer.
/// </summary>
internal sealed class GuardedLogger(ILogger app) : ILogger
{
    public IDisposable? BeginScope<TState>(TState state) where TState : notnull
    {
        try
        {
            return app.BeginScope(state);
        }
        catch (Exception)
        {
            return null;
        }
    }

    public bool IsEnabled(LogLevel logLevel)
    {
        try
        {
            return app.IsEnabled(logLevel);
        }
        catch (Exception)
        {
            return false;
        }
    }

    public void Log<TState>(LogLevel logLevel, EventId eventId, TState state, Exception? exception, Func<TState, Exception?, string> formatter)
    {
        try
        {
            app.Log(logLevel, eventId, state, exception, formatter);
        }
        catch (Exception)
        {
            // Nobody to tell: this was the way to tell somebody.
        }
    }
}
