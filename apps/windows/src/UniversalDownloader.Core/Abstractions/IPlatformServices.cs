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
/// Host-side actions for the app self-update flow (<c>docs/specs/APP_UPDATES.md</c> §5):
/// opening the release page and quitting after <c>install_app_update</c> succeeds.
/// </summary>
public interface IAppUpdateHost
{
    /// <summary>Opens an http(s) release URL in the default browser.</summary>
    void OpenUrl(string url);

    /// <summary>
    /// Shuts down the Rust core and exits the application so the installer can replace it.
    /// Launches <paramref name="relaunchPath"/> first when it is not <c>null</c> (never on Windows).
    /// </summary>
    void ExitForUpdate(string? relaunchPath);
}

/// <summary>
/// Applies the chosen theme preference onto the WinUI root element and titlebar caption buttons.
/// </summary>
public interface IThemeService
{
    void ApplyTheme(ThemePreference preference);
}
