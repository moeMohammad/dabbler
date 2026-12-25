using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.ViewModels;

/// <summary>
/// One sidecar tool in the Settings Tools tab. Only yt-dlp updates itself, so only it sets IsUserUpdated.
/// </summary>
public sealed record ToolRow(
    string Name,
    bool IsAvailable,
    string VersionText,
    string PathText,
    bool IsUserUpdated);

/// <summary>
/// ViewModel for the Settings dialog (General preferences + Sidecar Tools management).
/// All persistence and sidecar probes delegate strictly to <see cref="IDownloaderClient"/>.
/// </summary>
public sealed partial class SettingsViewModel : ObservableObject
{
    private readonly IDownloaderClient _client;
    private readonly IFilePickerService _filePicker;
    private readonly IThemeService _themeService;

    public IReadOnlyList<YouTubeMode> YouTubeModeOptions { get; } =
    [
        YouTubeMode.Video,
        YouTubeMode.AudioMp3,
    ];

    public IReadOnlyList<VideoResolution> ResolutionOptions { get; } =
    [
        VideoResolution.P1080,
        VideoResolution.P720,
        VideoResolution.P480,
    ];

    [ObservableProperty]
    private string _outputDir = string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsSystemThemeSelected))]
    [NotifyPropertyChangedFor(nameof(IsLightThemeSelected))]
    [NotifyPropertyChangedFor(nameof(IsDarkThemeSelected))]
    private ThemePreference _theme = ThemePreference.System;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(DefaultYouTubeModeIndex))]
    private YouTubeMode _defaultYouTubeMode = YouTubeMode.Video;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(DefaultYouTubeResolutionIndex))]
    private VideoResolution _defaultYouTubeResolution = VideoResolution.P1080;

    [ObservableProperty]
    private bool _defaultUseFirefoxCookies;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(MaxConcurrentDownloadsValue))]
    private int _maxConcurrentDownloads = 1;

    [ObservableProperty]
    private bool _autoCheckYtDlpUpdates = true;

    [ObservableProperty]
    private bool _autoDetectUrlTarget = true;

    [ObservableProperty]
    private bool _allowSystemBinaries;

    [ObservableProperty]
    private bool _autoCheckAppUpdates = true;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(SidecarHealth))]
    [NotifyPropertyChangedFor(nameof(SidecarHealthLabel))]
    [NotifyPropertyChangedFor(nameof(IsUpdatingYtDlp))]
    [NotifyPropertyChangedFor(nameof(IsCheckingOrUpdatingSidecars))]
    [NotifyPropertyChangedFor(nameof(CanTriggerYtDlpUpdate))]
    [NotifyPropertyChangedFor(nameof(ToolRows))]
    private SidecarStatusDto _sidecarStatus;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasFeedback))]
    private string? _feedbackMessage;

    [ObservableProperty]
    private bool _isFeedbackError;

    [ObservableProperty]
    private int _selectedTabIndex;

    public SettingsViewModel(
        IDownloaderClient client,
        IFilePickerService filePicker,
        IThemeService themeService,
        AppUpdateViewModel? appUpdate = null)
    {
        _client = client;
        _filePicker = filePicker;
        _themeService = themeService;
        _sidecarStatus = CreateCheckingStatus();
        AppUpdate = appUpdate ?? new AppUpdateViewModel(client);
    }

    /// <summary>
    /// Shared app self-update state for the "App Updates" group (version, Check for Updates, status line).
    /// </summary>
    public AppUpdateViewModel AppUpdate { get; }

    public int DefaultYouTubeModeIndex
    {
        get => DefaultYouTubeMode switch
        {
            YouTubeMode.Video => 0,
            YouTubeMode.AudioMp3 => 1,
            _ => 0,
        };
        set
        {
            if (value >= 0 && value < YouTubeModeOptions.Count)
            {
                DefaultYouTubeMode = YouTubeModeOptions[value];
            }
        }
    }

    public int DefaultYouTubeResolutionIndex
    {
        get => DefaultYouTubeResolution switch
        {
            VideoResolution.P1080 => 0,
            VideoResolution.P720 => 1,
            VideoResolution.P480 => 2,
            _ => 0,
        };
        set
        {
            if (value >= 0 && value < ResolutionOptions.Count)
            {
                DefaultYouTubeResolution = ResolutionOptions[value];
            }
        }
    }

    public double MaxConcurrentDownloadsValue
    {
        get => MaxConcurrentDownloads;
        set
        {
            if (double.IsNaN(value) || double.IsInfinity(value))
            {
                return;
            }

            MaxConcurrentDownloads = Math.Clamp((int)Math.Round(value), 1, 3);
        }
    }

    public bool IsSystemThemeSelected => Theme == ThemePreference.System;
    public bool IsLightThemeSelected => Theme == ThemePreference.Light;
    public bool IsDarkThemeSelected => Theme == ThemePreference.Dark;

    public SidecarHealth SidecarHealth => SidecarStatus.Health;

    public string SidecarHealthLabel => DisplayFormatters.FormatSidecarChipLabel(SidecarStatus.Health);

    public bool IsUpdatingYtDlp => SidecarStatus.Health == SidecarHealth.Updating;

    public bool IsCheckingOrUpdatingSidecars => SidecarStatus.Health is SidecarHealth.Checking or SidecarHealth.Updating;

    public bool CanTriggerYtDlpUpdate => SidecarStatus.Health != SidecarHealth.Updating;

    public bool HasFeedback => !string.IsNullOrWhiteSpace(FeedbackMessage);

    public IReadOnlyList<ToolRow> ToolRows =>
    [
        CreateToolRow("yt-dlp", SidecarStatus.YtDlp) with
        {
            IsUserUpdated = SidecarStatus.YtDlp.Available && SidecarStatus.YtDlp.IsUserUpdated,
        },
        CreateToolRow("FFmpeg / FFprobe", SidecarStatus.Ffmpeg),
        CreateToolRow("Deno (YouTube EJS)", SidecarStatus.Deno),
    ];

    public void LoadFromClient()
    {
        ApplySettings(_client.GetSettings());
        ApplySidecarStatus(_client.GetSidecarStatus());
        ClearFeedback();
    }

    public void ApplySettings(AppSettingsDto settings)
    {
        OutputDir = settings.OutputDir;
        Theme = settings.Theme;
        DefaultYouTubeMode = settings.DefaultYouTubeMode;
        DefaultYouTubeResolution = settings.DefaultYouTubeResolution;
        DefaultUseFirefoxCookies = settings.DefaultUseFirefoxCookies;
        MaxConcurrentDownloads = Math.Clamp((int)settings.MaxConcurrentDownloads, 1, 3);
        AutoCheckYtDlpUpdates = settings.AutoCheckYtDlpUpdates;
        AutoDetectUrlTarget = settings.AutoDetectUrlTarget;
        AllowSystemBinaries = settings.AllowSystemBinaries;
        AutoCheckAppUpdates = settings.AutoCheckAppUpdates;
    }

    public void ApplySidecarStatus(SidecarStatusDto status)
    {
        if (IsUpdatingYtDlp && status.Health != SidecarHealth.Updating && !IsFeedbackError)
        {
            ClearFeedback();
        }

        SidecarStatus = status;
        UpdateYtDlpCommand.NotifyCanExecuteChanged();
    }

    public AppSettingsDto BuildDto() =>
        new(
            OutputDir: OutputDir.Trim(),
            Theme: Theme,
            DefaultYouTubeMode: DefaultYouTubeMode,
            DefaultYouTubeResolution: DefaultYouTubeResolution,
            DefaultUseFirefoxCookies: DefaultUseFirefoxCookies,
            MaxConcurrentDownloads: (byte)Math.Clamp(MaxConcurrentDownloads, 1, 3),
            AutoCheckYtDlpUpdates: AutoCheckYtDlpUpdates,
            AutoDetectUrlTarget: AutoDetectUrlTarget,
            AllowSystemBinaries: AllowSystemBinaries,
            AutoCheckAppUpdates: AutoCheckAppUpdates);

    public void SelectTheme(ThemePreference theme)
    {
        Theme = theme;
    }

    [RelayCommand]
    private async Task BrowseOutputDirAsync()
    {
        try
        {
            var picked = await _filePicker.PickFolderAsync(OutputDir);
            if (!string.IsNullOrWhiteSpace(picked))
            {
                OutputDir = picked;
            }
        }
        catch (DownloaderException ex)
        {
            FeedbackMessage = ex.Message;
            IsFeedbackError = true;
        }
    }

    public bool SaveSettings()
    {
        ClearFeedback();
        try
        {
            var saved = _client.UpdateSettings(BuildDto());
            ApplySettings(saved);
            _themeService.ApplyTheme(saved.Theme);
            return true;
        }
        catch (DownloaderException ex)
        {
            FeedbackMessage = ex.Message;
            IsFeedbackError = true;
            return false;
        }
    }

    [RelayCommand]
    private void RefreshSidecars()
    {
        ClearFeedback();
        _client.RefreshSidecars();
    }

    [RelayCommand(CanExecute = nameof(CanTriggerYtDlpUpdate))]
    private void UpdateYtDlp()
    {
        ClearFeedback();
        try
        {
            _client.TriggerYtDlpUpdate();
            FeedbackMessage = "Checking for yt-dlp updates...";
            IsFeedbackError = false;
        }
        catch (DownloaderException ex)
        {
            FeedbackMessage = ex.Message;
            IsFeedbackError = true;
        }
    }

    private void ClearFeedback()
    {
        FeedbackMessage = null;
        IsFeedbackError = false;
    }

    private static ToolRow CreateToolRow(string name, ToolVersionInfo tool) =>
        new(
            Name: name,
            IsAvailable: tool.Available,
            VersionText: !tool.Available ? "Missing"
                : string.IsNullOrWhiteSpace(tool.Version) ? "Installed"
                : tool.Version,
            PathText: string.IsNullOrWhiteSpace(tool.ResolvedPath) ? "Unavailable" : tool.ResolvedPath,
            IsUserUpdated: false);

    private static SidecarStatusDto CreateCheckingStatus() =>
        new(
            Health: SidecarHealth.Checking,
            YtDlp: new ToolVersionInfo("yt-dlp", false, null, null, false),
            Ffmpeg: new ToolVersionInfo("ffmpeg", false, null, null, false),
            Deno: new ToolVersionInfo("deno", false, null, null, false),
            SummaryMessage: "Checking bundled tools...");
}
