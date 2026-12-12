using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.Abstractions;

/// <summary>
/// UI-framework-agnostic contract mirroring <c>DownloaderClient</c> from
/// <c>docs/specs/FFI_CONTRACT.md</c>. Implemented in the WinUI app by adapting
/// the generated <c>UniversalDownloader.Native.DownloaderClient</c>.
/// </summary>
public interface IDownloaderClient : IDisposable
{
    /// <summary>
    /// Raised on the UI thread when <c>downloader-core</c> emits an event.
    /// </summary>
    event Action<DownloaderEvent>? EventReceived;

    // Validation & Discovery
    DownloadTarget? DetectTarget(string url);
    IReadOnlyList<BrowserInfo> SupportedBrowsers();

    // Settings
    AppSettingsDto GetSettings();
    AppSettingsDto UpdateSettings(AppSettingsDto settings);
    string SetOutputDir(string outputDir);

    // Downloads & Queue
    JobSnapshot EnqueueDownload(DownloadRequestDto request);
    IReadOnlyList<JobSnapshot> ListJobs();
    JobSnapshot? GetJob(string jobId);
    void CancelJob(string jobId);
    JobSnapshot RetryJob(string jobId);
    void RemoveJob(string jobId);
    void ClearFinishedJobs();

    // History
    IReadOnlyList<HistoryEntryDto> ListHistory(uint limit);
    void DeleteHistoryEntry(string id);
    void ClearHistory();

    // Sidecars / Tools
    SidecarStatusDto GetSidecarStatus();
    void RefreshSidecars();
    void TriggerYtDlpUpdate();

    // Lifecycle
    void Shutdown();
}
