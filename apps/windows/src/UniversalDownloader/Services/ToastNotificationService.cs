using Microsoft.Windows.AppNotifications;
using Microsoft.Windows.AppNotifications.Builder;
using UniversalDownloader.Core.Abstractions;

namespace UniversalDownloader.Services;

/// <summary>
/// Sends native Windows toast notifications on download completion and failure
/// using the Windows App SDK <see cref="AppNotificationManager"/>.
/// </summary>
public sealed class ToastNotificationService : INotificationService
{
    public void NotifyDownloadCompleted(string title, string? primaryOutputFile, string outputDir)
    {
        try
        {
            var subtitle = !string.IsNullOrWhiteSpace(primaryOutputFile)
                ? $"Saved {Path.GetFileName(primaryOutputFile)}"
                : $"Saved to {outputDir}";

            var notification = new AppNotificationBuilder()
                .AddText("Download Complete")
                .AddText(title)
                .AddText(subtitle)
                .BuildNotification();

            AppNotificationManager.Default.Show(notification);
        }
        catch
        {
            // Notifications are best-effort; never interrupt download flow.
        }
    }

    public void NotifyDownloadFailed(string title, string errorSummary)
    {
        try
        {
            var notification = new AppNotificationBuilder()
                .AddText("Download Failed")
                .AddText(title)
                .AddText(errorSummary)
                .BuildNotification();

            AppNotificationManager.Default.Show(notification);
        }
        catch
        {
            // Notifications are best-effort.
        }
    }
}
