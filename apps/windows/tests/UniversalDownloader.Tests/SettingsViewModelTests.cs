using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using Xunit;

namespace UniversalDownloader.Tests;

public sealed class SettingsViewModelTests : IDisposable
{
    private readonly FakeDownloaderClient _client = new();
    private readonly FakeFilePickerService _filePicker = new();
    private readonly FakeThemeService _theme = new();

    public void Dispose() => _client.Dispose();

    private SettingsViewModel CreateViewModel()
    {
        var vm = new SettingsViewModel(_client, _filePicker, _theme);
        vm.LoadFromClient();
        return vm;
    }

    [Fact]
    public void LoadFromClient_PopulatesSettingsAndToolVersions()
    {
        _client.SidecarStatus = new SidecarStatusDto(
            Health: SidecarHealth.Degraded,
            YtDlp: new ToolVersionInfo("yt-dlp", true, "2026.12.11", @"C:\Data\bin\yt-dlp.exe", IsUserUpdated: true),
            Ffmpeg: new ToolVersionInfo("ffmpeg", true, "7.1", @"C:\App\bin\ffmpeg.exe", false),
            Deno: new ToolVersionInfo("deno", false, null, null, false),
            SummaryMessage: "deno is missing.");

        var vm = CreateViewModel();

        Assert.Equal("Tools Issue", vm.SidecarHealthLabel);
        Assert.Equal(@"C:\Data\bin\yt-dlp.exe", vm.ToolRows[0].PathText);
        Assert.Equal("Unavailable", vm.ToolRows[2].PathText);
    }

    [Fact]
    public void SaveSettings_ClampsConcurrencyPersistsViaClientAndAppliesTheme()
    {
        var vm = CreateViewModel();
        vm.OutputDir = @"E:\Videos";
        vm.Theme = ThemePreference.Dark;
        vm.DefaultYouTubeMode = YouTubeMode.AudioMp3;
        vm.DefaultYouTubeResolution = VideoResolution.P480;
        vm.DefaultUseFirefoxCookies = true;
        vm.MaxConcurrentDownloads = 99;
        vm.AutoDetectUrlTarget = false;
        vm.AutoCheckYtDlpUpdates = false;

        var ok = vm.SaveSettings();

        Assert.True(ok);
        Assert.Equal(@"E:\Videos", _client.Settings.OutputDir);
        Assert.Equal(ThemePreference.Dark, _client.Settings.Theme);
        Assert.Equal((byte)3, _client.Settings.MaxConcurrentDownloads);
        Assert.False(_client.Settings.AutoDetectUrlTarget);
        Assert.False(_client.Settings.AutoCheckYtDlpUpdates);
        Assert.Contains(ThemePreference.Dark, _theme.AppliedThemes);
        Assert.False(vm.HasFeedback);
        Assert.False(vm.IsFeedbackError);
    }

    [Fact]
    public void SaveSettings_ReturnsFalseAndShowsError_WhenClientRejectsDirectory()
    {
        _client.UpdateSettingsException = new DownloaderException(
            DownloaderErrorKind.OutputDirectoryUnavailable,
            "Directory is not writable.");

        var vm = CreateViewModel();
        vm.OutputDir = @"Z:\ReadOnly";

        var ok = vm.SaveSettings();

        Assert.False(ok);
        Assert.True(vm.HasFeedback);
        Assert.True(vm.IsFeedbackError);
        Assert.Equal("Directory is not writable.", vm.FeedbackMessage);
    }

    [Fact]
    public void UpdateYtDlpCommand_BlocksWhileUpdatingAndReportsBlockedError()
    {
        var vm = CreateViewModel();
        Assert.True(vm.UpdateYtDlpCommand.CanExecute(null));

        vm.ApplySidecarStatus(_client.SidecarStatus with { Health = SidecarHealth.Updating });
        Assert.True(vm.IsUpdatingYtDlp);
        Assert.False(vm.UpdateYtDlpCommand.CanExecute(null));

        vm.ApplySidecarStatus(_client.SidecarStatus with { Health = SidecarHealth.Ready });
        _client.UpdateYtDlpException = new DownloaderException(
            DownloaderErrorKind.UpdateBlocked,
            "Cannot update yt-dlp while downloads are active.");

        vm.UpdateYtDlpCommand.Execute(null);

        Assert.Equal(1, _client.TriggerYtDlpUpdateCalls);
        Assert.True(vm.IsFeedbackError);
        Assert.Contains("downloads are active", vm.FeedbackMessage);
    }

    [Fact]
    public void UpdateYtDlp_ClearsTheCheckingMessageWhenTheUpdateEnds()
    {
        var vm = CreateViewModel();
        vm.UpdateYtDlpCommand.Execute(null);
        vm.ApplySidecarStatus(_client.SidecarStatus with { Health = SidecarHealth.Updating });
        Assert.True(vm.HasFeedback);

        vm.ApplySidecarStatus(_client.SidecarStatus with { Health = SidecarHealth.Ready });

        Assert.False(vm.HasFeedback);
    }

    [Fact]
    public async Task BrowseOutputDirCommand_ShowsAnErrorWhenThePickerFails()
    {
        _filePicker.PickException = new DownloaderException(DownloaderErrorKind.Internal, "No picker.");
        var vm = CreateViewModel();

        await vm.BrowseOutputDirCommand.ExecuteAsync(null);

        Assert.Equal("No picker.", vm.FeedbackMessage);
        Assert.True(vm.IsFeedbackError);
    }

    [Fact]
    public async Task BrowseOutputDirCommand_UpdatesOutputDirFromPicker()
    {
        _filePicker.NextFolder = @"D:\PickedFolder";
        var vm = CreateViewModel();

        await vm.BrowseOutputDirCommand.ExecuteAsync(null);

        Assert.Equal(@"D:\PickedFolder", vm.OutputDir);
    }

    [Fact]
    public void MaxConcurrentDownloadsValue_ClampsDoubleAndIgnoresNaN()
    {
        var vm = CreateViewModel();
        Assert.Equal(1d, vm.MaxConcurrentDownloadsValue);

        vm.MaxConcurrentDownloadsValue = 2.6d;
        Assert.Equal(3, vm.MaxConcurrentDownloads);
        Assert.Equal(3d, vm.MaxConcurrentDownloadsValue);

        vm.MaxConcurrentDownloadsValue = double.NaN;
        Assert.Equal(3, vm.MaxConcurrentDownloads);

        vm.MaxConcurrentDownloadsValue = 0d;
        Assert.Equal(1, vm.MaxConcurrentDownloads);
    }

    [Fact]
    public void ComboBoxIndexProperties_RoundTripAndIgnoreOutOfRangeValues()
    {
        var vm = CreateViewModel();
        Assert.Equal(0, vm.DefaultYouTubeModeIndex);
        Assert.Equal(0, vm.DefaultYouTubeResolutionIndex);

        vm.DefaultYouTubeModeIndex = 1;
        vm.DefaultYouTubeResolutionIndex = 1;

        Assert.Equal(YouTubeMode.AudioMp3, vm.DefaultYouTubeMode);
        Assert.Equal(VideoResolution.P720, vm.DefaultYouTubeResolution);

        vm.DefaultYouTubeModeIndex = 99;
        vm.DefaultYouTubeResolutionIndex = -1;

        Assert.Equal(YouTubeMode.AudioMp3, vm.DefaultYouTubeMode);
        Assert.Equal(VideoResolution.P720, vm.DefaultYouTubeResolution);
    }

    [Fact]
    public void VisualThemeSelectorAndSidecarBadges_ReflectSelectionAndAvailability()
    {
        _client.SidecarStatus = new SidecarStatusDto(
            Health: SidecarHealth.Degraded,
            YtDlp: new ToolVersionInfo("yt-dlp", true, "2026.12.15", @"C:\Data\bin\yt-dlp.exe", IsUserUpdated: true),
            Ffmpeg: new ToolVersionInfo("ffmpeg", true, "7.1", @"C:\App\bin\ffmpeg.exe", false),
            Deno: new ToolVersionInfo("deno", false, null, null, false),
            SummaryMessage: "deno is missing.");

        var vm = CreateViewModel();

        Assert.True(vm.IsSystemThemeSelected);
        Assert.False(vm.IsLightThemeSelected);
        Assert.False(vm.IsDarkThemeSelected);

        vm.SelectTheme(ThemePreference.Light);
        Assert.True(vm.IsLightThemeSelected);

        vm.SelectTheme(ThemePreference.Dark);
        Assert.True(vm.IsDarkThemeSelected);

        Assert.Equal(
            [
                new ToolRow("yt-dlp", true, "2026.12.15", @"C:\Data\bin\yt-dlp.exe", IsUserUpdated: true),
                new ToolRow("FFmpeg / FFprobe", true, "7.1", @"C:\App\bin\ffmpeg.exe", IsUserUpdated: false),
                new ToolRow("Deno (YouTube EJS)", false, "Missing", "Unavailable", IsUserUpdated: false),
            ],
            vm.ToolRows);
        Assert.False(vm.IsCheckingOrUpdatingSidecars);

        vm.ApplySidecarStatus(_client.SidecarStatus with { Health = SidecarHealth.Checking });
        Assert.True(vm.IsCheckingOrUpdatingSidecars);
    }
}
