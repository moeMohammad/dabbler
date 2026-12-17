using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Diagnostics;

/// <summary>
/// Isolated in-memory <see cref="IDownloaderClient"/> and no-op platform services
/// used strictly during automated <c>--ui-stress-test</c> runs so live UI verification
/// never mutates user settings, download history, clipboard, taskbar, or network state.
/// </summary>
internal sealed class StressTestDownloaderClient : IDownloaderClient
{
    public event Action<DownloaderEvent>? EventReceived;

    public AppSettingsDto Settings { get; set; } = new(
        OutputDir: @"C:\Users\Administrator\Documents\MediaArchives\YouTube\2026\HighResolution\Downloads",
        Theme: ThemePreference.Light,
        DefaultYouTubeMode: YouTubeMode.Video,
        DefaultYouTubeResolution: VideoResolution.P1080,
        DefaultUseFirefoxCookies: false,
        MaxConcurrentDownloads: 1,
        AutoCheckYtDlpUpdates: true,
        AutoDetectUrlTarget: true,
        AllowSystemBinaries: false,
        AutoCheckAppUpdates: true);

    public List<BrowserInfo> Browsers { get; } =
    [
        new(BrowserKind.Firefox, "Firefox", true),
        new(BrowserKind.Chrome, "Google Chrome", true),
        new(BrowserKind.Edge, "Microsoft Edge", true),
        new(BrowserKind.Brave, "Brave Browser", false),
        new(BrowserKind.Chromium, "Chromium", false),
    ];

    public SidecarStatusDto SidecarStatus { get; set; } = new(
        Health: SidecarHealth.Ready,
        YtDlp: new ToolVersionInfo("yt-dlp", true, "2026.12.14", @"C:\Users\Administrator\AppData\Local\Programs\Dabbler\bin\yt-dlp.exe", true),
        Ffmpeg: new ToolVersionInfo("ffmpeg", true, "7.1.1-essentials_build", @"C:\Users\Administrator\AppData\Local\Programs\Dabbler\bin\ffmpeg.exe", false),
        Deno: new ToolVersionInfo("deno", true, "2.3.4", @"C:\Users\Administrator\AppData\Local\Programs\Dabbler\bin\deno.exe", false),
        SummaryMessage: "All managed tools ready.");

    public List<JobSnapshot> Jobs { get; } = [];

    public List<HistoryEntryDto> History { get; } = [];

    /// <summary>
    /// App self-update state served to the banner; stays <c>Idle</c> unless a stress scenario sets it.
    /// </summary>
    public AppUpdateState UpdateState { get; set; } = new AppUpdateState.Idle();

    public void Emit(DownloaderEvent ev) => EventReceived?.Invoke(ev);

    public void ConfigureIdleClean()
    {
        Jobs.Clear();
        History.Clear();
        Settings = Settings with
        {
            OutputDir = @"C:\Users\User\Downloads",
        };
        SidecarStatus = SidecarStatus with
        {
            Health = SidecarHealth.Ready,
            SummaryMessage = "All managed tools ready.",
        };
    }

    public void ConfigureActiveRich()
    {
        Settings = Settings with
        {
            OutputDir = @"C:\Users\Administrator\Documents\MediaArchives\YouTube\2026\HighResolution\Downloads",
        };
        SidecarStatus = SidecarStatus with
        {
            Health = SidecarHealth.Degraded,
            Ffmpeg = new ToolVersionInfo("ffmpeg", true, "7.1.1-essentials_build-www.gyan.dev-20261214", @"C:\Users\Administrator\AppData\Local\Programs\Dabbler\bin\ffmpeg.exe", false),
            Deno = new ToolVersionInfo("deno", false, null, null, false),
            SummaryMessage = "Deno runtime missing — YouTube extraction may degrade.",
        };

        var activeLogs = new List<string>
        {
            "[info] Resolving sidecar binaries from C:\\Users\\Administrator\\AppData\\Local\\Programs\\Dabbler\\bin",
            "[youtube] Extracting URL: https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL_ExtremelyLongPlaylistIdentifierForLayoutStressTesting2026",
            "[youtube] dQw4w9WgXcQ: Downloading webpage and player JS (deno EJS solver)",
            "[WARNING] Some web client formats were skipped because Firefox cookies are not enabled.",
            "[download] Destination: C:\\Users\\Administrator\\Documents\\MediaArchives\\YouTube\\2026\\HighResolution\\Downloads\\.downloader-tmp\\job-active-1\\4K_HDR_Synthwave_Architecture.f137.mp4",
            "[download]  64.2% of ~66.71MiB at 3.42MiB/s ETA 00:12 (frag 42/65)",
            "[ERROR] Simulated transient fragment retry #1 (automatically recovered)",
        };

        Jobs.Clear();
        Jobs.AddRange(
        [
            new JobSnapshot(
                Id: "job-active-1",
                Target: DownloadTarget.YouTube,
                Url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL_ExtremelyLongPlaylistIdentifierForLayoutStressTesting2026",
                Title: "4K HDR Synthwave Architecture & Ultra-Detailed Modular Desktop Walkthrough (Extended Director's Cut 2026)",
                FormatSummary: "MP4 1080p",
                OutputDir: Settings.OutputDir,
                OutputFiles: [],
                State: JobState.Downloading,
                StatusMessage: "Downloading video",
                Percent: 64.2f,
                TotalSize: "66.7 MiB",
                Speed: "3.4 MiB/s",
                Eta: "00:12",
                PlaylistIndex: 2,
                PlaylistCount: 8,
                Error: null,
                ErrorHint: null,
                Logs: activeLogs,
                CreatedAtMs: 1765900000008),
            new JobSnapshot(
                Id: "job-queued-2",
                Target: DownloadTarget.Instagram,
                Url: "https://www.instagram.com/reel/C9ExampleLongReelIdentifierForStressTesting/",
                Title: "Industrial Design Desk Tour — Minimal Matte Aluminum Setup & Daylight Studio Lighting",
                FormatSummary: "Instagram Media",
                OutputDir: Settings.OutputDir,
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
                CreatedAtMs: 1765900000007),
            new JobSnapshot(
                Id: "job-done-3",
                Target: DownloadTarget.YouTube,
                Url: "https://www.youtube.com/watch?v=completed01",
                Title: "Lo-Fi Study Beats for Deep Focus & Late Night Coding Sessions",
                FormatSummary: "MP3 192k",
                OutputDir: Settings.OutputDir,
                OutputFiles: [Path.Combine(Settings.OutputDir, "Lo-Fi Study Beats.mp3")],
                State: JobState.Completed,
                StatusMessage: "Completed",
                Percent: 100.0f,
                TotalSize: "14.2 MiB",
                Speed: null,
                Eta: null,
                PlaylistIndex: null,
                PlaylistCount: null,
                Error: null,
                ErrorHint: null,
                Logs: ["[ExtractAudio] Destination: Lo-Fi Study Beats.mp3"],
                CreatedAtMs: 1765900000006),
            new JobSnapshot(
                Id: "job-failed-4",
                Target: DownloadTarget.Instagram,
                Url: "https://www.instagram.com/p/PrivateMembersClip123/",
                Title: "Members-Only Behind The Scenes Studio Reel (Authentication Required)",
                FormatSummary: "Instagram Media",
                OutputDir: Settings.OutputDir,
                OutputFiles: [],
                State: JobState.Failed,
                StatusMessage: "Failed",
                Percent: 12.0f,
                TotalSize: null,
                Speed: null,
                Eta: null,
                PlaylistIndex: null,
                PlaylistCount: null,
                Error: "Instagram requires authentication to access this private post or reel.",
                ErrorHint: "Enable Firefox cookies and retry, or select a Netscape cookies.txt file under Advanced cookies.",
                Logs: ["[ERROR] Requested content is not available, rate-limit reached or login required."],
                CreatedAtMs: 1765900000005),
            new JobSnapshot(
                Id: "job-cancelled-5",
                Target: DownloadTarget.YouTube,
                Url: "https://www.youtube.com/watch?v=cancelled05",
                Title: "Two-Hour Mechanical Keyboard Sound Test & Switch Comparison",
                FormatSummary: "MP4 720p",
                OutputDir: Settings.OutputDir,
                OutputFiles: [],
                State: JobState.Cancelled,
                StatusMessage: "Cancelled",
                Percent: 31.4f,
                TotalSize: "412.0 MiB",
                Speed: null,
                Eta: null,
                PlaylistIndex: null,
                PlaylistCount: null,
                Error: null,
                ErrorHint: null,
                Logs: [],
                CreatedAtMs: 1765900000004),
        ]);

        History.Clear();
        History.AddRange(
        [
            new HistoryEntryDto("hist-1", DownloadTarget.Instagram, "https://www.instagram.com/reel/kyoto1/", "Kyoto Morning Coffee Pour-Over Reel in 60fps", "Instagram Media", Settings.OutputDir, [Path.Combine(Settings.OutputDir, "kyoto.mp4")], JobState.Completed, null, true, 1765899900003, 1765899905003),
            new HistoryEntryDto("hist-2", DownloadTarget.YouTube, "https://www.youtube.com/watch?v=arch2", "Brutalist Concrete Homes Around The World — Architectural Documentary", "MP4 1080p", Settings.OutputDir, [Path.Combine(Settings.OutputDir, "brutalist.mp4")], JobState.Completed, null, false, 1765899900002, 1765899909002),
            new HistoryEntryDto("hist-3", DownloadTarget.YouTube, "https://www.youtube.com/watch?v=synth3", "Analog Modular Synthesizer Live Jam Session #48", "MP3 192k", Settings.OutputDir, [Path.Combine(Settings.OutputDir, "synth.mp3")], JobState.Completed, null, false, 1765899900001, 1765899907001),
            new HistoryEntryDto("hist-4", DownloadTarget.Instagram, "https://www.instagram.com/p/design4/", "Swiss Typography & Grid Systems Poster Archive Carousel", "Instagram Media", Settings.OutputDir, [Path.Combine(Settings.OutputDir, "swiss1.mp4")], JobState.Completed, null, true, 1765899900000, 1765899904000),
            new HistoryEntryDto("hist-5", DownloadTarget.YouTube, "https://www.youtube.com/watch?v=doc5", "Building Cross-Platform Native Desktop Apps with Rust and WinUI 3", "MP4 1080p", Settings.OutputDir, [Path.Combine(Settings.OutputDir, "winui.mp4")], JobState.Completed, null, false, 1765899800000, 1765899820000),
            new HistoryEntryDto("hist-6", DownloadTarget.YouTube, "https://www.youtube.com/watch?v=fail6", "Geo-Restricted Live Concert Recording (Unavailable in Region)", "MP4 480p", Settings.OutputDir, [], JobState.Failed, "Video unavailable in your country.", false, 1765899700000, 1765899702000),
        ]);
    }

    public void ConfigureFailedFocus()
    {
        ConfigureActiveRich();
        // Make the failed job the focal job (highest CreatedAtMs, no active jobs) so ErrorCallout + both recovery buttons appear
        Jobs.RemoveAll(j => j.State is JobState.Downloading or JobState.Queued);
        var failedIdx = Jobs.FindIndex(j => j.State == JobState.Failed);
        if (failedIdx >= 0)
        {
            var failed = Jobs[failedIdx] with
            {
                CreatedAtMs = 1765900009999,
                Logs =
                [
                    "[info] Extracting https://www.instagram.com/p/PrivateMembersClip123/",
                    "[WARNING] No browser cookies configured; attempting anonymous extraction...",
                    "[ERROR] Requested content is not available, rate-limit reached or login required. Enable Firefox cookies or provide cookies.txt.",
                ],
            };
            Jobs.RemoveAt(failedIdx);
            Jobs.Insert(0, failed);
        }
    }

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
        Settings = settings;
        return settings;
    }

    public string SetOutputDir(string outputDir)
    {
        Settings = Settings with { OutputDir = outputDir };
        return outputDir;
    }

    public JobSnapshot EnqueueDownload(DownloadRequestDto request)
    {
        var snapshot = new JobSnapshot(
            Id: $"stress-job-{Jobs.Count + 1}",
            Target: request.Target,
            Url: request.Url,
            Title: "Queued Stress Test Item",
            FormatSummary: request.Target == DownloadTarget.Instagram ? "Instagram Media" : "MP4 1080p",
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
            CreatedAtMs: DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
        Jobs.Insert(0, snapshot);
        return snapshot;
    }

    public IReadOnlyList<JobSnapshot> ListJobs() => Jobs.ToList();

    public JobSnapshot? GetJob(string jobId) => Jobs.FirstOrDefault(j => j.Id == jobId);

    public void CancelJob(string jobId)
    {
    }

    public JobSnapshot RetryJob(string jobId) =>
        Jobs.FirstOrDefault(j => j.Id == jobId) ?? Jobs[0];

    public void RemoveJob(string jobId) => Jobs.RemoveAll(j => j.Id == jobId);

    public void ClearFinishedJobs() => Jobs.RemoveAll(j => DisplayFormatters.IsTerminalState(j.State));

    public IReadOnlyList<HistoryEntryDto> ListHistory(uint limit) => History.Take((int)limit).ToList();

    public void DeleteHistoryEntry(string id) => History.RemoveAll(h => h.Id == id);

    public void ClearHistory() => History.Clear();

    public SidecarStatusDto GetSidecarStatus() => SidecarStatus;

    public void RefreshSidecars()
    {
    }

    public void TriggerYtDlpUpdate()
    {
    }

    public string CurrentAppVersion() => "0.1.0";

    public AppUpdateState GetAppUpdateState() => UpdateState;

    public void StartAutomaticAppUpdateChecks()
    {
    }

    public void CheckForAppUpdate(bool userInitiated)
    {
    }

    public void DownloadAppUpdate()
    {
    }

    public AppUpdateInstallResult InstallAppUpdate() =>
        throw new DownloaderException(DownloaderErrorKind.UpdateBlocked, "Updates are disabled during UI stress tests.");

    public void SkipAppUpdateVersion(string version)
    {
    }

    public void Shutdown()
    {
    }

    public void Dispose()
    {
    }
}

internal sealed class NoOpFilePickerService : IFilePickerService
{
    public Task<string?> PickFolderAsync(string? suggestedStartPath = null) => Task.FromResult<string?>(null);

    public Task<string?> PickCookieFileAsync() => Task.FromResult<string?>(null);
}

internal sealed class NoOpExplorerService : IExplorerService
{
    public void RevealFileOrFolder(string? filePath, string fallbackDirectory)
    {
    }
}

internal sealed class NoOpTaskbarProgressService : ITaskbarProgressService
{
    public void SetProgressState(TaskbarProgressState state)
    {
    }

    public void SetProgressValue(ulong completed, ulong total)
    {
    }
}

internal sealed class NoOpNotificationService : INotificationService
{
    public void NotifyDownloadCompleted(string title, string? primaryOutputFile, string outputDir)
    {
    }

    public void NotifyDownloadFailed(string title, string errorSummary)
    {
    }
}

internal sealed class NoOpClipboardService : IClipboardService
{
    public Task<string?> GetTextAsync() => Task.FromResult<string?>(null);

    public void SetText(string text)
    {
    }
}
