using Microsoft.UI.Dispatching;
using CoreModels = UniversalDownloader.Core.Models;
using UniversalDownloader.Native;

namespace UniversalDownloader.Services;

/// <summary>
/// Implements the UniFFI <see cref="DownloaderEventListener"/> callback interface and marshals
/// incoming background-thread Rust events onto the WinUI 3 <see cref="DispatcherQueue"/>
/// asynchronously so Rust worker threads never block on UI updates.
/// </summary>
internal sealed class CoreEventBridge : DownloaderEventListener
{
    private readonly DispatcherQueue _dispatcher;
    private Action<CoreModels.DownloaderEvent>? _handler;

    public CoreEventBridge(DispatcherQueue dispatcher)
    {
        _dispatcher = dispatcher;
    }

    public void AttachHandler(Action<CoreModels.DownloaderEvent> handler)
    {
        _handler = handler;
    }

    public void OnEvent(DownloaderEvent @event)
    {
        var handler = _handler;
        if (handler is null)
        {
            return;
        }

        var coreEvent = UniFfiClientAdapter.ToCore(@event);
        _dispatcher.TryEnqueue(() => handler(coreEvent));
    }
}
