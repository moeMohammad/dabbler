using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Tests;

internal sealed class FakeDownloaderClient : IDownloaderClient
{
    public event Action<DownloaderEvent>? EventReceived;

    public AppSettingsDto Settings { get; set; } = new(
        OutputDir: @"C:\Users\Tester\Downloads",
        Theme: ThemePreference.System,
        DefaultYouTubeMode: YouTubeMode.Video,
        DefaultYouTubeResolution: VideoResolution.P1080,
        DefaultUseFirefoxCookies: false,
        MaxConcurrentDownloads: 1,
        AutoCheckYtDlpUpdates: true,
        AutoDetectUrlTarget: true,
        AllowSystemBinaries: false,
        AutoCheckAppUpdates: true);

    public List<BrowserInfo> Browsers { get; set; } =
    [
        new(BrowserKind.Firefox, "Firefox", true),
        new(BrowserKind.Chrome, "Google Chrome", true),
        new(BrowserKind.Edge, "Microsoft Edge", true),
        new(BrowserKind.Brave, "Brave", false),
    ];

    public SidecarStatusDto SidecarStatus { get; set; } = new(
        Health: SidecarHealth.Ready,
        YtDlp: new ToolVersionInfo("yt-dlp", true, "2026.12.10", @"C:\App\bin\yt-dlp.exe", false),
        Ffmpeg: new ToolVersionInfo("ffmpeg", true, "7.1", @"C:\App\bin\ffmpeg.exe", false),
        Deno: new ToolVersionInfo("deno", true, "2.3.1", @"C:\App\bin\deno.exe", false),
        SummaryMessage: "All tools ready.");

    public List<JobSnapshot> Jobs { get; } = [];
    public List<HistoryEntryDto> History { get; } = [];
    public List<DownloadRequestDto> EnqueuedRequests { get; } = [];
    public List<string> CancelledJobIds { get; } = [];
    public List<string> RemovedJobIds { get; } = [];
    public List<string> DeletedHistoryIds { get; } = [];

    public Exception? EnqueueException { get; set; }
    public Exception? UpdateSettingsException { get; set; }
    public Exception? SetOutputDirException { get; set; }
    public Exception? UpdateYtDlpException { get; set; }

    public string AppVersion { get; set; } = "0.1.0";
    public AppUpdateState UpdateState { get; set; } = new AppUpdateState.Idle();
    public Exception? DownloadAppUpdateException { get; set; }
    public Exception? InstallAppUpdateException { get; set; }
    public AppUpdateInstallResult InstallResult { get; set; } = new(RelaunchPath: null);
    public List<bool> AppUpdateChecks { get; } = [];
    public List<string> SkippedAppVersions { get; } = [];
    public int StartAutomaticAppUpdateChecksCalls { get; private set; }
    public int DownloadAppUpdateCalls { get; private set; }
    public int InstallAppUpdateCalls { get; private set; }

    public int RefreshSidecarsCalls { get; private set; }
    public int TriggerYtDlpUpdateCalls { get; private set; }
    public int ClearFinishedJobsCalls { get; private set; }
    public int ClearHistoryCalls { get; private set; }
    public int ShutdownCalls { get; private set; }

    public void Emit(DownloaderEvent ev) => EventReceived?.Invoke(ev);

    public DownloadTarget? DetectTarget(string url)
    {
        if (url.Contains("instagram.com", StringComparison.OrdinalIgnoreCase))
        {
            return DownloadTarget.Instagram;
        }

        if (url.Contains("youtube.com", StringComparison.OrdinalIgnoreCase) ||
            url.Contains("youtu.be", StringComparison.OrdinalIgnoreCase))
        {
            return DownloadTarget.YouTube;
        }

        return null;
    }

    public IReadOnlyList<BrowserInfo> SupportedBrowsers() => Browsers;

    public AppSettingsDto GetSettings() => Settings;

    public AppSettingsDto UpdateSettings(AppSettingsDto settings)
    {
        if (UpdateSettingsException is not null)
        {
            throw UpdateSettingsException;
        }

        Settings = settings;
        return settings;
    }

    public string SetOutputDir(string outputDir)
    {
        if (SetOutputDirException is not null)
        {
            throw SetOutputDirException;
        }

        Settings = Settings with { OutputDir = outputDir };
        return outputDir;
    }

    public JobSnapshot EnqueueDownload(DownloadRequestDto request)
    {
        if (EnqueueException is not null)
        {
            throw EnqueueException;
        }

        EnqueuedRequests.Add(request);
        var snapshot = new JobSnapshot(
            Id: $"job-{EnqueuedRequests.Count}",
            Target: request.Target,
            Url: request.Url,
            Title: null,
            FormatSummary: request.Target == DownloadTarget.Instagram
                ? "Instagram Media"
                : request.YouTubeMode == YouTubeMode.AudioMp3
                    ? "MP3 192k"
                    : $"MP4 {DisplayFormatters.FormatResolutionLabel(request.Resolution)}",
            OutputDir: request.OutputDir ?? Settings.OutputDir,
            OutputFiles: [],
            State: JobState.Queued,
            StatusMessage: "Waiting in queue...",
            Percent: null,
            TotalSize: null,
            Speed: null,
            Eta: null,
            PlaylistIndex: null,
            PlaylistCount: null,
            Error: null,
            ErrorHint: null,
            Logs: [],
            CreatedAtMs: 1700000000000L + EnqueuedRequests.Count);
        Jobs.Add(snapshot);
        return snapshot;
    }

    public IReadOnlyList<JobSnapshot> ListJobs() => Jobs.ToList();

    public JobSnapshot? GetJob(string jobId) => Jobs.FirstOrDefault(j => j.Id == jobId);

    public void CancelJob(string jobId) => CancelledJobIds.Add(jobId);

    public JobSnapshot RetryJob(string jobId)
    {
        var existing = Jobs.FirstOrDefault(j => j.Id == jobId)
            ?? throw new DownloaderException(DownloaderErrorKind.JobNotFound, "Job not found");
        var retried = existing with
        {
            State = JobState.Queued,
            StatusMessage = "Waiting in queue...",
            Error = null,
            ErrorHint = null,
            Percent = null,
        };
        var idx = Jobs.FindIndex(j => j.Id == jobId);
        Jobs[idx] = retried;
        return retried;
    }

    public void RemoveJob(string jobId)
    {
        RemovedJobIds.Add(jobId);
        Jobs.RemoveAll(j => j.Id == jobId);
    }

    public void ClearFinishedJobs()
    {
        ClearFinishedJobsCalls++;
        Jobs.RemoveAll(j => DisplayFormatters.IsTerminalState(j.State));
    }

    public IReadOnlyList<HistoryEntryDto> ListHistory(uint limit) =>
        History.Take((int)limit).ToList();

    public void DeleteHistoryEntry(string id)
    {
        DeletedHistoryIds.Add(id);
        History.RemoveAll(h => h.Id == id);
    }

    public void ClearHistory()
    {
        ClearHistoryCalls++;
        History.Clear();
    }

    public SidecarStatusDto GetSidecarStatus() => SidecarStatus;

    public void RefreshSidecars() => RefreshSidecarsCalls++;

    public void TriggerYtDlpUpdate()
    {
        TriggerYtDlpUpdateCalls++;
        if (UpdateYtDlpException is not null)
        {
            throw UpdateYtDlpException;
        }
    }

    public string CurrentAppVersion() => AppVersion;

    public AppUpdateState GetAppUpdateState() => UpdateState;

    public void StartAutomaticAppUpdateChecks() => StartAutomaticAppUpdateChecksCalls++;

    public void CheckForAppUpdate(bool userInitiated) => AppUpdateChecks.Add(userInitiated);

    public void DownloadAppUpdate()
    {
        DownloadAppUpdateCalls++;
        if (DownloadAppUpdateException is not null)
        {
            throw DownloadAppUpdateException;
        }
    }

    public AppUpdateInstallResult InstallAppUpdate()
    {
        InstallAppUpdateCalls++;
        if (InstallAppUpdateException is not null)
        {
            throw InstallAppUpdateException;
        }

        return InstallResult;
    }

    public void SkipAppUpdateVersion(string version) => SkippedAppVersions.Add(version);

    public void Shutdown() => ShutdownCalls++;

    public void Dispose() => Shutdown();
}

internal sealed class FakeFilePickerService : IFilePickerService
{
    public string? NextFolder { get; set; }
    public string? NextCookieFile { get; set; }

    public Task<string?> PickFolderAsync(string? suggestedStartPath = null) =>
        Task.FromResult(NextFolder);

    public Task<string?> PickCookieFileAsync() =>
        Task.FromResult(NextCookieFile);
}

internal sealed class FakeExplorerService : IExplorerService
{
    public List<(string? FilePath, string FallbackDir)> Calls { get; } = [];

    public void RevealFileOrFolder(string? filePath, string fallbackDirectory) =>
        Calls.Add((filePath, fallbackDirectory));
}

internal sealed class FakeTaskbarProgressService : ITaskbarProgressService
{
    public TaskbarProgressState LastState { get; private set; } = TaskbarProgressState.NoProgress;
    public ulong LastCompleted { get; private set; }
    public ulong LastTotal { get; private set; }

    public void SetProgressState(TaskbarProgressState state) => LastState = state;

    public void SetProgressValue(ulong completed, ulong total)
    {
        LastCompleted = completed;
        LastTotal = total;
    }
}

internal sealed class FakeNotificationService : INotificationService
{
    public List<(string Title, string? File, string Dir)> Completed { get; } = [];
    public List<(string Title, string Error)> Failed { get; } = [];

    public void NotifyDownloadCompleted(string title, string? primaryOutputFile, string outputDir) =>
        Completed.Add((title, primaryOutputFile, outputDir));

    public void NotifyDownloadFailed(string title, string errorSummary) =>
        Failed.Add((title, errorSummary));
}

internal sealed class FakeClipboardService : IClipboardService
{
    public string? Text { get; set; }

    public Task<string?> GetTextAsync() => Task.FromResult(Text);

    public void SetText(string text) => Text = text;
}

internal sealed class FakeAppUpdateHost : IAppUpdateHost
{
    public List<string> OpenedUrls { get; } = [];
    public List<string?> ExitRequests { get; } = [];

    public void OpenUrl(string url) => OpenedUrls.Add(url);

    public void ExitForUpdate(string? relaunchPath) => ExitRequests.Add(relaunchPath);
}

internal sealed class FakeThemeService : IThemeService
{
    public List<ThemePreference> AppliedThemes { get; } = [];

    public void ApplyTheme(ThemePreference preference) => AppliedThemes.Add(preference);
}
