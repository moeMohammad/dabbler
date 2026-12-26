using System.Globalization;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.WindowsRuntime;
using System.Text;
using System.Text.Json;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Media.Imaging;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using UniversalDownloader.Views;
using Windows.Graphics;
using Windows.Graphics.Imaging;
using Windows.Storage.Streams;

namespace UniversalDownloader.Diagnostics;

/// <summary>
/// Automated live WinUI 3 UI stress-test runner invoked via <c>--ui-stress-test &lt;outDir&gt;</c>.
/// Resizes the real window across sizes &amp; aspect ratios, toggles the sidebar across the 820 DIP
/// inline/overlay breakpoint, exercises rich/error/expanded/dialog/theme states, runs live VisualTree
/// geometric invariant checks, and saves PNG screenshots + JSON/Markdown audit reports.
/// </summary>
internal sealed class UiStressTestRunner
{
    private const uint PwRenderFullContent = 0x00000002;
    private const int BiRgb = 0;
    private const uint DibRgbColors = 0;

    private static readonly JsonSerializerOptions JsonOptions = new() { WriteIndented = true };

    private readonly IntPtr _hwnd;
    private readonly AppWindow _appWindow;
    private readonly FrameworkElement _root;
    private readonly MainPage _page;
    private readonly MainViewModel _viewModel;
    private readonly StressTestDownloaderClient _client;
    private readonly string _outputDir;
    private readonly string _screenshotsDir;

    public UiStressTestRunner(
        IntPtr hwnd,
        AppWindow appWindow,
        FrameworkElement root,
        MainPage page,
        MainViewModel viewModel,
        StressTestDownloaderClient client,
        string outputDir)
    {
        _hwnd = hwnd;
        _appWindow = appWindow;
        _root = root;
        _page = page;
        _viewModel = viewModel;
        _client = client;
        _outputDir = outputDir;
        _screenshotsDir = Path.Combine(outputDir, "screenshots");
    }

    public async Task<int> RunAsync()
    {
        Directory.CreateDirectory(_outputDir);
        Directory.CreateDirectory(_screenshotsDir);

        var results = new List<LayoutAuditResult>();

        try
        {
            // Give initial window layout & Mica composition a moment to settle
            await SettleAsync(250);

            // =================================================================
            // 1. IDLE CLEAN MATRIX — Light & Dark, Sidebar Closed & Open
            // =================================================================
            ApplyIdleClean(ThemePreference.Light);
            results.Add(await RunMainScenarioAsync("01_default_720x600_idle_closed_light", 720, 600, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("02_default_720x600_idle_overlay_light", 720, 600, sidebarOpen: true));

            ApplyIdleClean(ThemePreference.Dark);
            results.Add(await RunMainScenarioAsync("03_default_720x600_idle_closed_dark", 720, 600, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("04_wide_1080x700_idle_inline_dark", 1080, 700, sidebarOpen: true));

            // A short folder path makes the capture column's natural width smaller than its 660 DIP cap
            // (the long default path hides centering bugs in the main pane).
            var longOutputDir = _client.Settings.OutputDir;
            UseOutputDir(@"C:\Users\Me\Downloads");
            results.Add(await RunMainScenarioAsync("04b_default_720x600_short_path_closed_dark", 720, 600, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("04c_wide_1080x700_short_path_closed_dark", 1080, 700, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("04d_wide_1080x700_short_path_inline_dark", 1080, 700, sidebarOpen: true));
            results.Add(await RunSettingsDialogScenarioAsync("04e_settings_general_1080x700_short_path_dark", 1080, 700, openToolsTab: false, ThemePreference.Dark));
            UseOutputDir(longOutputDir);

            // =================================================================
            // 2. ACTIVE RICH CONTENT ACROSS SIZES & ASPECT RATIOS
            // =================================================================
            ApplyActiveRich(ThemePreference.Light);

            // Minimum size (near-square 0.96:1) — closed & overlay
            results.Add(await RunMainScenarioAsync("05_min_540x560_active_closed_light", 540, 560, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("06_min_540x560_active_overlay_light", 540, 560, sidebarOpen: true));

            // Tall narrow split-screen (portrait 0.63:1) — closed & overlay
            results.Add(await RunMainScenarioAsync("07_portrait_540x860_active_closed_light", 540, 860, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("08_portrait_540x860_active_overlay_light", 540, 860, sidebarOpen: true));

            // Compact landscape (1.14:1)
            results.Add(await RunMainScenarioAsync("09_compact_640x560_active_closed_light", 640, 560, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("10_compact_640x560_active_overlay_light", 640, 560, sidebarOpen: true));

            // Default 720x600 with active content & Tools Issue badge
            results.Add(await RunMainScenarioAsync("11_default_720x600_active_closed_light", 720, 600, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("12_default_720x600_active_overlay_light", 720, 600, sidebarOpen: true));

            // Breakpoint boundary stress: 819 (overlay) -> 820 (inline!) -> 820x560 (tightest inline!)
            results.Add(await RunMainScenarioAsync("13_breakpoint_819x600_active_overlay_light", 819, 600, sidebarOpen: true));
            results.Add(await RunMainScenarioAsync("14_breakpoint_820x600_active_inline_light", 820, 600, sidebarOpen: true));
            results.Add(await RunMainScenarioAsync("15_breakpoint_820x560_active_inline_minh_light", 820, 560, sidebarOpen: true));

            // Transition back below breakpoint while sidebar stays open (catches stale Grid column/translation)
            results.Add(await RunMainScenarioAsync("16_transition_600x600_active_overlay_after_inline", 600, 600, sidebarOpen: true));
            // Transition back above breakpoint while sidebar stays open
            results.Add(await RunMainScenarioAsync("17_transition_920x620_active_inline_after_overlay", 920, 620, sidebarOpen: true));

            // Wide & Ultrawide ratios (with and without sidebar)
            results.Add(await RunMainScenarioAsync("18_wide_1120x700_active_closed_light", 1120, 700, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("19_wide_1120x700_active_inline_light", 1120, 700, sidebarOpen: true));
            results.Add(await RunMainScenarioAsync("20_ultrawide_1440x560_active_closed_dark", 1440, 560, sidebarOpen: false, themeOverride: ThemePreference.Dark));
            results.Add(await RunMainScenarioAsync("21_ultrawide_1440x560_active_inline_dark", 1440, 560, sidebarOpen: true, themeOverride: ThemePreference.Dark));
            results.Add(await RunMainScenarioAsync("22_16x9_1600x900_active_inline_dark", 1600, 900, sidebarOpen: true, themeOverride: ThemePreference.Dark));

            // =================================================================
            // 3. ERROR + EXPANDED DISCLOSURES (Worst-Case Vertical & Horizontal Density)
            // =================================================================
            ApplyFailedAndExpanded(ThemePreference.Light, AdvancedCookieSource.OtherBrowser);
            results.Add(await RunMainScenarioAsync("23_min_540x560_error_expanded_browser_closed", 540, 560, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("24_breakpoint_820x600_error_expanded_browser_inline", 820, 600, sidebarOpen: true));
            results.Add(await RunMainScenarioAsync("24b_breakpoint_820x600_error_scrolled_bottom", 820, 600, sidebarOpen: true, scrollToBottom: true));

            ApplyFailedAndExpanded(ThemePreference.Dark, AdvancedCookieSource.CookieFile);
            results.Add(await RunMainScenarioAsync("25_min_540x560_error_expanded_cookiefile_dark", 540, 560, sidebarOpen: false));
            results.Add(await RunMainScenarioAsync("26_breakpoint_820x600_error_expanded_cookiefile_inline_dark", 820, 600, sidebarOpen: true));
            results.Add(await RunMainScenarioAsync("26b_min_540x560_error_scrolled_bottom_dark", 540, 560, sidebarOpen: false, scrollToBottom: true));

            // =================================================================
            // 4. INSTAGRAM + MP3 + SIDEBAR FILTER TABS
            // =================================================================
            ApplyActiveRich(ThemePreference.Light);
            _viewModel.SelectTarget(DownloadTarget.Instagram);
            _viewModel.SelectQueueFilter(QueueFilter.Active);
            results.Add(await RunMainScenarioAsync("27_860x600_instagram_sidebar_active_tab", 860, 600, sidebarOpen: true));

            _viewModel.SelectTarget(DownloadTarget.YouTube);
            _viewModel.SelectYouTubeMode(YouTubeMode.AudioMp3);
            _viewModel.SelectQueueFilter(QueueFilter.History);
            results.Add(await RunMainScenarioAsync("28_860x600_mp3_sidebar_history_tab", 860, 600, sidebarOpen: true));

            // =================================================================
            // 5. SETTINGS DIALOG STRESS (Min Size 540x560, Default 720x600, Wide 1080x720)
            // =================================================================
            ApplyActiveRich(ThemePreference.Light);
            _viewModel.IsDownloadsSidebarOpen = false;
            results.Add(await RunSettingsDialogScenarioAsync("29_settings_general_540x560_light", 540, 560, openToolsTab: false, ThemePreference.Light));
            results.Add(await RunSettingsDialogScenarioAsync("30_settings_tools_540x560_light", 540, 560, openToolsTab: true, ThemePreference.Light));
            results.Add(await RunSettingsDialogScenarioAsync("31_settings_general_720x600_dark", 720, 600, openToolsTab: false, ThemePreference.Dark));
            results.Add(await RunSettingsDialogScenarioAsync("32_settings_tools_1080x720_dark", 1080, 720, openToolsTab: true, ThemePreference.Dark));
        }
        finally
        {
            await WriteReportsAsync(results);
        }

        var errorCount = results.Sum(r => r.Violations.Count(v => v.Severity == "Error"));
        var warningCount = results.Sum(r => r.Violations.Count(v => v.Severity == "Warning"));
        return (errorCount > 0 || warningCount > 0) ? 1 : 0;
    }

    private void UseOutputDir(string outputDir)
    {
        _client.Settings = _client.Settings with { OutputDir = outputDir };
        _viewModel.Settings.LoadFromClient();
        _viewModel.Initialize();
    }

    private void ApplyIdleClean(ThemePreference theme)
    {
        _viewModel.Settings.SelectTheme(theme);
        _viewModel.Settings.SaveSettings();
        _viewModel.Url = string.Empty;
        _viewModel.AutoSwitchHint = null;
        _viewModel.FormError = null;
        _viewModel.IsAdvancedCookiesExpanded = false;
        _viewModel.AdvancedCookieSource = AdvancedCookieSource.None;
        _viewModel.UseFirefoxCookies = false;
        _viewModel.IsLogExpanded = false;
        _viewModel.SelectTarget(DownloadTarget.YouTube);
        _viewModel.SelectYouTubeMode(YouTubeMode.Video);
        _viewModel.SelectResolution(VideoResolution.P1080);
        _viewModel.SelectQueueFilter(QueueFilter.All);
        _viewModel.Initialize();
    }

    private void ApplyActiveRich(ThemePreference theme)
    {
        _client.ConfigureActiveRich();
        _viewModel.Settings.SelectTheme(theme);
        _viewModel.Settings.SaveSettings();
        _viewModel.Initialize();
        _viewModel.SelectTarget(DownloadTarget.YouTube);
        _viewModel.SelectYouTubeMode(YouTubeMode.Video);
        _viewModel.SelectResolution(VideoResolution.P1080);
        _viewModel.Url = "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL_ExtremelyLongPlaylistIdentifierForLayoutStressTesting2026";
        _viewModel.AutoSwitchHint = "Switched to YouTube";
        _viewModel.FormError = null;
        _viewModel.IsAdvancedCookiesExpanded = false;
        _viewModel.AdvancedCookieSource = AdvancedCookieSource.None;
        _viewModel.UseFirefoxCookies = true;
        _viewModel.IsLogExpanded = false;
        _viewModel.SelectQueueFilter(QueueFilter.All);
    }

    private void ApplyFailedAndExpanded(ThemePreference theme, AdvancedCookieSource cookieSource)
    {
        _client.ConfigureFailedFocus();
        _viewModel.Settings.SelectTheme(theme);
        _viewModel.Settings.SaveSettings();
        _viewModel.Initialize();
        _viewModel.SelectTarget(DownloadTarget.YouTube);
        _viewModel.SelectYouTubeMode(YouTubeMode.Video);
        _viewModel.SelectResolution(VideoResolution.P1080);
        _viewModel.Url = "https://www.youtube.com/watch?v=membersOnlyClipExtremelyLongQueryParamForStressTest";
        _viewModel.AutoSwitchHint = "Switched to YouTube";
        _viewModel.UseFirefoxCookies = false;
        _viewModel.IsAdvancedCookiesExpanded = true;
        _viewModel.AdvancedCookieSource = cookieSource;
        if (cookieSource == AdvancedCookieSource.CookieFile)
        {
            _viewModel.CookieFilePath = @"C:\Users\Administrator\Documents\Auth\NetscapeExports\instagram_and_youtube_cookies_2026.txt";
        }

        _viewModel.IsLogExpanded = true;
        _viewModel.SelectQueueFilter(QueueFilter.All);
        // Set FormError AFTER mutations so the inline validation strip stays visible for stress auditing
        _viewModel.FormError = "Please enter a valid YouTube or Instagram link before starting a download (stress test validation banner).";
    }

    private async Task<LayoutAuditResult> RunMainScenarioAsync(
        string name,
        int widthDip,
        int heightDip,
        bool sidebarOpen,
        ThemePreference? themeOverride = null,
        bool scrollToBottom = false)
    {
        if (themeOverride.HasValue)
        {
            _viewModel.Settings.SelectTheme(themeOverride.Value);
            _viewModel.Settings.SaveSettings();
        }

        var clamped = ResizeToDip(widthDip, heightDip);
        _viewModel.IsDownloadsSidebarOpen = sidebarOpen;
        await SettleAsync(160);

        // Position MainScrollViewer (top by default, or bottom when inspecting ErrorCallout + ActivityLog)
        var targetVerticalOffset = scrollToBottom
            ? _page.MainScrollViewerControl.ScrollableHeight
            : 0.0;
        _page.MainScrollViewerControl.ChangeView(null, targetVerticalOffset, null, disableAnimation: true);
        await SettleAsync(80);

        var violations = UiLayoutAuditor.AuditMainShell(_root, _page, sidebarOpen);
        var screenshotName = $"{name}.png";
        await CaptureWindowScreenshotAsync(Path.Combine(_screenshotsDir, screenshotName));

        var scale = _root.XamlRoot?.RasterizationScale ?? 1.0;
        var mode = !sidebarOpen
            ? "Closed"
            : _page.OverlayBackdropControl.Visibility == Visibility.Visible ? "Overlay" : "Inline";

        return new LayoutAuditResult(
            ScenarioName: name,
            RequestedWidthDip: widthDip,
            RequestedHeightDip: heightDip,
            ActualRootWidthDip: Math.Round(_root.ActualWidth, 1),
            ActualRootHeightDip: Math.Round(_root.ActualHeight, 1),
            RasterizationScale: Math.Round(scale, 2),
            Clamped: clamped,
            SidebarOpen: sidebarOpen,
            SidebarMode: mode,
            Theme: App.CurrentThemeDictionaryKey,
            ScreenshotFile: $"screenshots/{screenshotName}",
            Violations: violations);
    }

    private async Task<LayoutAuditResult> RunSettingsDialogScenarioAsync(
        string name,
        int widthDip,
        int heightDip,
        bool openToolsTab,
        ThemePreference theme)
    {
        _viewModel.Settings.SelectTheme(theme);
        _viewModel.Settings.SaveSettings();
        _viewModel.IsDownloadsSidebarOpen = false;
        var clamped = ResizeToDip(widthDip, heightDip);
        await SettleAsync(160);

        _viewModel.Settings.LoadFromClient();
        _viewModel.Settings.SelectedTabIndex = openToolsTab ? 1 : 0;

        var dialog = new SettingsDialog(_viewModel.Settings)
        {
            XamlRoot = _page.XamlRoot,
            RequestedTheme = _page.ActualTheme,
        };

        var showTask = dialog.ShowAsync();
        await SettleAsync(250);

        var violations = UiLayoutAuditor.AuditOpenDialog(_root, _page.XamlRoot, expectToolsTab: openToolsTab);

        var screenshotName = $"{name}.png";
        await CaptureWindowScreenshotAsync(Path.Combine(_screenshotsDir, screenshotName));

        dialog.Hide();
        await showTask;
        await SettleAsync(120);

        var scale = _root.XamlRoot?.RasterizationScale ?? 1.0;
        return new LayoutAuditResult(
            ScenarioName: name,
            RequestedWidthDip: widthDip,
            RequestedHeightDip: heightDip,
            ActualRootWidthDip: Math.Round(_root.ActualWidth, 1),
            ActualRootHeightDip: Math.Round(_root.ActualHeight, 1),
            RasterizationScale: Math.Round(scale, 2),
            Clamped: clamped,
            SidebarOpen: false,
            SidebarMode: openToolsTab ? "Dialog:Tools" : "Dialog:General",
            Theme: App.CurrentThemeDictionaryKey,
            ScreenshotFile: $"screenshots/{screenshotName}",
            Violations: violations);
    }

    /// <summary>Returns whether the monitor was too small for the requested size.</summary>
    private bool ResizeToDip(int widthDip, int heightDip)
    {
        var scale = _root.XamlRoot?.RasterizationScale ?? 1.0;
        // Clamp target to current monitor work area so Windows never silently truncates a 1600x900 test on a smaller screen
        var displayArea = DisplayArea.GetFromWindowId(_appWindow.Id, DisplayAreaFallback.Nearest);
        var targetW = (int)Math.Round(widthDip * scale);
        var targetH = (int)Math.Round(heightDip * scale);
        var clamped = false;

        if (displayArea is not null)
        {
            var maxW = Math.Max(400, displayArea.WorkArea.Width - 24);
            var maxH = Math.Max(400, displayArea.WorkArea.Height - 24);
            clamped = targetW > maxW || targetH > maxH;
            targetW = Math.Min(targetW, maxW);
            targetH = Math.Min(targetH, maxH);
        }

        // Use AppWindow.Resize (outer window size) so 540x560 exercises the true minimum window height,
        // except exact 819/820 client-width breakpoint tests which use ResizeClient for exact DIP widths.
        if (widthDip is 819 or 820)
        {
            _appWindow.ResizeClient(new SizeInt32(targetW, targetH));
        }
        else
        {
            _appWindow.Resize(new SizeInt32(targetW, targetH));
        }

        return clamped;
    }

    private async Task SettleAsync(int delayMs)
    {
        _root.UpdateLayout();
        await Task.Delay(delayMs);
        _root.UpdateLayout();
        await Task.Delay(40);
    }

    private async Task CaptureWindowScreenshotAsync(string filePath)
    {
        if (await TryCaptureWithPrintWindowAsync(filePath))
        {
            return;
        }

        // Fallback to XAML RenderTargetBitmap if PrintWindow fails
        try
        {
            var rtb = new RenderTargetBitmap();
            await rtb.RenderAsync(_root);
            var pixels = await rtb.GetPixelsAsync();
            await SaveBgraPngAsync(filePath, (uint)rtb.PixelWidth, (uint)rtb.PixelHeight, pixels.ToArray());
        }
        catch
        {
            // Ignore screenshot failure in headless sessions
        }
    }

    private async Task<bool> TryCaptureWithPrintWindowAsync(string filePath)
    {
        if (!GetWindowRect(_hwnd, out var rect))
        {
            return false;
        }

        var width = rect.Right - rect.Left;
        var height = rect.Bottom - rect.Top;
        if (width <= 0 || height <= 0)
        {
            return false;
        }

        var screenDc = GetDC(IntPtr.Zero);
        if (screenDc == IntPtr.Zero)
        {
            return false;
        }

        var memDc = IntPtr.Zero;
        var hBitmap = IntPtr.Zero;
        var oldObj = IntPtr.Zero;
        try
        {
            memDc = CreateCompatibleDC(screenDc);
            if (memDc == IntPtr.Zero)
            {
                return false;
            }

            var bmi = new BitmapInfo
            {
                bmiHeader = new BitmapInfoHeader
                {
                    biSize = (uint)Marshal.SizeOf<BitmapInfoHeader>(),
                    biWidth = width,
                    biHeight = -height, // top-down DIB
                    biPlanes = 1,
                    biBitCount = 32,
                    biCompression = BiRgb,
                },
            };

            hBitmap = CreateDIBSection(memDc, ref bmi, DibRgbColors, out var bitsPtr, IntPtr.Zero, 0);
            if (hBitmap == IntPtr.Zero || bitsPtr == IntPtr.Zero)
            {
                return false;
            }

            oldObj = SelectObject(memDc, hBitmap);
            var ok = PrintWindow(_hwnd, memDc, PwRenderFullContent);
            if (!ok)
            {
                return false;
            }

            var byteCount = checked(width * height * 4);
            var bgra = new byte[byteCount];
            Marshal.Copy(bitsPtr, bgra, 0, byteCount);

            // Force opaque alpha channel (PrintWindow may leave 0x00 alpha on DWM backdrop pixels)
            for (var i = 3; i < bgra.Length; i += 4)
            {
                bgra[i] = 255;
            }

            await SaveBgraPngAsync(filePath, (uint)width, (uint)height, bgra);
            return true;
        }
        finally
        {
            if (oldObj != IntPtr.Zero && memDc != IntPtr.Zero)
            {
                _ = SelectObject(memDc, oldObj);
            }

            if (hBitmap != IntPtr.Zero)
            {
                _ = DeleteObject(hBitmap);
            }

            if (memDc != IntPtr.Zero)
            {
                _ = DeleteDC(memDc);
            }

            _ = ReleaseDC(IntPtr.Zero, screenDc);
        }
    }

    private static async Task SaveBgraPngAsync(string filePath, uint width, uint height, byte[] bgraBytes)
    {
        using var stream = new InMemoryRandomAccessStream();
        var encoder = await BitmapEncoder.CreateAsync(BitmapEncoder.PngEncoderId, stream);
        encoder.SetPixelData(
            BitmapPixelFormat.Bgra8,
            BitmapAlphaMode.Ignore,
            width,
            height,
            96.0,
            96.0,
            bgraBytes);
        await encoder.FlushAsync();

        stream.Seek(0);
        await using var fileStream = File.Create(filePath);
        await stream.AsStreamForRead().CopyToAsync(fileStream);
    }

    private async Task WriteReportsAsync(List<LayoutAuditResult> results)
    {
        var jsonPath = Path.Combine(_outputDir, "report.json");
        await File.WriteAllTextAsync(jsonPath, JsonSerializer.Serialize(results, JsonOptions));

        var totalErrors = results.Sum(r => r.Violations.Count(v => v.Severity == "Error"));
        var totalWarnings = results.Sum(r => r.Violations.Count(v => v.Severity == "Warning"));
        var clampedScenarios = results.Count(r => r.Clamped);
        var passedScenarios = results.Count(r => !r.Clamped && r.Violations.Count == 0);

        var sb = new StringBuilder();
        sb.AppendLine("# Dabbler Windows UI Stress Test Report");
        sb.AppendLine();
        sb.AppendLine(CultureInfo.InvariantCulture, $"- **Scenarios Run**: {results.Count}");
        sb.AppendLine(CultureInfo.InvariantCulture, $"- **Clean Scenarios**: {passedScenarios}/{results.Count - clampedScenarios}");
        sb.AppendLine(CultureInfo.InvariantCulture, $"- **Clamped to the Monitor (not counted as clean)**: {clampedScenarios}");
        sb.AppendLine(CultureInfo.InvariantCulture, $"- **Total Errors**: {totalErrors}");
        sb.AppendLine(CultureInfo.InvariantCulture, $"- **Total Warnings**: {totalWarnings}");
        sb.AppendLine();
        sb.AppendLine("| Scenario | Requested (DIP) | Actual Root (DIP) | Scale | Sidebar | Theme | Errors | Warnings |");
        sb.AppendLine("|---|---:|---:|---:|---|---|---:|---:|");

        foreach (var r in results)
        {
            var errs = r.Violations.Count(v => v.Severity == "Error");
            var warns = r.Violations.Count(v => v.Severity == "Warning");
            sb.AppendLine(CultureInfo.InvariantCulture,
                $"| `{r.ScenarioName}` | {r.RequestedWidthDip}×{r.RequestedHeightDip}{(r.Clamped ? " (clamped)" : "")} | {r.ActualRootWidthDip:F1}×{r.ActualRootHeightDip:F1} | {r.RasterizationScale:F2}x | {r.SidebarMode} | {r.Theme} | {errs} | {warns} |");
        }

        sb.AppendLine();
        var failing = results.Where(r => r.Violations.Count > 0).ToList();
        if (failing.Count == 0)
        {
            sb.AppendLine(clampedScenarios == 0
                ? "All scenarios passed with **0** layout violations."
                : "**0** layout violations, but the clamped scenarios did not run at their requested size.");
        }
        else
        {
            sb.AppendLine("## Violations Detail");
            sb.AppendLine();
            foreach (var r in failing)
            {
                sb.AppendLine(CultureInfo.InvariantCulture, $"### `{r.ScenarioName}` ({r.ActualRootWidthDip:F1}×{r.ActualRootHeightDip:F1}, {r.SidebarMode})");
                foreach (var v in r.Violations)
                {
                    sb.AppendLine(CultureInfo.InvariantCulture, $"- **[{v.Severity}] `{v.Code}`** on `{v.Element}`: {v.Details}");
                }

                sb.AppendLine();
            }
        }

        var mdPath = Path.Combine(_outputDir, "report.md");
        await File.WriteAllTextAsync(mdPath, sb.ToString());
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeRect
    {
        public int Left;
        public int Top;
        public int Right;
        public int Bottom;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BitmapInfoHeader
    {
        public uint biSize;
        public int biWidth;
        public int biHeight;
        public ushort biPlanes;
        public ushort biBitCount;
        public int biCompression;
        public uint biSizeImage;
        public int biXPelsPerMeter;
        public int biYPelsPerMeter;
        public uint biClrUsed;
        public uint biClrImportant;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct BitmapInfo
    {
        public BitmapInfoHeader bmiHeader;
        public uint bmiColors;
    }

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool GetWindowRect(IntPtr hWnd, out NativeRect lpRect);

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool PrintWindow(IntPtr hwnd, IntPtr hdcBlt, uint nFlags);

    [DllImport("user32.dll", ExactSpelling = true)]
    private static extern IntPtr GetDC(IntPtr hWnd);

    [DllImport("user32.dll", ExactSpelling = true)]
    private static extern int ReleaseDC(IntPtr hWnd, IntPtr hDC);

    [DllImport("gdi32.dll", ExactSpelling = true)]
    private static extern IntPtr CreateCompatibleDC(IntPtr hdc);

    [DllImport("gdi32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DeleteDC(IntPtr hdc);

    [DllImport("gdi32.dll", ExactSpelling = true)]
    private static extern IntPtr SelectObject(IntPtr hdc, IntPtr h);

    [DllImport("gdi32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool DeleteObject(IntPtr ho);

    [DllImport("gdi32.dll", ExactSpelling = true)]
    private static extern IntPtr CreateDIBSection(
        IntPtr hdc,
        ref BitmapInfo pbmi,
        uint usage,
        out IntPtr ppvBits,
        IntPtr hSection,
        uint offset);
}
