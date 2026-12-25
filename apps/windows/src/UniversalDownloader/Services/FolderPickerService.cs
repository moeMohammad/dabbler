using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;
using Windows.Storage.Pickers;
using WinRT.Interop;

namespace UniversalDownloader.Services;

/// <summary>
/// WinRT <see cref="FolderPicker"/> and <see cref="FileOpenPicker"/> initialized with the
/// main window's HWND via <see cref="InitializeWithWindow"/> (required for unpackaged WinUI 3 apps).
/// </summary>
public sealed class FolderPickerService : IFilePickerService
{
    private readonly IntPtr _hwnd;

    public FolderPickerService(IntPtr hwnd)
    {
        _hwnd = hwnd;
    }

    public async Task<string?> PickFolderAsync(string? suggestedStartPath = null)
    {
        var picker = new FolderPicker
        {
            SuggestedStartLocation = PickerLocationId.Downloads,
            ViewMode = PickerViewMode.List,
        };
        picker.FileTypeFilter.Add("*");
        InitializeWithWindow.Initialize(picker, _hwnd);

        try
        {
            var folder = await picker.PickSingleFolderAsync();
            return folder?.Path;
        }
        catch (Exception ex)
        {
            throw PickerFailed(ex);
        }
    }

    public async Task<string?> PickCookieFileAsync()
    {
        var picker = new FileOpenPicker
        {
            SuggestedStartLocation = PickerLocationId.Downloads,
            ViewMode = PickerViewMode.List,
            CommitButtonText = "Select cookies.txt",
        };
        picker.FileTypeFilter.Add(".txt");
        InitializeWithWindow.Initialize(picker, _hwnd);

        try
        {
            var file = await picker.PickSingleFileAsync();
            return file?.Path;
        }
        catch (Exception ex)
        {
            throw PickerFailed(ex);
        }
    }

    // The WinRT pickers fail with E_FAIL in an elevated process.
    private static DownloaderException PickerFailed(Exception ex) =>
        new(
            DownloaderErrorKind.Internal,
            "Windows couldn't open the picker. If Dabbler is running as administrator, start it normally and try again.",
            ex);
}
