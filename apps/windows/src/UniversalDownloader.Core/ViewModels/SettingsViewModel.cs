using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.ViewModels;

/// <summary>
/// ViewModel for the Settings dialog (General preferences + Sidecar Tools management).
/// All persistence and sidecar probes delegate strictly to <see cref="IDownloaderClient"/>.
/// </summary>
public sealed partial class SettingsViewModel : ObservableObject
{
    private readonly IDownloaderClient _client;
    private readonly IFilePickerService _filePicker;
    private readonly IThemeService _themeService;

    public IReadOnlyList<ThemePreference> ThemeOptions { get; } =
    [
        ThemePreference.System,
        ThemePreference.Light,
        ThemePreference.Dark,
    ];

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
    [NotifyPropertyChangedFor(nameof(ThemeIndex))]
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
    [NotifyPropertyChangedFor(nameof(IsYtDlpAvailable))]
    [NotifyPropertyChangedFor(nameof(IsYtDlpUserUpdated))]
    [NotifyPropertyChangedFor(nameof(YtDlpRawVersionText))]
    [NotifyPropertyChangedFor(nameof(YtDlpVersionText))]
    [NotifyPropertyChangedFor(nameof(YtDlpPathText))]
    [NotifyPropertyChangedFor(nameof(IsFfmpegAvailable))]
    [NotifyPropertyChangedFor(nameof(FfmpegRawVersionText))]
    [NotifyPropertyChangedFor(nameof(FfmpegVersionText))]
    [NotifyPropertyChangedFor(nameof(FfmpegPathText))]
    [NotifyPropertyChangedFor(nameof(IsDenoAvailable))]
    [NotifyPropertyChangedFor(nameof(DenoRawVersionText))]
    [NotifyPropertyChangedFor(nameof(DenoVersionText))]
    [NotifyPropertyChangedFor(nameof(DenoPathText))]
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

    public int ThemeIndex
    {
        get => Theme switch
        {
            ThemePreference.System => 0,
            ThemePreference.Light => 1,
            ThemePreference.Dark => 2,
            _ => 0,
        };
        set
        {
            if (value >= 0 && value < ThemeOptions.Count)
            {
                Theme = ThemeOptions[value];
            }
        }
    }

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

    public bool IsYtDlpAvailable => SidecarStatus.YtDlp.Available;
    public bool IsYtDlpUserUpdated => SidecarStatus.YtDlp.Available && SidecarStatus.YtDlp.IsUserUpdated;
    public string YtDlpRawVersionText => FormatToolRawVersion(SidecarStatus.YtDlp);
    public string YtDlpVersionText => FormatToolVersion(SidecarStatus.YtDlp);
    public string YtDlpPathText => FormatToolPath(SidecarStatus.YtDlp);

    public bool IsFfmpegAvailable => SidecarStatus.Ffmpeg.Available;
    public string FfmpegRawVersionText => FormatToolRawVersion(SidecarStatus.Ffmpeg);
    public string FfmpegVersionText => FormatToolVersion(SidecarStatus.Ffmpeg);
    public string FfmpegPathText => FormatToolPath(SidecarStatus.Ffmpeg);

    public bool IsDenoAvailable => SidecarStatus.Deno.Available;
    public string DenoRawVersionText => FormatToolRawVersion(SidecarStatus.Deno);
    public string DenoVersionText => FormatToolVersion(SidecarStatus.Deno);
    public string DenoPathText => FormatToolPath(SidecarStatus.Deno);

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

    [RelayCommand]
    public void SelectTheme(ThemePreference theme)
    {
        Theme = theme;
    }

    [RelayCommand]
    private async Task BrowseOutputDirAsync()
    {
        var picked = await _filePicker.PickFolderAsync(OutputDir);
        if (!string.IsNullOrWhiteSpace(picked))
        {
            OutputDir = picked;
        }
    }

    [RelayCommand]
    private void Save() => SaveSettings();

    public bool SaveSettings()
    {
        ClearFeedback();
        try
        {
            var saved = _client.UpdateSettings(BuildDto());
            ApplySettings(saved);
            _themeService.ApplyTheme(saved.Theme);
            FeedbackMessage = "Settings saved.";
            IsFeedbackError = false;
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

    private static string FormatToolRawVersion(ToolVersionInfo tool)
    {
        if (!tool.Available)
        {
            return "Missing";
        }

        return string.IsNullOrWhiteSpace(tool.Version) ? "Installed" : tool.Version!;
    }

    private static string FormatToolVersion(ToolVersionInfo tool)
    {
        if (!tool.Available)
        {
            return "Not found";
        }

        var version = string.IsNullOrWhiteSpace(tool.Version) ? "Installed" : tool.Version!;
        return tool.IsUserUpdated ? $"{version} (Updated)" : version;
    }

    private static string FormatToolPath(ToolVersionInfo tool) =>
        string.IsNullOrWhiteSpace(tool.ResolvedPath) ? "Unavailable" : tool.ResolvedPath!;

    private static SidecarStatusDto CreateCheckingStatus() =>
        new(
            Health: SidecarHealth.Checking,
            YtDlp: new ToolVersionInfo("yt-dlp", false, null, null, false),
            Ffmpeg: new ToolVersionInfo("ffmpeg", false, null, null, false),
            Deno: new ToolVersionInfo("deno", false, null, null, false),
            SummaryMessage: "Checking bundled tools...");
}
