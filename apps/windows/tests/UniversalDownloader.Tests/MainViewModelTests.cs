using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using Xunit;

namespace UniversalDownloader.Tests;

public sealed class MainViewModelTests : IDisposable
{
    private readonly FakeDownloaderClient _client = new();
    private readonly FakeFilePickerService _filePicker = new();
    private readonly FakeExplorerService _explorer = new();
    private readonly FakeTaskbarProgressService _taskbar = new();
    private readonly FakeNotificationService _notifications = new();
    private readonly FakeClipboardService _clipboard = new();
    private readonly FakeThemeService _theme = new();

    public void Dispose() => _client.Dispose();

    private MainViewModel CreateInitializedViewModel()
    {
        var vm = new MainViewModel(
            _client,
            _filePicker,
            _explorer,
            _taskbar,
            _notifications,
            _clipboard,
            _theme);
        vm.Initialize();
        return vm;
    }

    [Fact]
    public void Initialize_LoadsSettingsBrowsersAndSidecarStatus()
    {
        _client.Settings = _client.Settings with
        {
            OutputDir = @"D:\Media",
            Theme = ThemePreference.Dark,
            DefaultYouTubeMode = YouTubeMode.AudioMp3,
            DefaultYouTubeResolution = VideoResolution.P720,
            DefaultUseFirefoxCookies = true,
        };

        using var vm = CreateInitializedViewModel();

        Assert.Equal(@"D:\Media", vm.OutputDir);
        Assert.Equal(ThemePreference.Dark, vm.CurrentTheme);
        Assert.Equal(YouTubeMode.AudioMp3, vm.YouTubeMode);
        Assert.Equal(VideoResolution.P720, vm.Resolution);
        Assert.True(vm.UseFirefoxCookies);
        Assert.Equal(4, vm.SupportedBrowsers.Count);
        Assert.Contains(ThemePreference.Dark, _theme.AppliedThemes);
    }

    [Fact]
    public void UrlAutoDetect_SwitchesTabsAndSetsHint_WhenEnabled()
    {
        using var vm = CreateInitializedViewModel();
        Assert.Equal(DownloadTarget.YouTube, vm.SelectedTarget);

        vm.Url = "https://www.instagram.com/reel/Cx12345/";

        Assert.Equal(DownloadTarget.Instagram, vm.SelectedTarget);
        Assert.Equal("Switched to Instagram", vm.AutoSwitchHint);
        Assert.True(vm.HasAutoSwitchHint);

        vm.Url = "https://youtu.be/dQw4w9WgXcQ";

        Assert.Equal(DownloadTarget.YouTube, vm.SelectedTarget);
        Assert.Equal("Switched to YouTube", vm.AutoSwitchHint);
    }

    [Fact]
    public void UrlAutoDetect_DoesNotSwitchTabs_WhenDisabledInSettings()
    {
        _client.Settings = _client.Settings with { AutoDetectUrlTarget = false };
        using var vm = CreateInitializedViewModel();

        vm.Url = "https://www.instagram.com/reel/Cx12345/";

        Assert.Equal(DownloadTarget.YouTube, vm.SelectedTarget);
        Assert.Null(vm.AutoSwitchHint);
    }

    [Fact]
    public void YouTubeModeAndResolution_HidesResolutionForMp3AndUpdatesCtaLabel()
    {
        using var vm = CreateInitializedViewModel();

        Assert.True(vm.ShowYouTubeOptions);
        Assert.True(vm.ShowResolutionPicker);
        Assert.Equal("Download", vm.PrimaryActionLabel);

        vm.SelectYouTubeMode(YouTubeMode.AudioMp3);

        Assert.True(vm.ShowYouTubeOptions);
        Assert.False(vm.ShowResolutionPicker);
        Assert.Equal("Download MP3", vm.PrimaryActionLabel);

        vm.SelectTarget(DownloadTarget.Instagram);

        Assert.False(vm.ShowYouTubeOptions);
        Assert.False(vm.ShowResolutionPicker);
        Assert.Equal("Download", vm.PrimaryActionLabel);
    }

    [Fact]
    public void PrimaryActionLabel_BecomesAddToQueue_WhileAnotherJobIsActive()
    {
        using var vm = CreateInitializedViewModel();

        var activeJob = CreateSnapshot("job-1", JobState.Downloading, percent: 45.5f);
        _client.Emit(new DownloaderEvent.JobUpdated(activeJob));

        Assert.True(vm.HasActiveJob);
        Assert.Equal("Add to Queue", vm.PrimaryActionLabel);

        var completedJob = activeJob with { State = JobState.Completed, Percent = 100f };
        _client.Emit(new DownloaderEvent.JobUpdated(completedJob));

        Assert.False(vm.HasActiveJob);
        Assert.Equal("Download", vm.PrimaryActionLabel);
    }

    [Fact]
    public void CookieMutualExclusivity_EnforcesSingleActiveSource()
    {
        using var vm = CreateInitializedViewModel();

        // Default: None
        Assert.IsType<CookieConfig.None>(vm.BuildCookieConfig());

        // Top-level Firefox checkbox
        vm.UseFirefoxCookies = true;
        Assert.IsType<CookieConfig.FirefoxDefault>(vm.BuildCookieConfig());

        // Switching to Other Browser unchecks Firefox cookies
        var chrome = vm.SupportedBrowsers.First(b => b.Kind == BrowserKind.Chrome);
        vm.SelectedBrowser = chrome;
        Assert.False(vm.UseFirefoxCookies);
        Assert.Equal(AdvancedCookieSource.OtherBrowser, vm.AdvancedCookieSource);
        var browserConfig = Assert.IsType<CookieConfig.Browser>(vm.BuildCookieConfig());
        Assert.Equal(BrowserKind.Chrome, browserConfig.BrowserKind);

        // Selecting a cookies.txt file switches source to CookieFile and keeps Firefox unchecked
        vm.CookieFilePath = @"C:\temp\cookies.txt";
        Assert.False(vm.UseFirefoxCookies);
        Assert.Equal(AdvancedCookieSource.CookieFile, vm.AdvancedCookieSource);
        var fileConfig = Assert.IsType<CookieConfig.CookieFile>(vm.BuildCookieConfig());
        Assert.Equal(@"C:\temp\cookies.txt", fileConfig.Path);

        // Re-checking Firefox cookies clears Advanced selection back to None
        vm.UseFirefoxCookies = true;
        Assert.Equal(AdvancedCookieSource.None, vm.AdvancedCookieSource);
        Assert.Null(vm.SelectedBrowser);
        Assert.Equal(string.Empty, vm.CookieFilePath);
        Assert.IsType<CookieConfig.FirefoxDefault>(vm.BuildCookieConfig());
    }

    [Fact]
    public void StartDownload_EnqueuesRequestAndClearsUrlOnSuccess()
    {
        using var vm = CreateInitializedViewModel();
        vm.Url = "https://www.youtube.com/watch?v=abc123";
        vm.YouTubeMode = YouTubeMode.Video;
        vm.Resolution = VideoResolution.P720;
        vm.UseFirefoxCookies = true;

        vm.StartDownload();

        Assert.Single(_client.EnqueuedRequests);
        var req = _client.EnqueuedRequests[0];
        Assert.Equal(DownloadTarget.YouTube, req.Target);
        Assert.Equal("https://www.youtube.com/watch?v=abc123", req.Url);
        Assert.Equal(VideoResolution.P720, req.Resolution);
        Assert.IsType<CookieConfig.FirefoxDefault>(req.Cookies);
        Assert.Equal(string.Empty, vm.Url);
        Assert.Null(vm.FormError);
    }

    [Fact]
    public void StartDownload_SurfacesInlineFormError_OnDownloaderException()
    {
        _client.EnqueueException = new DownloaderException(
            DownloaderErrorKind.InvalidUrl,
            "Enter a valid YouTube link.");

        using var vm = CreateInitializedViewModel();
        vm.Url = "https://example.com/not-youtube";

        vm.StartDownload();

        Assert.True(vm.HasFormError);
        Assert.Equal("Enter a valid YouTube link.", vm.FormError);
        Assert.Equal("https://example.com/not-youtube", vm.Url);
    }

    [Fact]
    public void StartDownload_CookieFileModeWithoutAFile_DoesNotFallBackToNoCookies()
    {
        using var vm = CreateInitializedViewModel();
        vm.Url = "https://www.instagram.com/p/private123/";
        vm.AdvancedCookieSource = AdvancedCookieSource.CookieFile;

        vm.StartDownload();

        var request = Assert.Single(_client.EnqueuedRequests);
        Assert.Equal(new CookieConfig.CookieFile(string.Empty), request.Cookies);
    }

    [Fact]
    public void JobEvents_UpdateProgressTaskbarLogsAndNotifications()
    {
        using var vm = CreateInitializedViewModel();

        // Preparing -> Indeterminate taskbar
        var preparing = CreateSnapshot("j1", JobState.Preparing, statusMessage: "Preparing...");
        _client.Emit(new DownloaderEvent.JobUpdated(preparing));
        Assert.True(vm.IsIndeterminateProgress);
        Assert.Equal("…", vm.HeroPercentText);
        Assert.Equal(TaskbarProgressState.Indeterminate, _taskbar.LastState);

        // Downloading -> Determinate taskbar + tabular percent + meta line
        var downloading = preparing with
        {
            State = JobState.Downloading,
            StatusMessage = "Downloading video",
            Percent = 64.2f,
            TotalSize = "42.8MiB",
            Speed = "3.4MiB/s",
            Eta = "00:12",
            PlaylistIndex = 2,
            PlaylistCount = 5,
        };
        _client.Emit(new DownloaderEvent.JobUpdated(downloading));

        Assert.False(vm.IsIndeterminateProgress);
        Assert.Equal("32.8%", vm.HeroPercentText);
        Assert.Equal("Item 2 of 5 · Downloading", vm.StatusPhaseLabel);
        Assert.Equal(TaskbarProgressState.Normal, _taskbar.LastState);
        Assert.Equal(328UL, _taskbar.LastCompleted);
        Assert.Equal(1000UL, _taskbar.LastTotal);

        // Appended logs + committed file
        _client.Emit(new DownloaderEvent.JobLogAppended("j1", "[download] 64.2% of 42.8MiB"));
        _client.Emit(new DownloaderEvent.FileCommitted("j1", @"C:\Users\Tester\Downloads\clip.mp4"));
        Assert.Contains("[download] 64.2%", vm.ActivityLogText);
        Assert.True(vm.HasLogs);

        // Completion -> Toast fired once + Reveal enabled + NoProgress taskbar
        var completed = downloading with
        {
            State = JobState.Completed,
            Percent = 100f,
            StatusMessage = "Completed",
            OutputFiles = [@"C:\Users\Tester\Downloads\clip.mp4"],
        };
        _client.Emit(new DownloaderEvent.JobUpdated(completed));

        Assert.Equal("100%", vm.HeroPercentText);
        Assert.True(vm.CanRevealDisplayedJob);
        Assert.Equal(TaskbarProgressState.NoProgress, _taskbar.LastState);
        Assert.Single(_notifications.Completed);

        vm.RevealDisplayedJob();
        Assert.Single(_explorer.Calls);
        Assert.Equal(@"C:\Users\Tester\Downloads\clip.mp4", _explorer.Calls[0].FilePath);
    }

    /// <summary>Checks that the card, Downloads row and taskbar agree; <c>null</c> = indeterminate.</summary>
    private void AssertProgress(MainViewModel vm, string title, string percentText, double? percent, string rowStatus)
    {
        var row = vm.QueueAndHistoryItems[0];
        Assert.Equal(title, vm.DisplayedJobTitle);
        Assert.Equal(title, row.DisplayTitle);
        Assert.Equal(percentText, vm.HeroPercentText);
        Assert.Equal(rowStatus, row.RowStatusText);
        Assert.Equal(percent is null, vm.IsIndeterminateProgress);
        Assert.Equal(percent is null, row.IsRowProgressIndeterminate);
        Assert.Equal(percent ?? 0d, vm.ProgressBarValue, 3);
        Assert.Equal(percent ?? 0d, row.RowProgressValue, 3);
        if (!row.IsActive)
        {
            Assert.Equal(TaskbarProgressState.NoProgress, _taskbar.LastState);
        }
        else if (percent is { } p)
        {
            Assert.Equal(TaskbarProgressState.Normal, _taskbar.LastState);
            Assert.Equal((ulong)Math.Round(p * 10d), _taskbar.LastCompleted);
            Assert.Equal(1000UL, _taskbar.LastTotal);
        }
        else
        {
            Assert.Equal(TaskbarProgressState.Indeterminate, _taskbar.LastState);
        }
    }

    [Fact]
    public void Playlist_TitleAndOverallProgressFollowTheCurrentItem()
    {
        using var vm = CreateInitializedViewModel();
        void Emit(JobSnapshot snapshot) => _client.Emit(new DownloaderEvent.JobUpdated(snapshot));

        var job = CreateSnapshot("pl", JobState.Preparing, statusMessage: "Preparing…") with
        {
            Title = "First",
            PlaylistIndex = 1,
            PlaylistCount = 2,
        };
        Emit(job);
        AssertProgress(vm, "First", "…", null, "Item 1 of 2");

        job = job with
        {
            State = JobState.Downloading,
            StatusMessage = "Downloading: 40.0% of 10MiB at 1MiB/s",
            Percent = 40f,
        };
        Emit(job);
        AssertProgress(vm, "First", "20.0%", 20d, "Item 1 of 2 · 20%");
        Assert.Equal("Item 1 of 2 · Downloading", vm.StatusPhaseLabel);

        // Merging or converting holds the finished share.
        job = job with { State = JobState.Processing, StatusMessage = "Merging video and audio..." };
        Emit(job);
        AssertProgress(vm, "First", "50.0%", 50d, "Item 1 of 2 · 50%");
        Assert.Equal("Item 1 of 2 · Merging video and audio...", vm.StatusPhaseLabel);

        // The next item replaces the title before any transfer, even with a file saved already.
        job = job with
        {
            Title = null,
            State = JobState.Preparing,
            StatusMessage = "Preparing…",
            Percent = null,
            PlaylistIndex = 2,
            OutputFiles = [@"C:\Users\Tester\Downloads\First.mp4"],
        };
        Emit(job);
        AssertProgress(vm, "Item 2 of 2", "50.0%", 50d, "Item 2 of 2 · 50%");

        job = job with { Title = "Second", State = JobState.Downloading, Percent = 30f };
        Emit(job);
        AssertProgress(vm, "Second", "65.0%", 65d, "Item 2 of 2 · 65%");

        // Never 100% before the whole playlist is done.
        job = job with { State = JobState.Processing };
        Emit(job);
        AssertProgress(vm, "Second", "99.9%", 99.9d, "Item 2 of 2 · 99%");

        Emit(job with { State = JobState.Completed, Percent = 100f });
        AssertProgress(vm, "Second", "100%", 100d, "Completed");
        Assert.False(vm.QueueAndHistoryItems[0].ShowRowProgress);
    }

    [Theory]
    [InlineData(3u, null, "Item 3 · 32%", "Item 3 · Downloading", "Item 3")]
    [InlineData(1u, 1u, "Downloading 32%", "Downloading", "Processing")]
    [InlineData(null, null, "Downloading 32%", "Downloading", "Processing")]
    public void UnknownPlaylistLengthAndSingleFiles_UseItemProgress(
        uint? index, uint? count, string rowStatus, string phase, string processingRowStatus)
    {
        using var vm = CreateInitializedViewModel();
        var job = CreateSnapshot("one", JobState.Downloading, percent: 32f) with
        {
            Title = "Clip",
            PlaylistIndex = index,
            PlaylistCount = count,
        };
        _client.Emit(new DownloaderEvent.JobUpdated(job));
        AssertProgress(vm, "Clip", "32.0%", 32d, rowStatus);
        Assert.Equal(phase, vm.StatusPhaseLabel);

        _client.Emit(new DownloaderEvent.JobUpdated(job with { State = JobState.Processing }));
        AssertProgress(vm, "Clip", "…", null, processingRowStatus);
    }

    [Fact]
    public void CancelledPlaylist_KeepsOverallProgressAndRetryStartsClean()
    {
        using var vm = CreateInitializedViewModel();
        var job = CreateSnapshot("pl", JobState.Cancelled, percent: 20f, statusMessage: "Cancelled") with
        {
            Title = "Third",
            PlaylistIndex = 3,
            PlaylistCount = 4,
        };
        _client.Emit(new DownloaderEvent.JobUpdated(job));
        AssertProgress(vm, "Third", "55.0%", 55d, "Cancelled");
        Assert.Equal("Cancelled", vm.StatusPhaseLabel);

        _client.Emit(new DownloaderEvent.JobUpdated(CreateSnapshot("pl", JobState.Queued)));
        Assert.Equal("…", vm.HeroPercentText);
        Assert.Equal(0d, vm.ProgressBarValue);
        Assert.False(vm.IsIndeterminateProgress);
        Assert.Equal("Queued", vm.QueueAndHistoryItems[0].RowStatusText);
    }

    [Fact]
    public void ProgressUpdates_KeepDownloadsRowsAndLogInPlace()
    {
        _client.History.Add(new HistoryEntryDto(
            Id: "h-1",
            Target: DownloadTarget.YouTube,
            Url: "https://youtube.com/watch?v=h1",
            Title: "Older",
            FormatSummary: "MP4 1080p",
            OutputDir: @"C:\Downloads",
            OutputFiles: [@"C:\Downloads\older.mp4"],
            State: JobState.Completed,
            ErrorMessage: null,
            UsedCookies: false,
            CreatedAtMs: 50,
            FinishedAtMs: 80));
        using var vm = CreateInitializedViewModel();
        var first = CreateSnapshot("a", JobState.Downloading, percent: 10f) with { CreatedAtMs = 100, Logs = ["line 1"] };
        var second = CreateSnapshot("b", JobState.Queued) with { CreatedAtMs = 200 };
        _client.Emit(new DownloaderEvent.QueueChanged([first, second]));

        var rows = vm.FilteredQueueAndHistoryItems.ToArray();
        Assert.Equal(["a", "b", "h-1"], rows.Select(r => r.Id));
        var listChanges = 0;
        var logChanges = 0;
        vm.QueueAndHistoryItems.CollectionChanged += (_, _) => listChanges++;
        vm.FilteredQueueAndHistoryItems.CollectionChanged += (_, _) => listChanges++;
        vm.PropertyChanged += (_, e) => logChanges += e.PropertyName == nameof(vm.ActivityLogLines) ? 1 : 0;

        _client.Emit(new DownloaderEvent.JobUpdated(first with { Percent = 20f }));
        _client.Emit(new DownloaderEvent.JobUpdated(first with { State = JobState.Processing }));
        Assert.Equal(0, listChanges);
        Assert.Equal(0, logChanges);

        // Finishing the first job moves the existing rows instead of recreating them.
        _client.Emit(new DownloaderEvent.JobUpdated(first with { State = JobState.Completed }));
        Assert.True(listChanges > 0);
        Assert.Equal([rows[1], rows[0], rows[2]], vm.FilteredQueueAndHistoryItems);

        vm.SelectQueueFilter(QueueFilter.Active);
        Assert.Equal([rows[1]], vm.FilteredQueueAndHistoryItems);
        vm.SelectQueueFilter(QueueFilter.All);
        Assert.Equal([rows[1], rows[0], rows[2]], vm.FilteredQueueAndHistoryItems);
    }

    [Fact]
    public void FailedJobWithDpapiHint_ShowsErrorCalloutAndSwitchToFirefoxAction()
    {
        using var vm = CreateInitializedViewModel();

        var failed = CreateSnapshot(
            "j-fail",
            JobState.Failed,
            error: "Could not copy Chrome cookie database",
            errorHint: "Chrome encrypts/locks cookies on Windows. Switch to Firefox cookies or export cookies.txt.");

        _client.Emit(new DownloaderEvent.JobUpdated(failed));

        Assert.True(vm.ShowErrorCallout);
        Assert.Equal("Could not copy Chrome cookie database", vm.ErrorCalloutTitle);
        Assert.Contains("Firefox", vm.ErrorCalloutHint);
        Assert.True(vm.ShowSwitchToFirefoxAction);
        vm.UseFirefoxCookies = true;
        Assert.True(vm.ShowSwitchToFirefoxAction);
        Assert.Equal(TaskbarProgressState.Error, _taskbar.LastState);
        Assert.Single(_notifications.Failed);

        vm.SwitchToFirefoxCookiesAndRetry();

        Assert.True(vm.UseFirefoxCookies);
        Assert.Single(_client.EnqueuedRequests);
        Assert.IsType<CookieConfig.FirefoxDefault>(_client.EnqueuedRequests[0].Cookies);
    }

    [Theory]
    [InlineData("MP3 192k", YouTubeMode.AudioMp3, null)]
    [InlineData("MP4 1080p", YouTubeMode.Video, VideoResolution.P1080)]
    [InlineData("MP4 720p", YouTubeMode.Video, VideoResolution.P720)]
    [InlineData("MP4 480p", YouTubeMode.Video, VideoResolution.P480)]
    public void SwitchToFirefoxCookiesAndRetry_KeepsTheFailedJobsFormat(
        string formatSummary,
        YouTubeMode expectedMode,
        VideoResolution? expectedResolution)
    {
        using var vm = CreateInitializedViewModel();
        _client.Emit(new DownloaderEvent.JobUpdated(
            CreateSnapshot("j-fail", JobState.Failed) with { FormatSummary = formatSummary }));

        // The form moved on to a different format after the job was queued.
        vm.YouTubeMode = expectedMode == YouTubeMode.Video ? YouTubeMode.AudioMp3 : YouTubeMode.Video;
        vm.Resolution = expectedResolution == VideoResolution.P480 ? VideoResolution.P1080 : VideoResolution.P480;

        vm.SwitchToFirefoxCookiesAndRetry();

        var request = Assert.Single(_client.EnqueuedRequests);
        Assert.Equal("https://www.youtube.com/watch?v=test123", request.Url);
        Assert.Equal(expectedMode, request.YouTubeMode);
        if (expectedResolution is not null)
        {
            Assert.Equal(expectedResolution, request.Resolution);
        }
    }

    [Fact]
    public void QueueAndHistory_DeduplicatesByIdAndTracksRowCapabilities()
    {
        _client.History.Add(new HistoryEntryDto(
            Id: "j-active",
            Target: DownloadTarget.YouTube,
            Url: "https://youtube.com/watch?v=1",
            Title: "Active Duplicate",
            FormatSummary: "MP4 1080p",
            OutputDir: @"C:\Downloads",
            OutputFiles: [@"C:\Downloads\a.mp4"],
            State: JobState.Completed,
            ErrorMessage: null,
            UsedCookies: false,
            CreatedAtMs: 100,
            FinishedAtMs: 200));
        _client.History.Add(new HistoryEntryDto(
            Id: "h-old",
            Target: DownloadTarget.Instagram,
            Url: "https://instagram.com/reel/abc/",
            Title: null,
            FormatSummary: "Instagram Media",
            OutputDir: @"C:\Downloads",
            OutputFiles: [@"C:\Downloads\creator_abc.mp4"],
            State: JobState.Completed,
            ErrorMessage: null,
            UsedCookies: true,
            CreatedAtMs: 50,
            FinishedAtMs: 80));

        using var vm = CreateInitializedViewModel();
        _client.Emit(new DownloaderEvent.QueueChanged([CreateSnapshot("j-active", JobState.Queued)]));

        Assert.Equal(2, vm.QueueAndHistoryItems.Count);

        var queuedRow = vm.QueueAndHistoryItems[0];
        Assert.Equal("j-active", queuedRow.Id);
        Assert.True(queuedRow.CanCancel);
        Assert.False(queuedRow.CanReveal);

        var historyRow = vm.QueueAndHistoryItems[1];
        Assert.Equal("h-old", historyRow.Id);
        Assert.Equal("creator_abc.mp4", historyRow.DisplayTitle);
        Assert.True(historyRow.CanReveal);
        Assert.True(historyRow.CanRemove);
        Assert.False(historyRow.CanCancel);
    }

    [Fact]
    public void CycleTheme_PersistsThroughClientAndAppliesToThemeService()
    {
        using var vm = CreateInitializedViewModel();
        Assert.Equal(ThemePreference.System, vm.CurrentTheme);

        vm.CycleTheme();
        Assert.Equal(ThemePreference.Light, vm.CurrentTheme);
        Assert.Equal(ThemePreference.Light, _client.Settings.Theme);

        vm.CycleTheme();
        Assert.Equal(ThemePreference.Dark, vm.CurrentTheme);

        vm.CycleTheme();
        Assert.Equal(ThemePreference.System, vm.CurrentTheme);
    }

    [Fact]
    public void Shutdown_InvokesClientShutdownOnceAndStopsProcessingEvents()
    {
        var vm = CreateInitializedViewModel();
        vm.Shutdown();
        vm.Shutdown();

        Assert.Equal(1, _client.ShutdownCalls);

        _client.Emit(new DownloaderEvent.JobUpdated(CreateSnapshot("after-close", JobState.Downloading)));
        Assert.Null(vm.DisplayedJob);
    }

    [Fact]
    public void JobLogAppended_EnforcesRingBufferCapOf2000Lines()
    {
        using var vm = CreateInitializedViewModel();
        var initialLogs = Enumerable.Range(1, 2000).Select(i => $"line {i}").ToList();
        var job = CreateSnapshot("j-logs", JobState.Downloading) with { Logs = initialLogs };
        _client.Emit(new DownloaderEvent.JobUpdated(job));

        _client.Emit(new DownloaderEvent.JobLogAppended("j-logs", "line 2001"));

        Assert.NotNull(vm.DisplayedJob);
        Assert.Equal(2000, vm.DisplayedJob!.Logs.Count);
        Assert.Equal("line 2", vm.DisplayedJob.Logs[0]);
        Assert.Equal("line 2001", vm.DisplayedJob.Logs[^1]);
    }

    [Fact]
    public void DisplayFormatters_FormatsStatesPercentsAndLabelsConsistently()
    {
        Assert.Equal("—", DisplayFormatters.FormatHeroPercent(null));
        Assert.Equal("Ready when you are.", DisplayFormatters.FormatPhaseLabel(null));
        Assert.Equal("Saving to C:\\Downloads", DisplayFormatters.FormatMetaLine(null, @"C:\Downloads"));
        Assert.Equal("1080p", DisplayFormatters.FormatResolutionLabel(VideoResolution.P1080));
        Assert.Equal("720p", DisplayFormatters.FormatResolutionLabel(VideoResolution.P720));
        Assert.Equal("480p", DisplayFormatters.FormatResolutionLabel(VideoResolution.P480));
        Assert.Equal("Tools: Updating", DisplayFormatters.FormatSidecarChipLabel(SidecarHealth.Updating));
        Assert.Equal("Tools Issue", DisplayFormatters.FormatSidecarChipLabel(SidecarHealth.Missing));
    }

    [Fact]
    public void QueueFilter_FiltersActiveAndHistoryItemsWithAccurateCountsAndEmptyStates()
    {
        _client.History.Add(new HistoryEntryDto(
            Id: "h-done",
            Target: DownloadTarget.Instagram,
            Url: "https://instagram.com/reel/done1/",
            Title: "Finished Reel",
            FormatSummary: "Instagram Media",
            OutputDir: @"C:\Downloads",
            OutputFiles: [@"C:\Downloads\done1.mp4"],
            State: JobState.Completed,
            ErrorMessage: null,
            UsedCookies: false,
            CreatedAtMs: 50,
            FinishedAtMs: 90));

        using var vm = CreateInitializedViewModel();

        var completedSession = CreateSnapshot("j-done", JobState.Completed, percent: 100f) with { CreatedAtMs = 100 };
        var downloading = CreateSnapshot("j-run", JobState.Downloading, percent: 42f) with { CreatedAtMs = 200 };
        var queued = CreateSnapshot("j-wait", JobState.Queued) with { CreatedAtMs = 300 };

        _client.Jobs.AddRange([completedSession, downloading, queued]);
        _client.Emit(new DownloaderEvent.QueueChanged(_client.ListJobs()));

        // Counts and minimal filter labels
        Assert.Equal(4, vm.TotalItemCount);
        Assert.Equal(2, vm.ActiveItemCount);
        Assert.Equal(2, vm.HistoryItemCount);
        Assert.Equal("All 4", vm.FilterAllLabel);
        Assert.Equal("Active 2", vm.FilterActiveLabel);
        Assert.Equal("History 2", vm.FilterHistoryLabel);

        // All filter places active/queued jobs first (FIFO), then terminal session jobs, then history
        Assert.Equal(QueueFilter.All, vm.SelectedQueueFilter);
        Assert.True(vm.IsFilterAllSelected);
        Assert.Equal(["j-run", "j-wait", "j-done", "h-done"], vm.FilteredQueueAndHistoryItems.Select(i => i.Id).ToArray());

        // Row status strings are clean typographic labels
        Assert.Equal("Downloading 42%", vm.FilteredQueueAndHistoryItems[0].RowStatusText);
        Assert.Equal("Queued", vm.FilteredQueueAndHistoryItems[1].RowStatusText);
        Assert.Equal("Completed", vm.FilteredQueueAndHistoryItems[2].RowStatusText);

        // Active filter
        vm.SelectQueueFilter(QueueFilter.Active);
        Assert.True(vm.IsFilterActiveSelected);
        Assert.Equal(["j-run", "j-wait"], vm.FilteredQueueAndHistoryItems.Select(i => i.Id).ToArray());
        Assert.True(vm.HasFilteredQueueItems);
        Assert.False(vm.ShowFilteredEmptyState);

        // History filter
        vm.SelectQueueFilter(QueueFilter.History);
        Assert.True(vm.IsFilterHistorySelected);
        Assert.Equal(["j-done", "h-done"], vm.FilteredQueueAndHistoryItems.Select(i => i.Id).ToArray());

        // ClearFinishedJobsOnly leaves persisted history intact
        Assert.True(vm.CanClearFinishedJobs);
        Assert.True(vm.CanClearHistory);
        vm.ClearFinishedJobsOnly();
        Assert.Equal(1, _client.ClearFinishedJobsCalls);
        Assert.Equal(0, _client.ClearHistoryCalls);
        Assert.Equal(["h-done"], vm.FilteredQueueAndHistoryItems.Select(i => i.Id).ToArray());

        // ClearHistoryOnly empties history filter and shows calm History empty state
        vm.ClearHistoryOnly();
        Assert.Equal(1, _client.ClearHistoryCalls);
        Assert.Empty(vm.FilteredQueueAndHistoryItems);
        Assert.True(vm.ShowFilteredEmptyState);
        Assert.Equal("No history yet", vm.EmptyQueueTitle);

        // Switching to Active with only active items still present shows them
        vm.SelectQueueFilter(QueueFilter.Active);
        Assert.Equal(2, vm.FilteredQueueAndHistoryItems.Count);
    }

    [Fact]
    public void RetryItem_OnPersistedHistoryEntry_LoadsUrlAndTargetIntoCommandStage()
    {
        _client.History.Add(new HistoryEntryDto(
            Id: "h-failed",
            Target: DownloadTarget.Instagram,
            Url: "https://instagram.com/reel/retryme/",
            Title: "Private Reel",
            FormatSummary: "Instagram Media",
            OutputDir: @"C:\Downloads",
            OutputFiles: [],
            State: JobState.Failed,
            ErrorMessage: "Login required",
            UsedCookies: false,
            CreatedAtMs: 50,
            FinishedAtMs: 80));

        using var vm = CreateInitializedViewModel();
        var historyRow = Assert.Single(vm.QueueAndHistoryItems);
        Assert.True(historyRow.IsHistoryEntry);
        Assert.True(historyRow.IsFailedState);
        Assert.Equal("Failed", historyRow.RowStatusText);
        Assert.True(historyRow.CanRetryAction);

        vm.RetryItem(historyRow);

        Assert.Equal(DownloadTarget.Instagram, vm.SelectedTarget);
        Assert.Equal("https://instagram.com/reel/retryme/", vm.Url);
    }

    [Fact]
    public void TransferStatusToneAndMetadataLine_UpdateCalmlyAcrossStates()
    {
        using var vm = CreateInitializedViewModel();

        // Idle
        Assert.False(vm.HasFocalJob);
        Assert.Equal(TransferTone.Muted, vm.DisplayedProgressTone);
        Assert.Equal("Ready", vm.CompactSidecarLabel);

        // Preparing -> Accent tone
        var preparing = CreateSnapshot("j1", JobState.Preparing);
        _client.Emit(new DownloaderEvent.JobUpdated(preparing));
        Assert.True(vm.HasFocalJob);
        Assert.Equal(TransferTone.Accent, vm.DisplayedProgressTone);

        // Downloading -> Accent tone + single typographic metadata line
        var downloading = preparing with
        {
            State = JobState.Downloading,
            Percent = 64.2f,
            TotalSize = "42.8MiB",
            Speed = "3.4MiB/s",
            Eta = "00:12",
            PlaylistIndex = 2,
            PlaylistCount = 8,
        };
        _client.Emit(new DownloaderEvent.JobUpdated(downloading));
        Assert.Equal(TransferTone.Accent, vm.DisplayedProgressTone);
        Assert.Equal("42.8MiB · 3.4MiB/s · ETA 00:12", vm.TransferMetadataLine);

        // Completed -> Success tone + Saved file summary
        var completedOne = downloading with
        {
            State = JobState.Completed,
            Percent = 100f,
            OutputFiles = [@"C:\Users\Tester\Downloads\my_clip.mp4"],
        };
        _client.Emit(new DownloaderEvent.JobUpdated(completedOne));
        Assert.Equal(TransferTone.Success, vm.DisplayedProgressTone);
        Assert.Equal(@"Saved my_clip.mp4 to C:\Users\Tester\Downloads", vm.TransferMetadataLine);

        // Completed with multiple files summarizes file count
        var completedMany = completedOne with
        {
            OutputFiles = [@"C:\Users\Tester\Downloads\a.mp4", @"C:\Users\Tester\Downloads\b.mp4"],
        };
        _client.Emit(new DownloaderEvent.JobUpdated(completedMany));
        Assert.Equal(@"Saved 2 files to C:\Users\Tester\Downloads", vm.TransferMetadataLine);

        // Failed -> Danger tone
        _client.Emit(new DownloaderEvent.JobUpdated(downloading with { State = JobState.Failed, Error = "Timeout" }));
        Assert.Equal(TransferTone.Danger, vm.DisplayedProgressTone);

        // Cancelled -> Muted tone
        _client.Emit(new DownloaderEvent.JobUpdated(downloading with { State = JobState.Cancelled }));
        Assert.Equal(TransferTone.Muted, vm.DisplayedProgressTone);
    }

    [Fact]
    public void ResolutionChips_SyncWithResolution()
    {
        using var vm = CreateInitializedViewModel();

        Assert.True(vm.IsP1080Selected);
        Assert.False(vm.IsP720Selected);
        Assert.False(vm.IsP480Selected);

        vm.SelectResolution(VideoResolution.P720);
        Assert.False(vm.IsP1080Selected);
        Assert.True(vm.IsP720Selected);
        Assert.False(vm.IsP480Selected);

        vm.SelectResolution(VideoResolution.P480);
        Assert.True(vm.IsP480Selected);

        vm.SelectResolution(VideoResolution.P1080);
        Assert.True(vm.IsP1080Selected);
    }

    [Fact]
    public void DroppedUrlAndAdvancedCookiesSummary_UpdateReactively()
    {
        using var vm = CreateInitializedViewModel();

        vm.AcceptDroppedText("  https://www.instagram.com/reel/abc/  ");
        Assert.Equal("https://www.instagram.com/reel/abc/", vm.Url);
        Assert.Equal(DownloadTarget.Instagram, vm.SelectedTarget);
        Assert.Equal("Switched to Instagram", vm.AutoSwitchHint);
        Assert.Equal("Paste an Instagram link...", vm.QuietUrlPlaceholder);

        // Quiet Advanced cookies text disclosure summary
        Assert.Equal("Advanced cookies", vm.AdvancedCookiesSummaryText);
        vm.SelectedBrowser = vm.SupportedBrowsers.First(b => b.Kind == BrowserKind.Chrome);
        Assert.Equal("Advanced cookies · Google Chrome", vm.AdvancedCookiesSummaryText);

        vm.CookieFilePath = @"C:\temp\cookies.txt";
        Assert.Equal("Advanced cookies · cookies.txt", vm.AdvancedCookiesSummaryText);

        vm.UseFirefoxCookies = true;
        Assert.Equal("Advanced cookies", vm.AdvancedCookiesSummaryText);
    }

    [Fact]
    public void ActivityLogClassification_HighlightsErrorsAndWarningsOnly()
    {
        using var vm = CreateInitializedViewModel();
        Assert.Equal("Activity Log", vm.LogHeaderTitle);
        Assert.Empty(vm.ActivityLogLines);

        var job = CreateSnapshot("j-term", JobState.Downloading) with
        {
            Logs =
            [
                "[download] 12.4% of 40.0MiB at 3.2MiB/s",
                "WARNING: Falling back to default format",
                "[Merger] Merging formats into clip.mp4",
                "ERROR: HTTP Error 403",
            ],
        };
        _client.Emit(new DownloaderEvent.JobUpdated(job));

        Assert.Equal(4, vm.LogLineCount);
        Assert.Equal("Activity Log (4)", vm.LogHeaderTitle);
        Assert.Equal(TerminalLineKind.Default, vm.ActivityLogLines[0].Kind);
        Assert.Equal(TerminalLineKind.Warning, vm.ActivityLogLines[1].Kind);
        Assert.Equal(TerminalLineKind.Default, vm.ActivityLogLines[2].Kind);
        Assert.Equal(TerminalLineKind.Error, vm.ActivityLogLines[3].Kind);

        _client.Emit(new DownloaderEvent.JobLogAppended("j-term", "Saved clip.mp4"));
        Assert.Equal("Activity Log (5)", vm.LogHeaderTitle);
        Assert.Equal(TerminalLineKind.Default, vm.ActivityLogLines[^1].Kind);
    }

    [Fact]
    public void ToolStatusHeaderVisibility_HiddenWhenReadyOrCheckingAndShownForUpdatingOrIssues()
    {
        using var vm = CreateInitializedViewModel();

        // Healthy default Ready state stays hidden in the header
        Assert.False(vm.IsToolStatusHeaderVisible);

        _client.Emit(new DownloaderEvent.SidecarStatusChanged(_client.SidecarStatus with { Health = SidecarHealth.Checking }));
        Assert.False(vm.IsToolStatusHeaderVisible);

        _client.Emit(new DownloaderEvent.SidecarStatusChanged(_client.SidecarStatus with { Health = SidecarHealth.Updating }));
        Assert.True(vm.IsToolStatusHeaderVisible);
        Assert.Equal("Updating…", vm.CompactSidecarLabel);

        _client.Emit(new DownloaderEvent.SidecarStatusChanged(_client.SidecarStatus with { Health = SidecarHealth.Degraded }));
        Assert.True(vm.IsToolStatusHeaderVisible);
        Assert.Equal("Tools Issue", vm.CompactSidecarLabel);

        _client.Emit(new DownloaderEvent.SidecarStatusChanged(_client.SidecarStatus with { Health = SidecarHealth.Missing }));
        Assert.True(vm.IsToolStatusHeaderVisible);
        Assert.Equal("Tools Issue", vm.CompactSidecarLabel);
    }

    [Fact]
    public void DownloadsSidebar_StartsCollapsedTogglesCleanlyAndShowsClosedActiveBadge()
    {
        using var vm = CreateInitializedViewModel();

        // Starts collapsed by default with no active badge
        Assert.False(vm.IsDownloadsSidebarOpen);
        Assert.False(vm.ShowClosedSidebarActiveBadge);
        Assert.Equal("0", vm.ActiveItemCountText);

        // Active download while sidebar is closed surfaces quiet numeric badge
        var downloading = CreateSnapshot("j-active", JobState.Downloading, percent: 30f);
        _client.Emit(new DownloaderEvent.JobUpdated(downloading));
        Assert.True(vm.ShowClosedSidebarActiveBadge);
        Assert.Equal("1", vm.ActiveItemCountText);

        // Opening sidebar via command hides the closed-sidebar badge
        vm.ToggleDownloadsSidebarCommand.Execute(null);
        Assert.True(vm.IsDownloadsSidebarOpen);
        Assert.False(vm.ShowClosedSidebarActiveBadge);

        // Closing sidebar restores the badge while download is still active
        vm.ToggleDownloadsSidebarCommand.Execute(null);
        Assert.False(vm.IsDownloadsSidebarOpen);
        Assert.True(vm.ShowClosedSidebarActiveBadge);

        // Completing the download clears the badge
        _client.Emit(new DownloaderEvent.JobUpdated(downloading with { State = JobState.Completed, Percent = 100f }));
        Assert.False(vm.ShowClosedSidebarActiveBadge);
        Assert.Equal("0", vm.ActiveItemCountText);
    }

    private static JobSnapshot CreateSnapshot(
        string id,
        JobState state,
        float? percent = null,
        string statusMessage = "",
        string? error = null,
        string? errorHint = null) =>
        new(
            Id: id,
            Target: DownloadTarget.YouTube,
            Url: "https://www.youtube.com/watch?v=test123",
            Title: "Sample Video",
            FormatSummary: "MP4 1080p",
            OutputDir: @"C:\Users\Tester\Downloads",
            OutputFiles: [],
            State: state,
            StatusMessage: statusMessage,
            Percent: percent,
            TotalSize: null,
            Speed: null,
            Eta: null,
            PlaylistIndex: null,
            PlaylistCount: null,
            Error: error,
            ErrorHint: errorHint,
            Logs: [],
            CreatedAtMs: 1700000000000L);
}
