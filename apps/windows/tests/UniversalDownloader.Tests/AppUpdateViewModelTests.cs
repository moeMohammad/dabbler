using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using Xunit;

namespace UniversalDownloader.Tests;

/// <summary>
/// Covers the Windows app self-update banner &amp; settings logic (<c>docs/specs/APP_UPDATES.md</c> §5).
/// </summary>
public sealed class AppUpdateViewModelTests : IDisposable
{
    private const ulong MiB = 1024UL * 1024UL;

    private readonly FakeDownloaderClient _client = new();
    private readonly FakeAppUpdateHost _host = new();

    public void Dispose() => _client.Dispose();

    private MainViewModel CreateInitializedViewModel()
    {
        var vm = new MainViewModel(
            _client,
            new FakeFilePickerService(),
            new FakeExplorerService(),
            new FakeTaskbarProgressService(),
            new FakeNotificationService(),
            new FakeClipboardService(),
            new FakeThemeService(),
            _host);
        vm.Initialize();
        return vm;
    }

    private static AppUpdateInfo Info(string latest = "1.3.0", bool canAutoInstall = true, ulong? assetSize = 200 * MiB) =>
        new(
            CurrentVersion: "1.2.3",
            LatestVersion: latest,
            ReleaseNotes: "Bug fixes.",
            ReleaseUrl: $"https://github.com/moeMohammad/dabbler/releases/tag/v{latest}",
            PublishedAt: "2026-12-17T00:00:00Z",
            AssetSize: assetSize,
            CanAutoInstall: canAutoInstall);

    private static AppUpdateState StateFor(string kind) =>
        kind switch
        {
            "idle" => new AppUpdateState.Idle(),
            "checking" => new AppUpdateState.Checking(),
            "uptodate" => new AppUpdateState.UpToDate("1.2.3"),
            "available" => new AppUpdateState.Available(Info()),
            "available-manual" => new AppUpdateState.Available(Info(canAutoInstall: false)),
            "downloading" => new AppUpdateState.Downloading(Info(), 10 * MiB, 200 * MiB),
            "ready" => new AppUpdateState.ReadyToInstall(Info()),
            "installing" => new AppUpdateState.Installing(Info()),
            "failed-with-info" => new AppUpdateState.Failed("Checksum mismatch", Info()),
            "failed-no-info" => new AppUpdateState.Failed("Network unreachable", null),
            _ => throw new ArgumentOutOfRangeException(nameof(kind), kind, null),
        };

    [Fact]
    public void Initialize_LoadsCurrentVersionAndStateSnapshot()
    {
        _client.AppVersion = "1.2.3";
        _client.UpdateState = new AppUpdateState.Available(Info());

        using var vm = CreateInitializedViewModel();

        Assert.Equal("Version 1.2.3", vm.AppUpdate.VersionText);
        Assert.True(vm.AppUpdate.IsBannerVisible);
        Assert.Equal("Dabbler 1.3.0 is available", vm.AppUpdate.BannerMessage);
        Assert.Equal("You have 1.2.3", vm.AppUpdate.BannerTooltip);
        Assert.Equal("Update", vm.AppUpdate.PrimaryBannerActionLabel);
        Assert.True(vm.AppUpdate.ShowReleaseNotesAction);
        Assert.True(vm.AppUpdate.ShowSkipAction);
        Assert.True(vm.AppUpdate.CanDismissBanner);
        Assert.False(vm.AppUpdate.IsBannerError);
        Assert.Same(vm.AppUpdate, vm.Settings.AppUpdate);
    }

    [Theory]
    [InlineData("idle", false)]
    [InlineData("checking", false)]
    [InlineData("uptodate", false)]
    [InlineData("available", true)]
    [InlineData("available-manual", true)]
    [InlineData("downloading", true)]
    [InlineData("ready", true)]
    [InlineData("installing", true)]
    [InlineData("failed-with-info", true)]
    [InlineData("failed-no-info", false)]
    public void BannerVisibility_FollowsSpecTable(string kind, bool expectedVisible)
    {
        using var vm = CreateInitializedViewModel();

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(StateFor(kind)));

        Assert.Equal(expectedVisible, vm.AppUpdate.IsBannerVisible);
    }

    [Fact]
    public void StateChangedEvent_UpdatesBannerAndRaisesPropertyChanged()
    {
        using var vm = CreateInitializedViewModel();
        var changed = new List<string?>();
        vm.AppUpdate.PropertyChanged += (_, e) => changed.Add(e.PropertyName);

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.ReadyToInstall(Info())));

        Assert.True(vm.AppUpdate.IsBannerVisible);
        Assert.Equal("Dabbler 1.3.0 is ready", vm.AppUpdate.BannerMessage);
        Assert.Equal("Restart to update", vm.AppUpdate.PrimaryBannerActionLabel);
        Assert.False(vm.AppUpdate.ShowSkipAction);
        Assert.Contains(nameof(AppUpdateViewModel.IsBannerVisible), changed);
        Assert.Contains(nameof(AppUpdateViewModel.BannerMessage), changed);
    }

    [Fact]
    public void Downloading_ShowsPercentAndMegabytesWithoutActions()
    {
        using var vm = CreateInitializedViewModel();

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(
            new AppUpdateState.Downloading(Info(), 50 * MiB, 200 * MiB)));

        Assert.Equal("Downloading 1.3.0… 25%", vm.AppUpdate.BannerMessage);
        Assert.Equal("Downloading Dabbler 1.3.0… 25% (50 MB of 200 MB)", vm.AppUpdate.BannerTooltip);
        Assert.True(vm.AppUpdate.ShowDownloadProgress);
        Assert.False(vm.AppUpdate.IsDownloadProgressIndeterminate);
        Assert.Equal(25d, vm.AppUpdate.DownloadProgressPercent, precision: 3);
        Assert.False(vm.AppUpdate.ShowBannerActions);
        Assert.False(vm.AppUpdate.CanDismissBanner);
        Assert.False(vm.AppUpdate.CanCheckForUpdates);
        Assert.Equal(vm.AppUpdate.BannerTooltip, vm.AppUpdate.SettingsStatusText);
    }

    [Fact]
    public void Downloading_FallsBackToAssetSize_AndIsIndeterminateWhenUnknown()
    {
        using var vm = CreateInitializedViewModel();

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(
            new AppUpdateState.Downloading(Info(assetSize: 100 * MiB), 75 * MiB, null)));

        Assert.Equal("Downloading 1.3.0… 75%", vm.AppUpdate.BannerMessage);

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(
            new AppUpdateState.Downloading(Info(assetSize: null), 3 * MiB, null)));

        Assert.True(vm.AppUpdate.IsDownloadProgressIndeterminate);
        Assert.Equal("Downloading 1.3.0… 3 MB", vm.AppUpdate.BannerMessage);
    }

    [Fact]
    public void Dismiss_HidesBannerForSameVersionThisSession_ButNewerVersionShowsAgain()
    {
        _client.UpdateState = new AppUpdateState.Available(Info("1.3.0"));
        using var vm = CreateInitializedViewModel();

        vm.AppUpdate.DismissBannerCommand.Execute(null);

        Assert.False(vm.AppUpdate.IsBannerVisible);

        // Periodic automatic re-check offers the same version again: stays hidden.
        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.Available(Info("1.3.0"))));
        Assert.False(vm.AppUpdate.IsBannerVisible);

        // A newer release is offered: banner returns.
        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.Available(Info("1.4.0"))));
        Assert.True(vm.AppUpdate.IsBannerVisible);
        Assert.Empty(_client.SkippedAppVersions);
    }

    [Fact]
    public void CheckForUpdates_IsUserInitiated_AndReshowsDismissedBanner()
    {
        _client.UpdateState = new AppUpdateState.Available(Info("1.3.0"));
        using var vm = CreateInitializedViewModel();
        vm.AppUpdate.DismissBanner();
        Assert.False(vm.AppUpdate.IsBannerVisible);

        vm.Settings.AppUpdate.CheckForUpdatesCommand.Execute(null);

        Assert.True(Assert.Single(_client.AppUpdateChecks));
        Assert.True(vm.AppUpdate.IsBannerVisible);
    }

    [Fact]
    public void CheckForUpdates_IsDisabledWhileChecking()
    {
        using var vm = CreateInitializedViewModel();

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.Checking()));

        Assert.True(vm.AppUpdate.IsChecking);
        Assert.False(vm.AppUpdate.CheckForUpdatesCommand.CanExecute(null));
        Assert.Equal("Checking…", vm.AppUpdate.SettingsStatusText);

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.UpToDate("1.2.3")));

        Assert.True(vm.AppUpdate.CheckForUpdatesCommand.CanExecute(null));
        Assert.Equal("Dabbler is up to date.", vm.AppUpdate.SettingsStatusText);
        Assert.False(vm.AppUpdate.IsBannerVisible);
    }

    [Fact]
    public void SkipThisVersion_PersistsViaClientAndHidesBanner()
    {
        _client.UpdateState = new AppUpdateState.Available(Info("1.3.0"));
        using var vm = CreateInitializedViewModel();

        vm.AppUpdate.SkipThisVersionCommand.Execute(null);

        Assert.Equal("1.3.0", Assert.Single(_client.SkippedAppVersions));
        Assert.False(vm.AppUpdate.IsBannerVisible);

        // Core then reports Idle.
        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.Idle()));
        Assert.False(vm.AppUpdate.IsBannerVisible);
    }

    [Fact]
    public async Task UpdateNow_StartsDownload_ForAutoInstallableBuilds()
    {
        _client.UpdateState = new AppUpdateState.Available(Info());
        using var vm = CreateInitializedViewModel();

        await vm.AppUpdate.PrimaryBannerActionCommand.ExecuteAsync(null);

        Assert.Equal(1, _client.DownloadAppUpdateCalls);
        Assert.Empty(_host.OpenedUrls);
    }

    [Fact]
    public void UpdateNow_ShowsInlineError_WhenBlocked()
    {
        _client.UpdateState = new AppUpdateState.Available(Info());
        _client.DownloadAppUpdateException =
            new DownloaderException(DownloaderErrorKind.UpdateBlocked, "Updates are not available for this build.");
        using var vm = CreateInitializedViewModel();

        vm.AppUpdate.UpdateNow();

        Assert.True(vm.AppUpdate.HasBannerInlineError);
        Assert.Equal("Updates are not available for this build.", vm.AppUpdate.BannerInlineError);
        Assert.True(vm.AppUpdate.IsBannerError);
    }

    [Fact]
    public async Task NotifyOnlyBuild_PrimaryActionOpensReleasePage()
    {
        _client.UpdateState = new AppUpdateState.Available(Info(canAutoInstall: false));
        using var vm = CreateInitializedViewModel();

        Assert.Equal("Download", vm.AppUpdate.PrimaryBannerActionLabel);
        Assert.False(vm.AppUpdate.ShowReleaseNotesAction);
        Assert.True(vm.AppUpdate.ShowSkipAction);

        await vm.AppUpdate.PrimaryBannerActionCommand.ExecuteAsync(null);

        Assert.Equal(0, _client.DownloadAppUpdateCalls);
        Assert.Equal("https://github.com/moeMohammad/dabbler/releases/tag/v1.3.0", Assert.Single(_host.OpenedUrls));
    }

    [Fact]
    public void OpenReleaseNotes_OpensReleaseUrl()
    {
        _client.UpdateState = new AppUpdateState.Available(Info());
        using var vm = CreateInitializedViewModel();

        vm.AppUpdate.OpenReleaseNotesCommand.Execute(null);

        Assert.Equal("https://github.com/moeMohammad/dabbler/releases/tag/v1.3.0", Assert.Single(_host.OpenedUrls));
    }

    [Fact]
    public async Task FailedWithInfo_ShowsRetryAndDownloadManually()
    {
        using var vm = CreateInitializedViewModel();

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(new AppUpdateState.Failed("Checksum mismatch", Info())));

        Assert.True(vm.AppUpdate.IsBannerVisible);
        Assert.True(vm.AppUpdate.IsBannerError);
        Assert.Equal("Update failed: Checksum mismatch", vm.AppUpdate.BannerMessage);
        Assert.Equal("Retry", vm.AppUpdate.PrimaryBannerActionLabel);
        Assert.True(vm.AppUpdate.ShowDownloadManuallyAction);
        Assert.True(vm.AppUpdate.CanDismissBanner);
        Assert.Equal("Checksum mismatch", vm.AppUpdate.SettingsStatusText);
        Assert.True(vm.AppUpdate.IsSettingsStatusError);

        await vm.AppUpdate.PrimaryBannerActionCommand.ExecuteAsync(null);

        Assert.Equal(1, _client.DownloadAppUpdateCalls);
    }

    [Fact]
    public async Task RestartToUpdate_Success_InstallsOffThreadAndRequestsExit()
    {
        _client.UpdateState = new AppUpdateState.ReadyToInstall(Info());
        using var vm = CreateInitializedViewModel();

        await vm.AppUpdate.PrimaryBannerActionCommand.ExecuteAsync(null);

        Assert.Equal(1, _client.InstallAppUpdateCalls);
        Assert.Null(Assert.Single(_host.ExitRequests));
        Assert.True(vm.AppUpdate.IsInstallRequested);
        Assert.False(vm.AppUpdate.ShowBannerActions);
        Assert.True(vm.AppUpdate.ShowInstallingSpinner);
    }

    [Fact]
    public async Task RestartToUpdate_Blocked_ShowsMessageInlineAndDoesNotExit()
    {
        _client.UpdateState = new AppUpdateState.ReadyToInstall(Info());
        _client.InstallAppUpdateException =
            new DownloaderException(DownloaderErrorKind.UpdateBlocked, "Finish or cancel active downloads first.");
        using var vm = CreateInitializedViewModel();

        await vm.AppUpdate.RestartToUpdateAsync();

        Assert.Empty(_host.ExitRequests);
        Assert.False(vm.AppUpdate.IsInstallRequested);
        Assert.True(vm.AppUpdate.IsBannerVisible);
        Assert.True(vm.AppUpdate.ShowBannerActions);
        Assert.Equal("Finish or cancel active downloads first.", vm.AppUpdate.BannerInlineError);
        Assert.True(vm.AppUpdate.IsBannerError);
    }

    [Fact]
    public void InlineError_ClearsWhenStateKindChanges()
    {
        _client.UpdateState = new AppUpdateState.Available(Info());
        _client.DownloadAppUpdateException =
            new DownloaderException(DownloaderErrorKind.UpdateBlocked, "Blocked.");
        using var vm = CreateInitializedViewModel();
        vm.AppUpdate.UpdateNow();
        Assert.True(vm.AppUpdate.HasBannerInlineError);

        _client.Emit(new DownloaderEvent.AppUpdateStateChanged(
            new AppUpdateState.Downloading(Info(), 1 * MiB, 200 * MiB)));

        Assert.False(vm.AppUpdate.HasBannerInlineError);
    }

    [Fact]
    public void StartAutomaticAppUpdateChecks_CallsCoreOnce()
    {
        using var vm = CreateInitializedViewModel();

        vm.StartAutomaticAppUpdateChecks();
        vm.StartAutomaticAppUpdateChecks();

        Assert.Equal(1, _client.StartAutomaticAppUpdateChecksCalls);
    }

    [Fact]
    public void SettingsAutoCheckAppUpdates_LoadsAndPersistsThroughSave()
    {
        _client.Settings = _client.Settings with { AutoCheckAppUpdates = false };
        using var vm = CreateInitializedViewModel();

        vm.Settings.LoadFromClient();
        Assert.False(vm.Settings.AutoCheckAppUpdates);

        vm.Settings.AutoCheckAppUpdates = true;
        Assert.True(vm.Settings.SaveSettings());

        Assert.True(_client.Settings.AutoCheckAppUpdates);
    }

    [Fact]
    public void FormatDownloadProgress_ClampsPercent()
    {
        Assert.Equal(
            "Downloading Dabbler 2.0.0… 100% (300 MB of 200 MB)",
            AppUpdateViewModel.FormatDownloadProgress("2.0.0", 300 * MiB, 200 * MiB));
    }
}
