using UniversalDownloader.Core.Abstractions;
using Windows.ApplicationModel.DataTransfer;

namespace UniversalDownloader.Services;

/// <summary>
/// WinRT <see cref="Clipboard"/> wrapper for Paste URL, Copy URL, and Copy Activity Log.
/// </summary>
public sealed class ClipboardService : IClipboardService
{
    public async Task<string?> GetTextAsync()
    {
        try
        {
            var content = Clipboard.GetContent();
            if (content.Contains(StandardDataFormats.Text))
            {
                return await content.GetTextAsync();
            }
        }
        catch
        {
            // Clipboard may be transiently locked by another process.
        }

        return null;
    }

    public void SetText(string text)
    {
        try
        {
            var dataPackage = new DataPackage();
            dataPackage.SetText(text);
            Clipboard.SetContent(dataPackage);
            Clipboard.Flush();
        }
        catch
        {
            // Clipboard write is best-effort.
        }
    }
}
