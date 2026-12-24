namespace UniversalDownloader.Core.Models;

/// <summary>
/// Mirrors <c>DownloadTarget</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum DownloadTarget
{
    YouTube,
    Instagram,
}

/// <summary>
/// Mirrors <c>YouTubeMode</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum YouTubeMode
{
    Video,
    AudioMp3,
}

/// <summary>
/// Mirrors <c>VideoResolution</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum VideoResolution
{
    P1080,
    P720,
    P480,
}

/// <summary>
/// Mirrors <c>BrowserKind</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum BrowserKind
{
    Firefox,
    Chrome,
    Chromium,
    Brave,
    Edge,
    Opera,
    Vivaldi,
    Safari,
}

/// <summary>
/// Mirrors <c>ThemePreference</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum ThemePreference
{
    System,
    Light,
    Dark,
}

/// <summary>
/// Mirrors <c>JobState</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum JobState
{
    Queued,
    Preparing,
    Downloading,
    Processing,
    Completed,
    Failed,
    Cancelled,
}

/// <summary>
/// Mirrors <c>SidecarHealth</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum SidecarHealth
{
    Checking,
    Ready,
    Degraded,
    Missing,
    Updating,
}

/// <summary>
/// Mirrors <c>CookieConfig</c> tagged enum from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public abstract record CookieConfig
{
    private CookieConfig()
    {
    }

    public sealed record None : CookieConfig;

    public sealed record FirefoxDefault : CookieConfig;

    public sealed record Browser(BrowserKind BrowserKind) : CookieConfig;

    public sealed record CookieFile(string Path) : CookieConfig;
}

/// <summary>
/// Mirrors <c>DownloadRequestDto</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record DownloadRequestDto(
    DownloadTarget Target,
    string Url,
    string? OutputDir,
    YouTubeMode YouTubeMode,
    VideoResolution Resolution,
    CookieConfig Cookies);

/// <summary>
/// Mirrors <c>JobSnapshot</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record JobSnapshot(
    string Id,
    DownloadTarget Target,
    string Url,
    string? Title,
    string FormatSummary,
    string OutputDir,
    IReadOnlyList<string> OutputFiles,
    JobState State,
    string StatusMessage,
    float? Percent,
    string? TotalSize,
    string? Speed,
    string? Eta,
    uint? PlaylistIndex,
    uint? PlaylistCount,
    string? Error,
    string? ErrorHint,
    IReadOnlyList<string> Logs,
    long CreatedAtMs);

/// <summary>
/// Mirrors <c>AppSettingsDto</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record AppSettingsDto(
    string OutputDir,
    ThemePreference Theme,
    YouTubeMode DefaultYouTubeMode,
    VideoResolution DefaultYouTubeResolution,
    bool DefaultUseFirefoxCookies,
    byte MaxConcurrentDownloads,
    bool AutoCheckYtDlpUpdates,
    bool AutoDetectUrlTarget,
    bool AllowSystemBinaries,
    bool AutoCheckAppUpdates);

/// <summary>
/// Mirrors <c>BrowserInfo</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record BrowserInfo(
    BrowserKind Kind,
    string DisplayName,
    bool Detected)
{
    /// <summary>
    /// Formatted display label for ComboBox items, highlighting detected installations.
    /// </summary>
    public string SelectionLabel => Detected ? $"{DisplayName} (Detected)" : DisplayName;
}

/// <summary>
/// Mirrors <c>ToolVersionInfo</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record ToolVersionInfo(
    string Name,
    bool Available,
    string? Version,
    string? ResolvedPath,
    bool IsUserUpdated);

/// <summary>
/// Mirrors <c>SidecarStatusDto</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record SidecarStatusDto(
    SidecarHealth Health,
    ToolVersionInfo YtDlp,
    ToolVersionInfo Ffmpeg,
    ToolVersionInfo Deno,
    string SummaryMessage);

/// <summary>
/// Mirrors <c>HistoryEntryDto</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public sealed record HistoryEntryDto(
    string Id,
    DownloadTarget Target,
    string Url,
    string? Title,
    string FormatSummary,
    string OutputDir,
    IReadOnlyList<string> OutputFiles,
    JobState State,
    string? ErrorMessage,
    bool UsedCookies,
    long CreatedAtMs,
    long FinishedAtMs);

/// <summary>
/// Mirrors <c>AppUpdateInfo</c> from <c>docs/specs/APP_UPDATES.md</c>: a newer stable Dabbler release.
/// </summary>
public sealed record AppUpdateInfo(
    string CurrentVersion,
    string LatestVersion,
    string ReleaseNotes,
    string ReleaseUrl,
    string? PublishedAt,
    ulong? AssetSize,
    bool CanAutoInstall);

/// <summary>
/// Mirrors the <c>AppUpdateState</c> tagged enum from <c>docs/specs/APP_UPDATES.md</c> §3.
/// </summary>
public abstract record AppUpdateState
{
    private AppUpdateState()
    {
    }

    public sealed record Idle : AppUpdateState;

    public sealed record Checking : AppUpdateState;

    public sealed record UpToDate(string CurrentVersion) : AppUpdateState;

    public sealed record Available(AppUpdateInfo Info) : AppUpdateState;

    public sealed record Downloading(AppUpdateInfo Info, ulong DownloadedBytes, ulong? TotalBytes) : AppUpdateState;

    public sealed record ReadyToInstall(AppUpdateInfo Info) : AppUpdateState;

    public sealed record Installing(AppUpdateInfo Info) : AppUpdateState;

    public sealed record Failed(string Message, AppUpdateInfo? Info) : AppUpdateState;
}

/// <summary>
/// Mirrors <c>AppUpdateInstallResult</c> from <c>docs/specs/APP_UPDATES.md</c>. On Windows
/// <see cref="RelaunchPath"/> is always <c>null</c> because the Inno Setup installer relaunches Dabbler.
/// </summary>
public sealed record AppUpdateInstallResult(string? RelaunchPath);

/// <summary>
/// Mirrors <c>FfiError</c> variants from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public enum DownloaderErrorKind
{
    InvalidUrl,
    InvalidOptions,
    OutputDirectoryUnavailable,
    SidecarUnavailable,
    JobNotFound,
    UpdateBlocked,
    Internal,
}

/// <summary>
/// Domain exception carrying structured <see cref="DownloaderErrorKind"/> from Rust core.
/// </summary>
public sealed class DownloaderException : Exception
{
    public DownloaderErrorKind Kind { get; }

    public DownloaderException(DownloaderErrorKind kind, string message, Exception? innerException = null)
        : base(message, innerException)
    {
        Kind = kind;
    }
}

/// <summary>
/// Mirrors <c>DownloaderEvent</c> from <c>docs/specs/FFI_CONTRACT.md</c>.
/// </summary>
public abstract record DownloaderEvent
{
    private DownloaderEvent()
    {
    }

    public sealed record JobUpdated(JobSnapshot Job) : DownloaderEvent;

    public sealed record JobLogAppended(string JobId, string Line) : DownloaderEvent;

    public sealed record FileCommitted(string JobId, string FinalPath) : DownloaderEvent;

    public sealed record QueueChanged(IReadOnlyList<JobSnapshot> Jobs) : DownloaderEvent;

    public sealed record SidecarStatusChanged(SidecarStatusDto Status) : DownloaderEvent;

    public sealed record SettingsChanged(AppSettingsDto Settings) : DownloaderEvent;

    public sealed record HistoryChanged : DownloaderEvent;

    public sealed record AppUpdateStateChanged(AppUpdateState State) : DownloaderEvent;
}

/// <summary>
/// Advanced cookie mode selection inside the collapsible Advanced Cookies disclosure.
/// </summary>
public enum AdvancedCookieSource
{
    None,
    OtherBrowser,
    CookieFile,
}

/// <summary>
/// Taskbar progress presentation state synchronized with active job status.
/// </summary>
public enum TaskbarProgressState
{
    NoProgress,
    Indeterminate,
    Normal,
    Error,
}

/// <summary>
/// Presentation-only filter tab for the Downloads sidebar.
/// </summary>
public enum QueueFilter
{
    All,
    Active,
    History,
}

/// <summary>
/// Presentation-only flat progress tone mapped onto calm semantic theme brushes.
/// </summary>
public enum TransferTone
{
    Muted,
    Accent,
    Success,
    Danger,
}

/// <summary>
/// Restrained presentation-only log line classification (errors and warnings only).
/// </summary>
public enum TerminalLineKind
{
    Default,
    Warning,
    Error,
}

/// <summary>
/// Presentation-only classified log line for the Activity Log monospace pane.
/// </summary>
public sealed record TerminalLogLine(
    string Text,
    TerminalLineKind Kind);

/// <summary>
/// Pure state &amp; formatting helpers shared by ViewModels and XAML converters.
/// Contains strictly presentation formatting (zero domain logic).
/// </summary>
public static class DisplayFormatters
{
    public static bool IsActiveState(JobState state) =>
        state is JobState.Preparing or JobState.Downloading or JobState.Processing;

    public static bool IsTerminalState(JobState state) =>
        state is JobState.Completed or JobState.Failed or JobState.Cancelled;

    /// <summary>
    /// <c>Item 2 of 4</c> for a known multi-item playlist, <c>Item 2</c> when its length is unknown.
    /// </summary>
    public static string? FormatItemLabel(JobSnapshot job)
    {
        if (job.PlaylistIndex is not { } index || index == 0)
        {
            return null;
        }

        if (job.PlaylistCount is { } count && count >= index)
        {
            return count > 1 ? $"Item {index} of {count}" : null;
        }

        return $"Item {index}";
    }

    /// <summary>
    /// Overall percentage shown by the readout, both progress bars and the taskbar
    /// (<c>null</c> = not measurable). Each entry of a known playlist gets the same share, and
    /// finished shares stay visible while a file is processed and the next entry is prepared.
    /// </summary>
    public static double? ResolveDisplayPercent(JobSnapshot job)
    {
        switch (job.State)
        {
            case JobState.Completed:
                return 100d;
            case JobState.Queued:
                return null;
        }

        double? itemPercent = job.Percent is { } p ? Math.Clamp(p, 0f, 100f) : null;
        if (job.PlaylistIndex is not { } index || job.PlaylistCount is not { } count ||
            count <= 1 || index == 0 || index > count)
        {
            return job.State is JobState.Preparing or JobState.Processing ? null : itemPercent;
        }

        var current = job.State == JobState.Processing ? 100d : itemPercent;
        if (index == 1 && current is null)
        {
            return null;
        }

        return Math.Min((((index - 1) * 100d) + (current ?? 0d)) / count, 99.9d);
    }

    public static string FormatDisplayTitle(JobSnapshot job)
    {
        if (!string.IsNullOrWhiteSpace(job.Title))
        {
            return job.Title!;
        }

        if (IsActiveState(job.State) && FormatItemLabel(job) is { } itemLabel)
        {
            return itemLabel;
        }

        return FormatFallbackTitle(job.OutputFiles, job.Url);
    }

    public static string FormatFallbackTitle(IReadOnlyList<string> outputFiles, string url)
    {
        var fileName = outputFiles.Count > 0 ? ExtractFileName(outputFiles[0]) : string.Empty;
        return string.IsNullOrWhiteSpace(fileName) ? url : fileName;
    }

    public static string FormatHeroPercent(JobSnapshot? job)
    {
        if (job is null)
        {
            return "—";
        }

        if (job.State == JobState.Completed)
        {
            return "100%";
        }

        if (ResolveDisplayPercent(job) is { } percent)
        {
            return $"{percent:0.0}%";
        }

        return job.State is JobState.Failed or JobState.Cancelled ? "—" : "…";
    }

    public static string FormatStatePill(JobState? state) =>
        state switch
        {
            null => "Idle",
            JobState.Queued => "Queued",
            JobState.Preparing => "Running",
            JobState.Downloading => "Running",
            JobState.Processing => "Running",
            JobState.Completed => "Done",
            JobState.Failed => "Error",
            JobState.Cancelled => "Cancelled",
            _ => "Idle",
        };

    public static string FormatRowStatusText(JobSnapshot job)
    {
        var percent = ResolveDisplayPercent(job);
        if (IsActiveState(job.State) && FormatItemLabel(job) is { } itemLabel)
        {
            // Round down so an unfinished playlist never reads 100%.
            return percent is { } overall ? $"{itemLabel} · {Math.Floor(overall):0}%" : itemLabel;
        }

        return job.State == JobState.Downloading && percent is { } p
            ? $"Downloading {p:0}%"
            : FormatRowStatusText(job.State);
    }

    public static string FormatRowStatusText(JobState state) =>
        state switch
        {
            JobState.Queued => "Queued",
            JobState.Preparing => "Preparing",
            JobState.Downloading => "Downloading",
            JobState.Processing => "Processing",
            JobState.Completed => "Completed",
            JobState.Failed => "Failed",
            JobState.Cancelled => "Cancelled",
            _ => "Idle",
        };

    public static string FormatPhaseLabel(JobSnapshot? job)
    {
        if (job is null)
        {
            return "Ready when you are.";
        }

        var phase = FormatPhase(job);
        return IsActiveState(job.State) && FormatItemLabel(job) is { } itemLabel
            ? $"{itemLabel} · {phase}"
            : phase;
    }

    private static string FormatPhase(JobSnapshot job)
    {
        // Size and speed already appear on the metadata line.
        if (job.State != JobState.Downloading && !string.IsNullOrWhiteSpace(job.StatusMessage))
        {
            return job.StatusMessage;
        }

        return job.State switch
        {
            JobState.Queued => "Waiting in queue...",
            JobState.Preparing => "Preparing...",
            JobState.Downloading => "Downloading",
            JobState.Processing => "Processing media...",
            JobState.Completed => "Completed",
            JobState.Cancelled => "Cancelled",
            JobState.Failed => string.IsNullOrWhiteSpace(job.Error) ? "Download failed" : job.Error!,
            _ => "Ready when you are.",
        };
    }

    public static string FormatMetaLine(JobSnapshot? job, string fallbackOutputDir)
    {
        if (job is null)
        {
            return string.IsNullOrWhiteSpace(fallbackOutputDir)
                ? "Select an output folder to begin."
                : $"Saving to {fallbackOutputDir}";
        }

        if (job.State == JobState.Downloading)
        {
            var parts = new List<string>(3);
            if (!string.IsNullOrWhiteSpace(job.TotalSize))
            {
                parts.Add(job.TotalSize!);
            }

            if (!string.IsNullOrWhiteSpace(job.Speed))
            {
                parts.Add(job.Speed!);
            }

            if (!string.IsNullOrWhiteSpace(job.Eta))
            {
                parts.Add($"ETA {job.Eta}");
            }

            if (parts.Count > 0)
            {
                return string.Join(" · ", parts);
            }
        }

        var dir = string.IsNullOrWhiteSpace(job.OutputDir) ? fallbackOutputDir : job.OutputDir;
        return string.IsNullOrWhiteSpace(dir) ? string.Empty : $"Saving to {dir}";
    }

    public static string FormatCompletedDestinationSummary(JobSnapshot? job, string fallbackOutputDir)
    {
        if (job is null)
        {
            return FormatMetaLine(null, fallbackOutputDir);
        }

        var dir = string.IsNullOrWhiteSpace(job.OutputDir) ? fallbackOutputDir : job.OutputDir;
        if (job.State == JobState.Completed)
        {
            if (job.OutputFiles.Count == 1)
            {
                var fileName = ExtractFileName(job.OutputFiles[0]);
                if (!string.IsNullOrWhiteSpace(fileName))
                {
                    return string.IsNullOrWhiteSpace(dir)
                        ? $"Saved {fileName}"
                        : $"Saved {fileName} to {dir}";
                }
            }
            else if (job.OutputFiles.Count > 1)
            {
                return string.IsNullOrWhiteSpace(dir)
                    ? $"Saved {job.OutputFiles.Count} files"
                    : $"Saved {job.OutputFiles.Count} files to {dir}";
            }

            return string.IsNullOrWhiteSpace(dir) ? "Saved" : $"Saved to {dir}";
        }

        return FormatMetaLine(job, fallbackOutputDir);
    }

    public static string FormatSidecarChipLabel(SidecarHealth health) =>
        health switch
        {
            SidecarHealth.Checking => "Tools: Checking",
            SidecarHealth.Ready => "Tools: Ready",
            SidecarHealth.Updating => "Tools: Updating",
            SidecarHealth.Degraded => "Tools Issue",
            SidecarHealth.Missing => "Tools Issue",
            _ => "Tools: Checking",
        };

    public static string FormatCompactSidecarLabel(SidecarHealth health) =>
        health switch
        {
            SidecarHealth.Checking => "Checking",
            SidecarHealth.Ready => "Ready",
            SidecarHealth.Updating => "Updating…",
            SidecarHealth.Degraded => "Tools Issue",
            SidecarHealth.Missing => "Tools Issue",
            _ => "Checking",
        };

    public static string FormatResolutionLabel(VideoResolution resolution) =>
        resolution switch
        {
            VideoResolution.P1080 => "1080p",
            VideoResolution.P720 => "720p",
            VideoResolution.P480 => "480p",
            _ => "1080p",
        };

    public static string FormatThemeLabel(ThemePreference theme) =>
        theme switch
        {
            ThemePreference.System => "System",
            ThemePreference.Light => "Light",
            ThemePreference.Dark => "Dark",
            _ => "System",
        };

    public static string ExtractFileName(string path)
    {
        if (string.IsNullOrWhiteSpace(path))
        {
            return string.Empty;
        }

        var trimmed = path.TrimEnd('\\', '/');
        var sepIndex = trimmed.LastIndexOfAny(['\\', '/']);
        return sepIndex >= 0 ? trimmed[(sepIndex + 1)..] : trimmed;
    }

    public static TransferTone ResolveProgressTone(JobSnapshot? job)
    {
        if (job is null)
        {
            return TransferTone.Muted;
        }

        return job.State switch
        {
            JobState.Preparing or JobState.Downloading or JobState.Processing => TransferTone.Accent,
            JobState.Completed => TransferTone.Success,
            JobState.Failed => TransferTone.Danger,
            _ => TransferTone.Muted,
        };
    }

    public static TerminalLineKind ClassifyTerminalLine(string line)
    {
        if (string.IsNullOrEmpty(line))
        {
            return TerminalLineKind.Default;
        }

        if (line.Contains("ERROR", StringComparison.Ordinal))
        {
            return TerminalLineKind.Error;
        }

        if (line.Contains("WARNING", StringComparison.Ordinal))
        {
            return TerminalLineKind.Warning;
        }

        return TerminalLineKind.Default;
    }
}
