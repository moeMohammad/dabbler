using CoreAbstractions = UniversalDownloader.Core.Abstractions;
using CoreModels = UniversalDownloader.Core.Models;
using UniversalDownloader.Services;

namespace UniversalDownloader.Native;

/// <summary>
/// Adapts the UniFFI-generated <see cref="DownloaderClient"/> (from <c>Native/DownloaderCore.cs</c>,
/// produced by <c>scripts/gen-csharp-bindings.ps1</c> via <c>uniffi-bindgen-cs v0.12.1+v0.32.2</c>)
/// to the portable <see cref="IDownloaderClient"/> interface consumed by ViewModels.
/// </summary>
internal sealed class UniFfiClientAdapter : CoreAbstractions.IDownloaderClient
{
    private readonly DownloaderClient _nativeClient;
    private readonly CoreEventBridge _eventBridge;
    private bool _disposed;

    public event Action<CoreModels.DownloaderEvent>? EventReceived;

    public UniFfiClientAdapter(string? bundledBinDir, CoreEventBridge eventBridge)
    {
        _eventBridge = eventBridge;
        _eventBridge.AttachHandler(ev => EventReceived?.Invoke(ev));

        try
        {
            _nativeClient = new DownloaderClient(bundledBinDir, _eventBridge);
        }
        catch (FfiException ex)
        {
            throw MapException(ex);
        }
    }

    public CoreModels.DownloadTarget? DetectTarget(string url)
    {
        var result = _nativeClient.DetectTarget(url);
        return result.HasValue ? ToCore(result.Value) : null;
    }

    public IReadOnlyList<CoreModels.BrowserInfo> SupportedBrowsers() =>
        _nativeClient.SupportedBrowsers().Select(ToCore).ToList();

    public CoreModels.AppSettingsDto GetSettings() =>
        ToCore(_nativeClient.GetSettings());

    public CoreModels.AppSettingsDto UpdateSettings(CoreModels.AppSettingsDto settings) =>
        Execute(() => ToCore(_nativeClient.UpdateSettings(ToNative(settings))));

    public string SetOutputDir(string outputDir) =>
        Execute(() => _nativeClient.SetOutputDir(outputDir));

    public CoreModels.JobSnapshot EnqueueDownload(CoreModels.DownloadRequestDto request) =>
        Execute(() => ToCore(_nativeClient.EnqueueDownload(ToNative(request))));

    public IReadOnlyList<CoreModels.JobSnapshot> ListJobs() =>
        _nativeClient.ListJobs().Select(ToCore).ToList();

    public CoreModels.JobSnapshot? GetJob(string jobId)
    {
        var snapshot = _nativeClient.GetJob(jobId);
        return snapshot is null ? null : ToCore(snapshot);
    }

    public void CancelJob(string jobId) =>
        Execute(() => _nativeClient.CancelJob(jobId));

    public CoreModels.JobSnapshot RetryJob(string jobId) =>
        Execute(() => ToCore(_nativeClient.RetryJob(jobId)));

    public CoreModels.JobSnapshot RetryJobWithCookies(string jobId, CoreModels.CookieConfig cookies) =>
        Execute(() => ToCore(_nativeClient.RetryJobWithCookies(jobId, ToNative(cookies))));

    public void RemoveJob(string jobId) =>
        Execute(() => _nativeClient.RemoveJob(jobId));

    public void ClearFinishedJobs() =>
        _nativeClient.ClearFinishedJobs();

    public IReadOnlyList<CoreModels.HistoryEntryDto> ListHistory(uint limit) =>
        Execute(() => (IReadOnlyList<CoreModels.HistoryEntryDto>)_nativeClient.ListHistory(limit).Select(ToCore).ToList());

    public void DeleteHistoryEntry(string id) =>
        Execute(() => _nativeClient.DeleteHistoryEntry(id));

    public void ClearHistory() =>
        Execute(() => _nativeClient.ClearHistory());

    public CoreModels.SidecarStatusDto GetSidecarStatus() =>
        ToCore(_nativeClient.GetSidecarStatus());

    public void RefreshSidecars() =>
        _nativeClient.RefreshSidecars();

    public void TriggerYtDlpUpdate() =>
        Execute(() => _nativeClient.TriggerYtDlpUpdate());

    public string CurrentAppVersion() =>
        _nativeClient.CurrentAppVersion();

    public CoreModels.AppUpdateState GetAppUpdateState() =>
        ToCore(_nativeClient.GetAppUpdateState());

    public void StartAutomaticAppUpdateChecks() =>
        _nativeClient.StartAutomaticAppUpdateChecks();

    public void CheckForAppUpdate(bool userInitiated) =>
        _nativeClient.CheckForAppUpdate(userInitiated);

    public void DownloadAppUpdate() =>
        Execute(() => _nativeClient.DownloadAppUpdate());

    /// <summary>
    /// Blocking (see <c>docs/specs/APP_UPDATES.md</c> §4); callers run it on a worker thread.
    /// </summary>
    public CoreModels.AppUpdateInstallResult InstallAppUpdate() =>
        Execute(() => new CoreModels.AppUpdateInstallResult(_nativeClient.InstallAppUpdate().RelaunchPath));

    public void SkipAppUpdateVersion(string version) =>
        Execute(() => _nativeClient.SkipAppUpdateVersion(version));

    public void Shutdown()
    {
        if (_disposed)
        {
            return;
        }

        _nativeClient.Shutdown();
    }

    public void Dispose()
    {
        if (_disposed)
        {
            return;
        }

        _disposed = true;
        _nativeClient.Shutdown();
        _nativeClient.Dispose();
    }

    // -------------------------------------------------------------------------
    // Lossless Mappers: Core <-> UniFFI Native
    // -------------------------------------------------------------------------

    internal static CoreModels.DownloaderEvent ToCore(DownloaderEvent ev) =>
        ev switch
        {
            DownloaderEvent.JobUpdated u => new CoreModels.DownloaderEvent.JobUpdated(ToCore(u.Job)),
            DownloaderEvent.JobLogAppended l => new CoreModels.DownloaderEvent.JobLogAppended(l.JobId, l.Line),
            DownloaderEvent.FileCommitted f => new CoreModels.DownloaderEvent.FileCommitted(f.JobId, f.FinalPath),
            DownloaderEvent.QueueChanged q => new CoreModels.DownloaderEvent.QueueChanged(q.Jobs.Select(ToCore).ToList()),
            DownloaderEvent.SidecarStatusChanged s => new CoreModels.DownloaderEvent.SidecarStatusChanged(ToCore(s.Status)),
            DownloaderEvent.SettingsChanged st => new CoreModels.DownloaderEvent.SettingsChanged(ToCore(st.Settings)),
            DownloaderEvent.HistoryChanged => new CoreModels.DownloaderEvent.HistoryChanged(),
            DownloaderEvent.AppUpdateStateChanged a => new CoreModels.DownloaderEvent.AppUpdateStateChanged(ToCore(a.State)),
            _ => new CoreModels.DownloaderEvent.HistoryChanged(),
        };

    private static CoreModels.AppUpdateState ToCore(AppUpdateState state) =>
        state switch
        {
            AppUpdateState.Idle => new CoreModels.AppUpdateState.Idle(),
            AppUpdateState.Checking => new CoreModels.AppUpdateState.Checking(),
            AppUpdateState.UpToDate u => new CoreModels.AppUpdateState.UpToDate(u.CurrentVersion),
            AppUpdateState.Available a => new CoreModels.AppUpdateState.Available(ToCore(a.Info)),
            AppUpdateState.Downloading d => new CoreModels.AppUpdateState.Downloading(ToCore(d.Info), d.DownloadedBytes, d.TotalBytes),
            AppUpdateState.ReadyToInstall r => new CoreModels.AppUpdateState.ReadyToInstall(ToCore(r.Info)),
            AppUpdateState.Installing i => new CoreModels.AppUpdateState.Installing(ToCore(i.Info)),
            AppUpdateState.Failed f => new CoreModels.AppUpdateState.Failed(f.Message, f.Info is null ? null : ToCore(f.Info)),
            _ => new CoreModels.AppUpdateState.Idle(),
        };

    private static CoreModels.AppUpdateInfo ToCore(AppUpdateInfo info) =>
        new(
            CurrentVersion: info.CurrentVersion,
            LatestVersion: info.LatestVersion,
            ReleaseNotes: info.ReleaseNotes,
            ReleaseUrl: info.ReleaseUrl,
            PublishedAt: info.PublishedAt,
            AssetSize: info.AssetSize,
            CanAutoInstall: info.CanAutoInstall);

    private static CoreModels.DownloadTarget ToCore(DownloadTarget value) =>
        value switch
        {
            DownloadTarget.YouTube => CoreModels.DownloadTarget.YouTube,
            DownloadTarget.Instagram => CoreModels.DownloadTarget.Instagram,
            _ => CoreModels.DownloadTarget.YouTube,
        };

    private static DownloadTarget ToNative(CoreModels.DownloadTarget value) =>
        value switch
        {
            CoreModels.DownloadTarget.YouTube => DownloadTarget.YouTube,
            CoreModels.DownloadTarget.Instagram => DownloadTarget.Instagram,
            _ => DownloadTarget.YouTube,
        };

    private static CoreModels.YouTubeMode ToCore(YouTubeMode value) =>
        value switch
        {
            YouTubeMode.Video => CoreModels.YouTubeMode.Video,
            YouTubeMode.AudioMp3 => CoreModels.YouTubeMode.AudioMp3,
            _ => CoreModels.YouTubeMode.Video,
        };

    private static YouTubeMode ToNative(CoreModels.YouTubeMode value) =>
        value switch
        {
            CoreModels.YouTubeMode.Video => YouTubeMode.Video,
            CoreModels.YouTubeMode.AudioMp3 => YouTubeMode.AudioMp3,
            _ => YouTubeMode.Video,
        };

    private static CoreModels.VideoResolution ToCore(VideoResolution value) =>
        value switch
        {
            VideoResolution.P1080 => CoreModels.VideoResolution.P1080,
            VideoResolution.P720 => CoreModels.VideoResolution.P720,
            VideoResolution.P480 => CoreModels.VideoResolution.P480,
            _ => CoreModels.VideoResolution.P1080,
        };

    private static VideoResolution ToNative(CoreModels.VideoResolution value) =>
        value switch
        {
            CoreModels.VideoResolution.P1080 => VideoResolution.P1080,
            CoreModels.VideoResolution.P720 => VideoResolution.P720,
            CoreModels.VideoResolution.P480 => VideoResolution.P480,
            _ => VideoResolution.P1080,
        };

    private static CoreModels.BrowserKind ToCore(BrowserKind value) =>
        value switch
        {
            BrowserKind.Firefox => CoreModels.BrowserKind.Firefox,
            BrowserKind.Chrome => CoreModels.BrowserKind.Chrome,
            BrowserKind.Chromium => CoreModels.BrowserKind.Chromium,
            BrowserKind.Brave => CoreModels.BrowserKind.Brave,
            BrowserKind.Edge => CoreModels.BrowserKind.Edge,
            BrowserKind.Opera => CoreModels.BrowserKind.Opera,
            BrowserKind.Vivaldi => CoreModels.BrowserKind.Vivaldi,
            BrowserKind.Safari => CoreModels.BrowserKind.Safari,
            _ => CoreModels.BrowserKind.Firefox,
        };

    private static BrowserKind ToNative(CoreModels.BrowserKind value) =>
        value switch
        {
            CoreModels.BrowserKind.Firefox => BrowserKind.Firefox,
            CoreModels.BrowserKind.Chrome => BrowserKind.Chrome,
            CoreModels.BrowserKind.Chromium => BrowserKind.Chromium,
            CoreModels.BrowserKind.Brave => BrowserKind.Brave,
            CoreModels.BrowserKind.Edge => BrowserKind.Edge,
            CoreModels.BrowserKind.Opera => BrowserKind.Opera,
            CoreModels.BrowserKind.Vivaldi => BrowserKind.Vivaldi,
            CoreModels.BrowserKind.Safari => BrowserKind.Safari,
            _ => BrowserKind.Firefox,
        };

    private static CoreModels.ThemePreference ToCore(ThemePreference value) =>
        value switch
        {
            ThemePreference.System => CoreModels.ThemePreference.System,
            ThemePreference.Light => CoreModels.ThemePreference.Light,
            ThemePreference.Dark => CoreModels.ThemePreference.Dark,
            _ => CoreModels.ThemePreference.System,
        };

    private static ThemePreference ToNative(CoreModels.ThemePreference value) =>
        value switch
        {
            CoreModels.ThemePreference.System => ThemePreference.System,
            CoreModels.ThemePreference.Light => ThemePreference.Light,
            CoreModels.ThemePreference.Dark => ThemePreference.Dark,
            _ => ThemePreference.System,
        };

    private static CoreModels.JobState ToCore(JobState value) =>
        value switch
        {
            JobState.Queued => CoreModels.JobState.Queued,
            JobState.Preparing => CoreModels.JobState.Preparing,
            JobState.Downloading => CoreModels.JobState.Downloading,
            JobState.Processing => CoreModels.JobState.Processing,
            JobState.Completed => CoreModels.JobState.Completed,
            JobState.Failed => CoreModels.JobState.Failed,
            JobState.Cancelled => CoreModels.JobState.Cancelled,
            _ => CoreModels.JobState.Queued,
        };

    private static CoreModels.SidecarHealth ToCore(SidecarHealth value) =>
        value switch
        {
            SidecarHealth.Checking => CoreModels.SidecarHealth.Checking,
            SidecarHealth.Ready => CoreModels.SidecarHealth.Ready,
            SidecarHealth.Degraded => CoreModels.SidecarHealth.Degraded,
            SidecarHealth.Missing => CoreModels.SidecarHealth.Missing,
            SidecarHealth.Updating => CoreModels.SidecarHealth.Updating,
            _ => CoreModels.SidecarHealth.Checking,
        };

    private static CookieConfig ToNative(CoreModels.CookieConfig value) =>
        value switch
        {
            CoreModels.CookieConfig.None => new CookieConfig.None(),
            CoreModels.CookieConfig.FirefoxDefault => new CookieConfig.FirefoxDefault(),
            CoreModels.CookieConfig.Browser b => new CookieConfig.Browser(ToNative(b.BrowserKind)),
            CoreModels.CookieConfig.CookieFile f => new CookieConfig.CookieFile(f.Path),
            _ => new CookieConfig.None(),
        };

    private static DownloadRequestDto ToNative(CoreModels.DownloadRequestDto dto) =>
        new(
            Target: ToNative(dto.Target),
            Url: dto.Url,
            OutputDir: dto.OutputDir,
            YoutubeMode: ToNative(dto.YouTubeMode),
            Resolution: ToNative(dto.Resolution),
            Cookies: ToNative(dto.Cookies));

    private static AppSettingsDto ToNative(CoreModels.AppSettingsDto dto) =>
        new(
            OutputDir: dto.OutputDir,
            Theme: ToNative(dto.Theme),
            DefaultYoutubeMode: ToNative(dto.DefaultYouTubeMode),
            DefaultYoutubeResolution: ToNative(dto.DefaultYouTubeResolution),
            DefaultUseFirefoxCookies: dto.DefaultUseFirefoxCookies,
            MaxConcurrentDownloads: dto.MaxConcurrentDownloads,
            AutoCheckYtDlpUpdates: dto.AutoCheckYtDlpUpdates,
            AutoDetectUrlTarget: dto.AutoDetectUrlTarget,
            AllowSystemBinaries: dto.AllowSystemBinaries,
            AutoCheckAppUpdates: dto.AutoCheckAppUpdates);

    private static CoreModels.AppSettingsDto ToCore(AppSettingsDto dto) =>
        new(
            OutputDir: dto.OutputDir,
            Theme: ToCore(dto.Theme),
            DefaultYouTubeMode: ToCore(dto.DefaultYoutubeMode),
            DefaultYouTubeResolution: ToCore(dto.DefaultYoutubeResolution),
            DefaultUseFirefoxCookies: dto.DefaultUseFirefoxCookies,
            MaxConcurrentDownloads: dto.MaxConcurrentDownloads,
            AutoCheckYtDlpUpdates: dto.AutoCheckYtDlpUpdates,
            AutoDetectUrlTarget: dto.AutoDetectUrlTarget,
            AllowSystemBinaries: dto.AllowSystemBinaries,
            AutoCheckAppUpdates: dto.AutoCheckAppUpdates);

    private static CoreModels.BrowserInfo ToCore(BrowserInfo info) =>
        new(
            Kind: ToCore(info.Kind),
            DisplayName: info.DisplayName,
            Detected: info.Detected);

    private static CoreModels.ToolVersionInfo ToCore(ToolVersionInfo info) =>
        new(
            Name: info.Name,
            Available: info.Available,
            Version: info.Version,
            ResolvedPath: info.ResolvedPath,
            IsUserUpdated: info.IsUserUpdated);

    private static CoreModels.SidecarStatusDto ToCore(SidecarStatusDto dto) =>
        new(
            Health: ToCore(dto.Health),
            YtDlp: ToCore(dto.YtDlp),
            Ffmpeg: ToCore(dto.Ffmpeg),
            Deno: ToCore(dto.Deno),
            SummaryMessage: dto.SummaryMessage);

    private static CoreModels.JobSnapshot ToCore(JobSnapshot dto) =>
        new(
            Id: dto.Id,
            Target: ToCore(dto.Target),
            Url: dto.Url,
            Title: dto.Title,
            FormatSummary: dto.FormatSummary,
            OutputDir: dto.OutputDir,
            OutputFiles: dto.OutputFiles,
            State: ToCore(dto.State),
            StatusMessage: dto.StatusMessage,
            Percent: dto.Percent,
            TotalSize: dto.TotalSize,
            Speed: dto.Speed,
            Eta: dto.Eta,
            PlaylistIndex: dto.PlaylistIndex,
            PlaylistCount: dto.PlaylistCount,
            Error: dto.Error,
            ErrorHint: dto.ErrorHint,
            Logs: dto.Logs,
            CreatedAtMs: dto.CreatedAtMs);

    private static CoreModels.HistoryEntryDto ToCore(HistoryEntryDto dto) =>
        new(
            Id: dto.Id,
            Target: ToCore(dto.Target),
            Url: dto.Url,
            Title: dto.Title,
            FormatSummary: dto.FormatSummary,
            OutputDir: dto.OutputDir,
            OutputFiles: dto.OutputFiles,
            State: ToCore(dto.State),
            ErrorMessage: dto.ErrorMessage,
            UsedCookies: dto.UsedCookies,
            CreatedAtMs: dto.CreatedAtMs,
            FinishedAtMs: dto.FinishedAtMs);

    private static T Execute<T>(Func<T> action)
    {
        try
        {
            return action();
        }
        catch (FfiException ex)
        {
            throw MapException(ex);
        }
    }

    private static void Execute(Action action)
    {
        try
        {
            action();
        }
        catch (FfiException ex)
        {
            throw MapException(ex);
        }
    }

    private static CoreModels.DownloaderException MapException(FfiException ex) =>
        ex switch
        {
            FfiException.InvalidUrl e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.InvalidUrl, e.message, ex),
            FfiException.InvalidOptions e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.InvalidOptions, e.message, ex),
            FfiException.OutputDirectoryUnavailable e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.OutputDirectoryUnavailable, e.message, ex),
            FfiException.SidecarUnavailable e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.SidecarUnavailable, e.message, ex),
            FfiException.JobNotFound e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.JobNotFound, e.message, ex),
            FfiException.UpdateBlocked e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.UpdateBlocked, e.message, ex),
            FfiException.Internal e =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.Internal, e.message, ex),
            _ =>
                new CoreModels.DownloaderException(CoreModels.DownloaderErrorKind.Internal, ex.Message, ex),
        };
}
