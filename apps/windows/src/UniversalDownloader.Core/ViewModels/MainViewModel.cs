using System.Collections.ObjectModel;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.ViewModels;

/// <summary>
/// Primary window ViewModel implementing the shared UI/UX specification
/// (<c>docs/specs/UI_UX_SPEC.md</c>) while delegating 100% of domain logic to
/// <see cref="IDownloaderClient"/>.
/// </summary>
public sealed partial class MainViewModel : ObservableObject, IDisposable
{
    private const int MaxRetainedLogLines = 2000;
    private const uint DefaultHistoryLimit = 50;

    private readonly IDownloaderClient _client;
    private readonly IFilePickerService _filePicker;
    private readonly IExplorerService _explorer;
    private readonly ITaskbarProgressService _taskbar;
    private readonly INotificationService _notifications;
    private readonly IClipboardService _clipboard;
    private readonly IThemeService _themeService;

    private readonly Dictionary<string, JobSnapshot> _jobsById = new(StringComparer.Ordinal);
    private readonly List<string> _jobOrder = [];
    private readonly List<HistoryEntryDto> _historyEntries = [];

    private IReadOnlyList<TerminalLogLine> _activityLogLines = [];
    private AppSettingsDto _settings;
    private bool _suppressCookieSync;
    private bool _isDisposed;

    public SettingsViewModel Settings { get; }

    /// <summary>
    /// App self-update banner &amp; settings state (<c>docs/specs/APP_UPDATES.md</c> §5).
    /// </summary>
    public AppUpdateViewModel AppUpdate { get; }

    public ObservableCollection<BrowserInfo> SupportedBrowsers { get; } = [];

    public ObservableCollection<QueueItemViewModel> QueueAndHistoryItems { get; } = [];

    public ObservableCollection<QueueItemViewModel> FilteredQueueAndHistoryItems { get; } = [];

    public IReadOnlyList<VideoResolution> ResolutionOptions { get; } =
    [
        VideoResolution.P1080,
        VideoResolution.P720,
        VideoResolution.P480,
    ];

    // -------------------------------------------------------------------------
    // Hero Download Card State
    // -------------------------------------------------------------------------

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsYouTubeSelected))]
    [NotifyPropertyChangedFor(nameof(IsInstagramSelected))]
    [NotifyPropertyChangedFor(nameof(ShowYouTubeOptions))]
    [NotifyPropertyChangedFor(nameof(ShowResolutionPicker))]
    [NotifyPropertyChangedFor(nameof(UrlInputLabel))]
    [NotifyPropertyChangedFor(nameof(UrlInputPlaceholder))]
    [NotifyPropertyChangedFor(nameof(QuietUrlPlaceholder))]
    [NotifyPropertyChangedFor(nameof(PrimaryActionLabel))]
    private DownloadTarget _selectedTarget = DownloadTarget.YouTube;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasUrlText))]
    private string _url = string.Empty;

    [ObservableProperty]
    private bool _isDragOver;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasAutoSwitchHint))]
    private string? _autoSwitchHint;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsYouTubeVideoMode))]
    [NotifyPropertyChangedFor(nameof(IsYouTubeAudioMode))]
    [NotifyPropertyChangedFor(nameof(ShowResolutionPicker))]
    [NotifyPropertyChangedFor(nameof(PrimaryActionLabel))]
    private YouTubeMode _youTubeMode = YouTubeMode.Video;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ResolutionIndex))]
    [NotifyPropertyChangedFor(nameof(IsP1080Selected))]
    [NotifyPropertyChangedFor(nameof(IsP720Selected))]
    [NotifyPropertyChangedFor(nameof(IsP480Selected))]
    private VideoResolution _resolution = VideoResolution.P1080;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasAdvancedCookieOverride))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookieBadgeText))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookiesSummaryText))]
    [NotifyPropertyChangedFor(nameof(ShowSwitchToFirefoxAction))]
    private bool _useFirefoxCookies;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsAdvancedNone))]
    [NotifyPropertyChangedFor(nameof(IsAdvancedBrowser))]
    [NotifyPropertyChangedFor(nameof(IsAdvancedCookieFile))]
    [NotifyPropertyChangedFor(nameof(HasAdvancedCookieOverride))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookieBadgeText))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookiesSummaryText))]
    private AdvancedCookieSource _advancedCookieSource = AdvancedCookieSource.None;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasAdvancedCookieOverride))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookieBadgeText))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookiesSummaryText))]
    private BrowserInfo? _selectedBrowser;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(CookieFileDisplayText))]
    [NotifyPropertyChangedFor(nameof(HasAdvancedCookieOverride))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookieBadgeText))]
    [NotifyPropertyChangedFor(nameof(AdvancedCookiesSummaryText))]
    private string _cookieFilePath = string.Empty;

    [ObservableProperty]
    private bool _isAdvancedCookiesExpanded;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(MetaLineText))]
    [NotifyPropertyChangedFor(nameof(ReadyDestinationText))]
    [NotifyPropertyChangedFor(nameof(TransferMetadataLine))]
    private string _outputDir = string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasFormError))]
    private string? _formError;

    // -------------------------------------------------------------------------
    // Header / Tool Readiness / Theme State
    // -------------------------------------------------------------------------

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(SidecarChipLabel))]
    [NotifyPropertyChangedFor(nameof(CompactSidecarLabel))]
    [NotifyPropertyChangedFor(nameof(IsToolStatusHeaderVisible))]
    [NotifyPropertyChangedFor(nameof(HasSidecarIssue))]
    [NotifyPropertyChangedFor(nameof(IsSidecarUpdating))]
    [NotifyPropertyChangedFor(nameof(IsSidecarCheckingOrUpdating))]
    [NotifyPropertyChangedFor(nameof(IsSidecarReady))]
    private SidecarStatusDto _sidecarStatus;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ThemeLabel))]
    [NotifyPropertyChangedFor(nameof(ThemeIconGlyph))]
    [NotifyPropertyChangedFor(nameof(ThemeTooltipText))]
    private ThemePreference _currentTheme = ThemePreference.System;

    // -------------------------------------------------------------------------
    // Active Status & Progress Panel State
    // -------------------------------------------------------------------------

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasFocalJob))]
    [NotifyPropertyChangedFor(nameof(DisplayedJobState))]
    [NotifyPropertyChangedFor(nameof(DisplayedJobTitle))]
    [NotifyPropertyChangedFor(nameof(DisplayedJobUrl))]
    [NotifyPropertyChangedFor(nameof(StatusPhaseLabel))]
    [NotifyPropertyChangedFor(nameof(StatusPillLabel))]
    [NotifyPropertyChangedFor(nameof(HeroPercentText))]
    [NotifyPropertyChangedFor(nameof(IsIndeterminateProgress))]
    [NotifyPropertyChangedFor(nameof(ProgressBarValue))]
    [NotifyPropertyChangedFor(nameof(DisplayedProgressTone))]
    [NotifyPropertyChangedFor(nameof(TransferMetadataLine))]
    [NotifyPropertyChangedFor(nameof(MetaLineText))]
    [NotifyPropertyChangedFor(nameof(ShowErrorCallout))]
    [NotifyPropertyChangedFor(nameof(ErrorCalloutTitle))]
    [NotifyPropertyChangedFor(nameof(ErrorCalloutHint))]
    [NotifyPropertyChangedFor(nameof(ShowSwitchToFirefoxAction))]
    [NotifyPropertyChangedFor(nameof(CanCancelDisplayedJob))]
    [NotifyPropertyChangedFor(nameof(CanRevealDisplayedJob))]
    [NotifyPropertyChangedFor(nameof(CanRetryDisplayedJob))]
    [NotifyPropertyChangedFor(nameof(IsDisplayedJobActive))]
    private JobSnapshot? _displayedJob;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PrimaryActionLabel))]
    private bool _hasActiveJob;

    // -------------------------------------------------------------------------
    // Queue & Activity Log State
    // -------------------------------------------------------------------------

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(LogToggleLabel))]
    private bool _isLogExpanded;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(HasLogs))]
    private string _activityLogText = string.Empty;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(LogHeaderTitle))]
    private int _logLineCount;

    [ObservableProperty]
    private bool _hasQueueOrHistoryItems;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowFilteredEmptyState))]
    private bool _hasFilteredQueueItems;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsFilterAllSelected))]
    [NotifyPropertyChangedFor(nameof(IsFilterActiveSelected))]
    [NotifyPropertyChangedFor(nameof(IsFilterHistorySelected))]
    [NotifyPropertyChangedFor(nameof(EmptyQueueTitle))]
    private QueueFilter _selectedQueueFilter = QueueFilter.All;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(FilterAllLabel))]
    private int _totalItemCount;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(FilterActiveLabel))]
    [NotifyPropertyChangedFor(nameof(HasActiveOrQueuedItems))]
    [NotifyPropertyChangedFor(nameof(ActiveItemCountText))]
    [NotifyPropertyChangedFor(nameof(ShowClosedSidebarActiveBadge))]
    private int _activeItemCount;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ShowClosedSidebarActiveBadge))]
    private bool _isDownloadsSidebarOpen;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(FilterHistoryLabel))]
    private int _historyItemCount;

    [ObservableProperty]
    private bool _canClearFinished;

    [ObservableProperty]
    private bool _canClearFinishedJobs;

    [ObservableProperty]
    private bool _canClearHistory;

    [ObservableProperty]
    private string _queueHeaderTitle = "Queue & Recent";

    public MainViewModel(
        IDownloaderClient client,
        IFilePickerService filePicker,
        IExplorerService explorer,
        ITaskbarProgressService taskbar,
        INotificationService notifications,
        IClipboardService clipboard,
        IThemeService themeService,
        IAppUpdateHost? appUpdateHost = null)
    {
        _client = client;
        _filePicker = filePicker;
        _explorer = explorer;
        _taskbar = taskbar;
        _notifications = notifications;
        _clipboard = clipboard;
        _themeService = themeService;

        AppUpdate = new AppUpdateViewModel(client, appUpdateHost);
        Settings = new SettingsViewModel(client, filePicker, themeService, AppUpdate);

        _settings = new AppSettingsDto(
            OutputDir: string.Empty,
            Theme: ThemePreference.System,
            DefaultYouTubeMode: YouTubeMode.Video,
            DefaultYouTubeResolution: VideoResolution.P1080,
            DefaultUseFirefoxCookies: false,
            MaxConcurrentDownloads: 1,
            AutoCheckYtDlpUpdates: true,
            AutoDetectUrlTarget: true,
            AllowSystemBinaries: false,
            AutoCheckAppUpdates: true);

        _sidecarStatus = new SidecarStatusDto(
            Health: SidecarHealth.Checking,
            YtDlp: new ToolVersionInfo("yt-dlp", false, null, null, false),
            Ffmpeg: new ToolVersionInfo("ffmpeg", false, null, null, false),
            Deno: new ToolVersionInfo("deno", false, null, null, false),
            SummaryMessage: "Checking bundled tools...");

        _client.EventReceived += HandleEvent;
    }

    // -------------------------------------------------------------------------
    // Computed Presentation Properties
    // -------------------------------------------------------------------------

    public bool IsYouTubeSelected => SelectedTarget == DownloadTarget.YouTube;
    public bool IsInstagramSelected => SelectedTarget == DownloadTarget.Instagram;
    public bool ShowYouTubeOptions => SelectedTarget == DownloadTarget.YouTube;
    public bool IsYouTubeVideoMode => YouTubeMode == YouTubeMode.Video;
    public bool IsYouTubeAudioMode => YouTubeMode == YouTubeMode.AudioMp3;
    public bool ShowResolutionPicker => SelectedTarget == DownloadTarget.YouTube && YouTubeMode == YouTubeMode.Video;

    public bool IsP1080Selected => Resolution == VideoResolution.P1080;
    public bool IsP720Selected => Resolution == VideoResolution.P720;
    public bool IsP480Selected => Resolution == VideoResolution.P480;

    public int ResolutionIndex
    {
        get => Resolution switch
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
                Resolution = ResolutionOptions[value];
            }
        }
    }

    public string UrlInputLabel =>
        SelectedTarget == DownloadTarget.YouTube
            ? "Paste a YouTube link"
            : "Paste an Instagram link";

    public string UrlInputPlaceholder =>
        SelectedTarget == DownloadTarget.YouTube
            ? "https://youtube.com/watch?v=..."
            : "https://instagram.com/reel/...";

    public string QuietUrlPlaceholder =>
        SelectedTarget == DownloadTarget.YouTube
            ? "Paste a YouTube link..."
            : "Paste an Instagram link...";

    public bool HasUrlText => !string.IsNullOrWhiteSpace(Url);
    public bool HasAutoSwitchHint => !string.IsNullOrWhiteSpace(AutoSwitchHint);
    public bool HasFormError => !string.IsNullOrWhiteSpace(FormError);

    public bool IsAdvancedNone => AdvancedCookieSource == AdvancedCookieSource.None;
    public bool IsAdvancedBrowser => AdvancedCookieSource == AdvancedCookieSource.OtherBrowser;
    public bool IsAdvancedCookieFile => AdvancedCookieSource == AdvancedCookieSource.CookieFile;

    public bool HasAdvancedCookieOverride =>
        !UseFirefoxCookies &&
        ((AdvancedCookieSource == AdvancedCookieSource.OtherBrowser && SelectedBrowser is not null) ||
         (AdvancedCookieSource == AdvancedCookieSource.CookieFile && !string.IsNullOrWhiteSpace(CookieFilePath)));

    public string AdvancedCookieBadgeText
    {
        get
        {
            if (UseFirefoxCookies)
            {
                return string.Empty;
            }

            if (AdvancedCookieSource == AdvancedCookieSource.OtherBrowser && SelectedBrowser is not null)
            {
                return SelectedBrowser.DisplayName;
            }

            if (AdvancedCookieSource == AdvancedCookieSource.CookieFile && !string.IsNullOrWhiteSpace(CookieFilePath))
            {
                return "cookies.txt";
            }

            return string.Empty;
        }
    }

    public string AdvancedCookiesSummaryText =>
        HasAdvancedCookieOverride
            ? $"Advanced cookies · {AdvancedCookieBadgeText}"
            : "Advanced cookies";

    public string CookieFileDisplayText =>
        string.IsNullOrWhiteSpace(CookieFilePath) ? "No cookies.txt file selected" : CookieFilePath;

    public string PrimaryActionLabel
    {
        get
        {
            if (HasActiveJob)
            {
                return "Add to Queue";
            }

            if (SelectedTarget == DownloadTarget.YouTube && YouTubeMode == YouTubeMode.AudioMp3)
            {
                return "Download MP3";
            }

            return "Download";
        }
    }

    public string SidecarChipLabel => DisplayFormatters.FormatSidecarChipLabel(SidecarStatus.Health);
    public string CompactSidecarLabel => DisplayFormatters.FormatCompactSidecarLabel(SidecarStatus.Health);
    public bool IsToolStatusHeaderVisible =>
        SidecarStatus.Health is SidecarHealth.Updating or SidecarHealth.Degraded or SidecarHealth.Missing;
    public bool IsSidecarReady => SidecarStatus.Health == SidecarHealth.Ready;
    public bool IsSidecarUpdating => SidecarStatus.Health == SidecarHealth.Updating;
    public bool IsSidecarCheckingOrUpdating => SidecarStatus.Health is SidecarHealth.Checking or SidecarHealth.Updating;
    public bool HasSidecarIssue => SidecarStatus.Health is SidecarHealth.Degraded or SidecarHealth.Missing;

    public string ThemeLabel => DisplayFormatters.FormatThemeLabel(CurrentTheme);
    public string ThemeIconGlyph =>
        CurrentTheme switch
        {
            ThemePreference.Light => "\uE706",
            ThemePreference.Dark => "\uE708",
            _ => "\uE793",
        };

    public string ThemeTooltipText => $"Appearance: {ThemeLabel} (click to switch)";

    public bool HasFocalJob => DisplayedJob is not null;

    public JobState? DisplayedJobState => DisplayedJob?.State;

    public string DisplayedJobTitle =>
        DisplayedJob is { } job ? DisplayFormatters.FormatDisplayTitle(job) : string.Empty;

    public string DisplayedJobUrl => DisplayedJob?.Url ?? string.Empty;

    public string StatusPhaseLabel => DisplayFormatters.FormatPhaseLabel(DisplayedJob);
    public string StatusPillLabel => DisplayFormatters.FormatStatePill(DisplayedJob?.State);
    public string HeroPercentText => DisplayFormatters.FormatHeroPercent(DisplayedJob);

    public bool IsDisplayedJobActive =>
        DisplayedJob is { } job && DisplayFormatters.IsActiveState(job.State);

    public bool IsIndeterminateProgress =>
        DisplayedJob is { } job &&
        DisplayFormatters.IsActiveState(job.State) &&
        DisplayFormatters.ResolveDisplayPercent(job) is null;

    public double ProgressBarValue =>
        DisplayedJob is { } job ? DisplayFormatters.ResolveDisplayPercent(job) ?? 0d : 0d;

    public TransferTone DisplayedProgressTone => DisplayFormatters.ResolveProgressTone(DisplayedJob);

    public string TransferMetadataLine => DisplayFormatters.FormatCompletedDestinationSummary(DisplayedJob, OutputDir);

    public string ReadyDestinationText =>
        string.IsNullOrWhiteSpace(OutputDir)
            ? "Choose an output folder"
            : $"Saving to {OutputDir}";

    public string MetaLineText => DisplayFormatters.FormatMetaLine(DisplayedJob, OutputDir);

    public bool ShowErrorCallout =>
        DisplayedJob is { State: JobState.Failed } job &&
        (!string.IsNullOrWhiteSpace(job.Error) || !string.IsNullOrWhiteSpace(job.ErrorHint));

    public string ErrorCalloutTitle =>
        string.IsNullOrWhiteSpace(DisplayedJob?.Error)
            ? "Download failed"
            : DisplayedJob!.Error!;

    public string ErrorCalloutHint =>
        DisplayedJob?.ErrorHint ?? string.Empty;

    public bool ShowSwitchToFirefoxAction =>
        ShowErrorCallout &&
        !UseFirefoxCookies &&
        DisplayedJob?.ErrorHint is { } hint &&
        hint.Contains("Firefox", StringComparison.OrdinalIgnoreCase);

    public bool CanCancelDisplayedJob =>
        DisplayedJob is { } job &&
        (job.State == JobState.Queued || DisplayFormatters.IsActiveState(job.State));

    public bool CanRevealDisplayedJob =>
        DisplayedJob is { State: JobState.Completed };

    public bool CanRetryDisplayedJob =>
        DisplayedJob is { State: JobState.Failed or JobState.Cancelled };

    public bool IsFilterAllSelected => SelectedQueueFilter == QueueFilter.All;
    public bool IsFilterActiveSelected => SelectedQueueFilter == QueueFilter.Active;
    public bool IsFilterHistorySelected => SelectedQueueFilter == QueueFilter.History;

    public bool HasActiveOrQueuedItems => ActiveItemCount > 0;
    public bool ShowClosedSidebarActiveBadge => !IsDownloadsSidebarOpen && ActiveItemCount > 0;
    public string ActiveItemCountText => $"{ActiveItemCount}";
    public bool ShowFilteredEmptyState => !HasFilteredQueueItems;

    public string FilterAllLabel => TotalItemCount > 0 ? $"All {TotalItemCount}" : "All";
    public string FilterActiveLabel => ActiveItemCount > 0 ? $"Active {ActiveItemCount}" : "Active";
    public string FilterHistoryLabel => HistoryItemCount > 0 ? $"History {HistoryItemCount}" : "History";

    public string EmptyQueueTitle =>
        SelectedQueueFilter switch
        {
            QueueFilter.Active => "No active downloads",
            QueueFilter.History => "No history yet",
            _ => "No downloads yet",
        };

    public string LogToggleLabel => IsLogExpanded ? "Hide output" : "Show output";
    public bool HasLogs => !string.IsNullOrWhiteSpace(ActivityLogText);
    public string LogHeaderTitle => LogLineCount > 0 ? $"Activity Log ({LogLineCount})" : "Activity Log";
    public IReadOnlyList<TerminalLogLine> ActivityLogLines => _activityLogLines;

    // -------------------------------------------------------------------------
    // Lifecycle & Initialization
    // -------------------------------------------------------------------------

    /// <summary>
    /// Hydrates initial settings, supported browsers, sidecar status, jobs, and history from core.
    /// </summary>
    public void Initialize()
    {
        var settings = _client.GetSettings();
        ApplySettings(settings, applyDefaultsToForm: true);

        SupportedBrowsers.Clear();
        foreach (var browser in _client.SupportedBrowsers())
        {
            SupportedBrowsers.Add(browser);
        }

        SidecarStatus = _client.GetSidecarStatus();
        Settings.ApplySettings(settings);
        Settings.ApplySidecarStatus(SidecarStatus);

        SyncJobs(_client.ListJobs());
        ReloadHistory();

        AppUpdate.Initialize();
    }

    /// <summary>
    /// Starts core background app-update checks. Call once after the main window is shown.
    /// </summary>
    public void StartAutomaticAppUpdateChecks()
    {
        AppUpdate.StartAutomaticChecks();
    }

    public void Shutdown()
    {
        Dispose();
    }

    public void Dispose()
    {
        if (_isDisposed)
        {
            return;
        }

        _isDisposed = true;
        _client.EventReceived -= HandleEvent;
        _client.Shutdown();
    }

    // -------------------------------------------------------------------------
    // Property Change Hooks (Auto-Detect & Cookie Mutual Exclusivity)
    // -------------------------------------------------------------------------

    partial void OnUrlChanged(string value)
    {
        FormError = null;
        AutoSwitchHint = null;

        if (!_settings.AutoDetectUrlTarget || string.IsNullOrWhiteSpace(value))
        {
            return;
        }

        var detected = _client.DetectTarget(value);
        if (detected is { } target && target != SelectedTarget)
        {
            SelectedTarget = target;
            AutoSwitchHint = target == DownloadTarget.Instagram
                ? "Switched to Instagram"
                : "Switched to YouTube";
        }
    }

    partial void OnSelectedQueueFilterChanged(QueueFilter value)
    {
        ApplyQueueFilter();
    }

    partial void OnSelectedTargetChanged(DownloadTarget value)
    {
        FormError = null;
    }

    partial void OnUseFirefoxCookiesChanged(bool value)
    {
        if (_suppressCookieSync)
        {
            return;
        }

        if (value)
        {
            _suppressCookieSync = true;
            try
            {
                AdvancedCookieSource = AdvancedCookieSource.None;
                SelectedBrowser = null;
                CookieFilePath = string.Empty;
            }
            finally
            {
                _suppressCookieSync = false;
            }
        }

        FormError = null;
    }

    partial void OnAdvancedCookieSourceChanged(AdvancedCookieSource value)
    {
        if (_suppressCookieSync)
        {
            return;
        }

        if (value != AdvancedCookieSource.None)
        {
            _suppressCookieSync = true;
            try
            {
                UseFirefoxCookies = false;
                if (value == AdvancedCookieSource.OtherBrowser && SelectedBrowser is null)
                {
                    SelectedBrowser = SupportedBrowsers.FirstOrDefault(b => b.Detected && b.Kind != BrowserKind.Firefox)
                        ?? SupportedBrowsers.FirstOrDefault(b => b.Kind != BrowserKind.Firefox)
                        ?? SupportedBrowsers.FirstOrDefault();
                }
            }
            finally
            {
                _suppressCookieSync = false;
            }
        }

        FormError = null;
    }

    partial void OnSelectedBrowserChanged(BrowserInfo? value)
    {
        if (_suppressCookieSync || value is null)
        {
            return;
        }

        _suppressCookieSync = true;
        try
        {
            UseFirefoxCookies = false;
            AdvancedCookieSource = AdvancedCookieSource.OtherBrowser;
        }
        finally
        {
            _suppressCookieSync = false;
        }

        FormError = null;
    }

    partial void OnCookieFilePathChanged(string value)
    {
        if (_suppressCookieSync || string.IsNullOrWhiteSpace(value))
        {
            return;
        }

        _suppressCookieSync = true;
        try
        {
            UseFirefoxCookies = false;
            AdvancedCookieSource = AdvancedCookieSource.CookieFile;
        }
        finally
        {
            _suppressCookieSync = false;
        }

        FormError = null;
    }

    // -------------------------------------------------------------------------
    // Cookie Config Builder (Pure Mapping to FFI DTO)
    // -------------------------------------------------------------------------

    public CookieConfig BuildCookieConfig()
    {
        if (UseFirefoxCookies)
        {
            return new CookieConfig.FirefoxDefault();
        }

        return AdvancedCookieSource switch
        {
            AdvancedCookieSource.OtherBrowser when SelectedBrowser is not null =>
                new CookieConfig.Browser(SelectedBrowser.Kind),
            AdvancedCookieSource.CookieFile when !string.IsNullOrWhiteSpace(CookieFilePath) =>
                new CookieConfig.CookieFile(CookieFilePath.Trim()),
            _ => new CookieConfig.None(),
        };
    }

    // -------------------------------------------------------------------------
    // User Commands
    // -------------------------------------------------------------------------

    [RelayCommand]
    public void SelectTarget(DownloadTarget target)
    {
        AutoSwitchHint = null;
        SelectedTarget = target;
    }

    [RelayCommand]
    public void SelectYouTubeMode(YouTubeMode mode)
    {
        YouTubeMode = mode;
    }

    [RelayCommand]
    public void SelectResolution(VideoResolution resolution)
    {
        Resolution = resolution;
    }

    [RelayCommand]
    public void SelectQueueFilter(QueueFilter filter)
    {
        SelectedQueueFilter = filter;
    }

    [RelayCommand]
    public void ToggleAdvancedCookies()
    {
        IsAdvancedCookiesExpanded = !IsAdvancedCookiesExpanded;
    }

    public void AcceptDroppedText(string text)
    {
        if (string.IsNullOrWhiteSpace(text))
        {
            return;
        }

        Url = text.Trim();
    }

    [RelayCommand]
    private async Task PasteUrlAsync()
    {
        var text = await _clipboard.GetTextAsync();
        if (!string.IsNullOrWhiteSpace(text))
        {
            Url = text.Trim();
        }
    }

    [RelayCommand]
    private void ClearUrl()
    {
        Url = string.Empty;
        FormError = null;
        AutoSwitchHint = null;
    }

    [RelayCommand]
    private async Task BrowseOutputDirAsync()
    {
        var picked = await _filePicker.PickFolderAsync(OutputDir);
        if (string.IsNullOrWhiteSpace(picked))
        {
            return;
        }

        CommitOutputDir(picked);
    }

    [RelayCommand]
    public void CommitOutputDir(string? path = null)
    {
        var targetDir = (path ?? OutputDir).Trim();
        if (string.IsNullOrWhiteSpace(targetDir))
        {
            return;
        }

        try
        {
            var resolved = _client.SetOutputDir(targetDir);
            OutputDir = resolved;
            _settings = _settings with { OutputDir = resolved };
            FormError = null;
        }
        catch (DownloaderException ex)
        {
            FormError = ex.Message;
        }
    }

    [RelayCommand]
    private async Task BrowseCookieFileAsync()
    {
        var picked = await _filePicker.PickCookieFileAsync();
        if (!string.IsNullOrWhiteSpace(picked))
        {
            CookieFilePath = picked;
        }
    }

    [RelayCommand]
    private void ClearCookieFile()
    {
        _suppressCookieSync = true;
        try
        {
            CookieFilePath = string.Empty;
            if (AdvancedCookieSource == AdvancedCookieSource.CookieFile)
            {
                AdvancedCookieSource = AdvancedCookieSource.None;
            }
        }
        finally
        {
            _suppressCookieSync = false;
        }
    }

    [RelayCommand]
    public void StartDownload()
    {
        FormError = null;
        var trimmedDir = OutputDir.Trim();
        var request = new DownloadRequestDto(
            Target: SelectedTarget,
            Url: Url.Trim(),
            OutputDir: string.IsNullOrWhiteSpace(trimmedDir) ? null : trimmedDir,
            YouTubeMode: YouTubeMode,
            Resolution: Resolution,
            Cookies: BuildCookieConfig());

        try
        {
            var snapshot = _client.EnqueueDownload(request);
            UpsertJobSnapshot(snapshot, notifyCompletion: false);
            Url = string.Empty;
            AutoSwitchHint = null;
        }
        catch (DownloaderException ex)
        {
            FormError = ex.Message;
        }
    }

    [RelayCommand]
    public void CancelDisplayedJob()
    {
        if (DisplayedJob is null)
        {
            return;
        }

        CancelJobById(DisplayedJob.Id);
    }

    [RelayCommand]
    public void RevealDisplayedJob()
    {
        if (DisplayedJob is null)
        {
            return;
        }

        var primaryFile = DisplayedJob.OutputFiles.Count > 0 ? DisplayedJob.OutputFiles[0] : null;
        _explorer.RevealFileOrFolder(primaryFile, DisplayedJob.OutputDir);
    }

    [RelayCommand]
    public void RetryDisplayedJob()
    {
        if (DisplayedJob is null)
        {
            return;
        }

        RetryJobById(DisplayedJob.Id);
    }

    [RelayCommand]
    public void SwitchToFirefoxCookiesAndRetry()
    {
        UseFirefoxCookies = true;
        if (DisplayedJob is { } failedJob)
        {
            var request = new DownloadRequestDto(
                Target: failedJob.Target,
                Url: failedJob.Url,
                OutputDir: string.IsNullOrWhiteSpace(failedJob.OutputDir) ? null : failedJob.OutputDir,
                YouTubeMode: YouTubeMode,
                Resolution: Resolution,
                Cookies: new CookieConfig.FirefoxDefault());
            try
            {
                var snapshot = _client.EnqueueDownload(request);
                UpsertJobSnapshot(snapshot, notifyCompletion: false);
                FormError = null;
            }
            catch (DownloaderException ex)
            {
                FormError = ex.Message;
            }
        }
    }

    [RelayCommand]
    public void CancelItem(QueueItemViewModel? item)
    {
        if (item is null || item.IsHistoryEntry)
        {
            return;
        }

        CancelJobById(item.Id);
    }

    [RelayCommand]
    public void RevealItem(QueueItemViewModel? item)
    {
        if (item is null)
        {
            return;
        }

        _explorer.RevealFileOrFolder(item.PrimaryOutputFile, item.OutputDir);
    }

    [RelayCommand]
    public void CopyItemUrl(QueueItemViewModel? item)
    {
        if (item is null || string.IsNullOrWhiteSpace(item.Url))
        {
            return;
        }

        _clipboard.SetText(item.Url);
    }

    [RelayCommand]
    public void RetryItem(QueueItemViewModel? item)
    {
        if (item is null)
        {
            return;
        }

        if (item.IsHistoryEntry)
        {
            SelectedTarget = item.Target;
            Url = item.Url;
            FormError = null;
            return;
        }

        RetryJobById(item.Id);
    }

    [RelayCommand]
    public void RemoveItem(QueueItemViewModel? item)
    {
        if (item is null)
        {
            return;
        }

        try
        {
            if (item.IsHistoryEntry)
            {
                _client.DeleteHistoryEntry(item.Id);
                ReloadHistory();
            }
            else
            {
                _client.RemoveJob(item.Id);
                _jobsById.Remove(item.Id);
                _jobOrder.Remove(item.Id);
                RefreshDerivedQueueState();
            }
        }
        catch (DownloaderException ex)
        {
            FormError = ex.Message;
        }
    }

    [RelayCommand]
    public void ClearFinished()
    {
        _client.ClearFinishedJobs();
        try
        {
            _client.ClearHistory();
        }
        catch (DownloaderException)
        {
            // Keep UI responsive even if history store is unavailable.
        }

        SyncJobs(_client.ListJobs());
        ReloadHistory();
    }

    [RelayCommand]
    public void ClearFinishedJobsOnly()
    {
        _client.ClearFinishedJobs();
        SyncJobs(_client.ListJobs());
    }

    [RelayCommand]
    public void ClearHistoryOnly()
    {
        try
        {
            _client.ClearHistory();
        }
        catch (DownloaderException)
        {
            // Keep UI responsive even if history store is unavailable.
        }

        ReloadHistory();
    }

    [RelayCommand]
    public void ToggleLog()
    {
        IsLogExpanded = !IsLogExpanded;
    }

    [RelayCommand]
    public void ToggleDownloadsSidebar()
    {
        IsDownloadsSidebarOpen = !IsDownloadsSidebarOpen;
    }

    [RelayCommand]
    public void CopyLog()
    {
        if (!string.IsNullOrWhiteSpace(ActivityLogText))
        {
            _clipboard.SetText(ActivityLogText);
        }
    }

    [RelayCommand]
    public void CycleTheme()
    {
        var next = CurrentTheme switch
        {
            ThemePreference.System => ThemePreference.Light,
            ThemePreference.Light => ThemePreference.Dark,
            ThemePreference.Dark => ThemePreference.System,
            _ => ThemePreference.System,
        };

        var updatedSettings = _settings with { Theme = next };
        try
        {
            var saved = _client.UpdateSettings(updatedSettings);
            ApplySettings(saved, applyDefaultsToForm: false);
        }
        catch (DownloaderException ex)
        {
            FormError = ex.Message;
        }
    }

    // -------------------------------------------------------------------------
    // Core Event Processing (Always Invoked on UI Thread via CoreEventBridge)
    // -------------------------------------------------------------------------

    public void HandleEvent(DownloaderEvent @event)
    {
        switch (@event)
        {
            case DownloaderEvent.JobUpdated updated:
                UpsertJobSnapshot(updated.Job, notifyCompletion: true);
                break;

            case DownloaderEvent.JobLogAppended logEvent:
                AppendJobLog(logEvent.JobId, logEvent.Line);
                break;

            case DownloaderEvent.FileCommitted committed:
                AppendCommittedFile(committed.JobId, committed.FinalPath);
                break;

            case DownloaderEvent.QueueChanged queueChanged:
                SyncJobs(queueChanged.Jobs);
                break;

            case DownloaderEvent.SidecarStatusChanged sidecarChanged:
                SidecarStatus = sidecarChanged.Status;
                Settings.ApplySidecarStatus(sidecarChanged.Status);
                break;

            case DownloaderEvent.SettingsChanged settingsChanged:
                ApplySettings(settingsChanged.Settings, applyDefaultsToForm: false);
                Settings.ApplySettings(settingsChanged.Settings);
                break;

            case DownloaderEvent.HistoryChanged:
                ReloadHistory();
                break;

            case DownloaderEvent.AppUpdateStateChanged appUpdateChanged:
                AppUpdate.ApplyState(appUpdateChanged.State);
                break;
        }
    }

    // -------------------------------------------------------------------------
    // Internal Helpers
    // -------------------------------------------------------------------------

    private void CancelJobById(string jobId)
    {
        try
        {
            _client.CancelJob(jobId);
        }
        catch (DownloaderException ex)
        {
            FormError = ex.Message;
        }
    }

    private void RetryJobById(string jobId)
    {
        try
        {
            var retried = _client.RetryJob(jobId);
            UpsertJobSnapshot(retried, notifyCompletion: false);
            FormError = null;
        }
        catch (DownloaderException ex)
        {
            FormError = ex.Message;
        }
    }

    private void ApplySettings(AppSettingsDto settings, bool applyDefaultsToForm)
    {
        _settings = settings;
        OutputDir = settings.OutputDir;
        CurrentTheme = settings.Theme;
        _themeService.ApplyTheme(settings.Theme);

        if (applyDefaultsToForm)
        {
            YouTubeMode = settings.DefaultYouTubeMode;
            Resolution = settings.DefaultYouTubeResolution;
            UseFirefoxCookies = settings.DefaultUseFirefoxCookies;
        }
    }

    private void UpsertJobSnapshot(JobSnapshot snapshot, bool notifyCompletion)
    {
        var previousState = _jobsById.TryGetValue(snapshot.Id, out var existing)
            ? existing.State
            : (JobState?)null;

        _jobsById[snapshot.Id] = snapshot;
        if (!_jobOrder.Contains(snapshot.Id))
        {
            _jobOrder.Add(snapshot.Id);
        }

        RefreshDerivedQueueState();

        if (notifyCompletion && previousState != snapshot.State)
        {
            var displayTitle = !string.IsNullOrWhiteSpace(snapshot.Title)
                ? snapshot.Title!
                : snapshot.Url;

            if (snapshot.State == JobState.Completed)
            {
                var primaryFile = snapshot.OutputFiles.Count > 0 ? snapshot.OutputFiles[0] : null;
                _notifications.NotifyDownloadCompleted(displayTitle, primaryFile, snapshot.OutputDir);
            }
            else if (snapshot.State == JobState.Failed)
            {
                var summary = !string.IsNullOrWhiteSpace(snapshot.Error)
                    ? snapshot.Error!
                    : "Download failed.";
                _notifications.NotifyDownloadFailed(displayTitle, summary);
            }
        }
    }

    private void AppendJobLog(string jobId, string line)
    {
        if (!_jobsById.TryGetValue(jobId, out var snapshot))
        {
            return;
        }

        var updatedLogs = new List<string>(Math.Min(snapshot.Logs.Count + 1, MaxRetainedLogLines));
        var startIndex = snapshot.Logs.Count >= MaxRetainedLogLines
            ? snapshot.Logs.Count - MaxRetainedLogLines + 1
            : 0;
        for (var i = startIndex; i < snapshot.Logs.Count; i++)
        {
            updatedLogs.Add(snapshot.Logs[i]);
        }

        updatedLogs.Add(line);
        var updatedSnapshot = snapshot with { Logs = updatedLogs };
        _jobsById[jobId] = updatedSnapshot;

        if (DisplayedJob?.Id == jobId)
        {
            DisplayedJob = updatedSnapshot;
            UpdateActivityLogPresentation(updatedLogs);
        }
    }

    private void AppendCommittedFile(string jobId, string finalPath)
    {
        if (!_jobsById.TryGetValue(jobId, out var snapshot))
        {
            return;
        }

        if (snapshot.OutputFiles.Contains(finalPath, StringComparer.Ordinal))
        {
            return;
        }

        var updatedFiles = new List<string>(snapshot.OutputFiles.Count + 1);
        updatedFiles.AddRange(snapshot.OutputFiles);
        updatedFiles.Add(finalPath);

        _jobsById[jobId] = snapshot with { OutputFiles = updatedFiles };
        RefreshDerivedQueueState();
    }

    private void SyncJobs(IReadOnlyList<JobSnapshot> jobs)
    {
        _jobsById.Clear();
        _jobOrder.Clear();

        foreach (var job in jobs)
        {
            _jobsById[job.Id] = job;
            _jobOrder.Add(job.Id);
        }

        RefreshDerivedQueueState();
    }

    private void ReloadHistory()
    {
        _historyEntries.Clear();
        try
        {
            var entries = _client.ListHistory(DefaultHistoryLimit);
            _historyEntries.AddRange(entries);
        }
        catch (DownloaderException)
        {
            // History retrieval error shouldn't block active downloads.
        }

        RefreshDerivedQueueState();
    }

    private void RefreshDerivedQueueState()
    {
        var orderedJobs = _jobOrder
            .Where(_jobsById.ContainsKey)
            .Select(id => _jobsById[id])
            .ToList();

        HasActiveJob = orderedJobs.Any(j => DisplayFormatters.IsActiveState(j.State));

        // DisplayedJob priority: active job -> queued job -> most recently created/updated job
        JobSnapshot? nextDisplayed =
            orderedJobs.FirstOrDefault(j => DisplayFormatters.IsActiveState(j.State))
            ?? orderedJobs.FirstOrDefault(j => j.State == JobState.Queued)
            ?? orderedJobs.OrderByDescending(j => j.CreatedAtMs).FirstOrDefault();

        DisplayedJob = nextDisplayed;
        UpdateActivityLogPresentation(nextDisplayed?.Logs);

        UpdateTaskbarProgress(nextDisplayed);
        RebuildQueueAndHistoryCollection(orderedJobs);
    }

    private void UpdateActivityLogPresentation(IReadOnlyList<string>? logs)
    {
        if (logs is null || logs.Count == 0)
        {
            _activityLogLines = [];
            LogLineCount = 0;
            ActivityLogText = string.Empty;
            OnPropertyChanged(nameof(ActivityLogLines));
            return;
        }

        // Progress arrives up to 10 times a second and rarely brings new log lines.
        if (logs.SequenceEqual(_activityLogLines.Select(l => l.Text), StringComparer.Ordinal))
        {
            return;
        }

        var classified = new List<TerminalLogLine>(logs.Count);
        foreach (var log in logs)
        {
            classified.Add(new TerminalLogLine(log, DisplayFormatters.ClassifyTerminalLine(log)));
        }

        _activityLogLines = classified;
        LogLineCount = logs.Count;
        ActivityLogText = string.Join(Environment.NewLine, logs);
        OnPropertyChanged(nameof(ActivityLogLines));
    }

    private void UpdateTaskbarProgress(JobSnapshot? displayed)
    {
        if (displayed is null)
        {
            _taskbar.SetProgressState(TaskbarProgressState.NoProgress);
            return;
        }

        switch (displayed.State)
        {
            case JobState.Preparing:
            case JobState.Downloading:
            case JobState.Processing:
                if (DisplayFormatters.ResolveDisplayPercent(displayed) is { } percent)
                {
                    _taskbar.SetProgressState(TaskbarProgressState.Normal);
                    _taskbar.SetProgressValue((ulong)Math.Round(percent * 10d), 1000UL);
                }
                else
                {
                    _taskbar.SetProgressState(TaskbarProgressState.Indeterminate);
                }

                break;

            case JobState.Failed:
                _taskbar.SetProgressState(TaskbarProgressState.Error);
                _taskbar.SetProgressValue(100UL, 100UL);
                break;

            default:
                _taskbar.SetProgressState(TaskbarProgressState.NoProgress);
                break;
        }
    }

    private void RebuildQueueAndHistoryCollection(List<JobSnapshot> orderedJobs)
    {
        var activeIds = new HashSet<string>(orderedJobs.Select(j => j.Id), StringComparer.Ordinal);

        // Build desired sequence: active/queued jobs (newest first for terminal, FIFO for queued/active) + non-duplicate history.
        var desiredItems = new List<QueueItemViewModel>(orderedJobs.Count + _historyEntries.Count);

        var existingById = QueueAndHistoryItems.ToDictionary(i => i.Id, StringComparer.Ordinal);

        // 1. Active & queued jobs first (FIFO order)
        foreach (var job in orderedJobs.Where(j => !DisplayFormatters.IsTerminalState(j.State)))
        {
            desiredItems.Add(GetOrUpdateRow(job, existingById));
        }

        // 2. Terminal session jobs (newest first)
        foreach (var job in orderedJobs
                     .Where(j => DisplayFormatters.IsTerminalState(j.State))
                     .OrderByDescending(j => j.CreatedAtMs))
        {
            desiredItems.Add(GetOrUpdateRow(job, existingById));
        }

        // 3. Deduplicated persisted history entries (newest first from core)
        foreach (var history in _historyEntries)
        {
            if (activeIds.Contains(history.Id))
            {
                continue;
            }

            desiredItems.Add(
                existingById.TryGetValue(history.Id, out var row) && row.IsHistoryEntry
                    ? row
                    : new QueueItemViewModel(history));
        }

        SyncRows(QueueAndHistoryItems, desiredItems);

        TotalItemCount = QueueAndHistoryItems.Count;
        ActiveItemCount = QueueAndHistoryItems.Count(i => i.IsActiveOrQueued);
        HistoryItemCount = QueueAndHistoryItems.Count(i => !i.IsActiveOrQueued);

        HasQueueOrHistoryItems = QueueAndHistoryItems.Count > 0;
        CanClearFinishedJobs = QueueAndHistoryItems.Any(i => !i.IsHistoryEntry && i.CanRemove);
        CanClearHistory = _historyEntries.Count > 0;
        CanClearFinished = QueueAndHistoryItems.Any(i => i.CanRemove);
        QueueHeaderTitle = QueueAndHistoryItems.Count > 0
            ? $"Queue & Recent ({QueueAndHistoryItems.Count})"
            : "Queue & Recent";

        ApplyQueueFilter();
    }

    private void ApplyQueueFilter()
    {
        var included = QueueAndHistoryItems
            .Where(item => SelectedQueueFilter switch
            {
                QueueFilter.Active => item.IsActiveOrQueued,
                QueueFilter.History => !item.IsActiveOrQueued,
                _ => true,
            })
            .ToList();
        SyncRows(FilteredQueueAndHistoryItems, included);

        HasFilteredQueueItems = FilteredQueueAndHistoryItems.Count > 0;
    }

    /// <summary>
    /// Applies only the differences. Resetting the list on every progress update would recreate its
    /// rows and drop a click in progress, hover and keyboard focus.
    /// </summary>
    private static void SyncRows(
        ObservableCollection<QueueItemViewModel> rows,
        List<QueueItemViewModel> desired)
    {
        var kept = desired.ToHashSet();
        for (var i = rows.Count - 1; i >= 0; i--)
        {
            if (!kept.Contains(rows[i]))
            {
                rows.RemoveAt(i);
            }
        }

        for (var i = 0; i < desired.Count; i++)
        {
            if (i < rows.Count && ReferenceEquals(rows[i], desired[i]))
            {
                continue;
            }

            var current = rows.IndexOf(desired[i]);
            if (current >= 0)
            {
                rows.Move(current, i);
            }
            else
            {
                rows.Insert(i, desired[i]);
            }
        }
    }

    private static QueueItemViewModel GetOrUpdateRow(
        JobSnapshot job,
        Dictionary<string, QueueItemViewModel> existingById)
    {
        if (existingById.TryGetValue(job.Id, out var existing) && !existing.IsHistoryEntry)
        {
            existing.UpdateFromSnapshot(job);
            return existing;
        }

        return new QueueItemViewModel(job);
    }
}
