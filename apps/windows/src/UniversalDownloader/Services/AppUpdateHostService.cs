using System.ComponentModel;
using System.Diagnostics;
using Microsoft.UI.Xaml;
using UniversalDownloader.Core.Abstractions;
using Windows.System;

namespace UniversalDownloader.Services;

/// <summary>
/// WinUI host actions for the app self-update flow (<c>docs/specs/APP_UPDATES.md</c> §5):
/// opens release pages with <see cref="Launcher"/> and, after <c>install_app_update</c> succeeds,
/// shuts down the Rust core and calls <see cref="Application.Exit"/>. The detached Inno Setup
/// installer (<c>/update=1</c>) then upgrades in place and relaunches Dabbler itself.
/// </summary>
internal sealed class AppUpdateHostService : IAppUpdateHost
{
    private readonly Action _shutdownCore;

    public AppUpdateHostService(Action shutdownCore)
    {
        _shutdownCore = shutdownCore;
    }

    public void OpenUrl(string url)
    {
        if (!Uri.TryCreate(url, UriKind.Absolute, out var uri) ||
            (uri.Scheme != Uri.UriSchemeHttps && uri.Scheme != Uri.UriSchemeHttp))
        {
            return;
        }

        _ = Launcher.LaunchUriAsync(uri);
    }

    public void ExitForUpdate(string? relaunchPath)
    {
        // Windows: relaunchPath is always null because the installer relaunches Dabbler.
        // Kept for contract parity with macOS/Linux (explicit argv, no shell).
        if (!string.IsNullOrWhiteSpace(relaunchPath) && File.Exists(relaunchPath))
        {
            try
            {
                Process.Start(new ProcessStartInfo
                {
                    FileName = relaunchPath,
                    UseShellExecute = false,
                })?.Dispose();
            }
            catch (Win32Exception)
            {
                // Relaunch is best-effort; still quit so the update can complete.
            }
        }

        _shutdownCore();
        Application.Current.Exit();
    }
}
