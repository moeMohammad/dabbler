using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.Abstractions;

/// <summary>
/// Native OS folder and file pickers (WinRT FolderPicker / FileOpenPicker initialized with HWND).
/// </summary>
public interface IFilePickerService
{
    Task<string?> PickFolderAsync(string? suggestedStartPath = null);
    Task<string?> PickCookieFileAsync();
}

/// <summary>
/// Native Windows File Explorer reveal service (prefers <c>SHOpenFolderAndSelectItems</c>).
/// </summary>
public interface IExplorerService
{
    void RevealFileOrFolder(string? filePath, string fallbackDirectory);
}

/// <summary>
/// Native Windows taskbar progress indicator (COM <c>ITaskbarList3</c>).
/// </summary>
public interface ITaskbarProgressService
{
    void SetProgressState(TaskbarProgressState state);
    void SetProgressValue(ulong completed, ulong total);
}

/// <summary>
/// Native Windows toast notifications (<c>AppNotificationManager</c>).
/// </summary>
public interface INotificationService
{
    void NotifyDownloadCompleted(string title, string? primaryOutputFile, string outputDir);
    void NotifyDownloadFailed(string title, string errorSummary);
}

/// <summary>
/// Clipboard text access for Paste button, Copy URL, and Copy Log actions.
/// </summary>
public interface IClipboardService
{
    Task<string?> GetTextAsync();
    void SetText(string text);
}

/// <summary>
/// Applies the chosen theme preference onto the WinUI root element and titlebar caption buttons.
/// </summary>
public interface IThemeService
{
    void ApplyTheme(ThemePreference preference);
}
