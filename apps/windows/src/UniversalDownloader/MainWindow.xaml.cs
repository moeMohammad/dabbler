using System.Diagnostics.CodeAnalysis;
using System.Runtime.InteropServices;
using Microsoft.UI;
using Microsoft.UI.System;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using UniversalDownloader.Diagnostics;
using UniversalDownloader.Services;
using Windows.Graphics;
using Windows.UI.ViewManagement;
using WinRT.Interop;

namespace UniversalDownloader;

/// <summary>
/// Main application window configuring MicaBackdrop, custom titlebar,
/// minimum/default dimensions per UI_UX_SPEC, HWND-bound Windows services,
/// and guaranteed Rust core shutdown on <see cref="Window.Closed"/>.
/// </summary>
[SuppressMessage(
    "Design",
    "CA1001:Types that own disposable fields should be disposable",
    Justification = "MainViewModel is disposed deterministically in MainWindow.OnWindowClosed and ShutdownCore.")]
public sealed partial class MainWindow : Window, IThemeService
{
    private const int DefaultWidthDip = 720;
    private const int DefaultHeightDip = 600;
    private const int MinWidthDip = 540;
    private const int MinHeightDip = 560;

    private readonly IntPtr _hwnd;
    private readonly AppWindow _appWindow;
    private readonly ThemeSettings _themeSettings;
    private readonly MainViewModel _viewModel;
    private readonly string? _stressOutputDir;
    private readonly StressTestDownloaderClient? _stressClient;
    private bool _stressRunStarted;
    private bool _coreShutdownDone;
    private bool _appUpdateChecksStarted;

    public MainWindow(string? stressOutputDir = null)
    {
        InitializeComponent();

        _stressOutputDir = string.IsNullOrWhiteSpace(stressOutputDir) ? null : stressOutputDir;
        _hwnd = WindowNative.GetWindowHandle(this);
        var windowId = Win32Interop.GetWindowIdFromWindow(_hwnd);
        _appWindow = AppWindow.GetFromWindowId(windowId);
        _themeSettings = ThemeSettings.CreateForWindowId(windowId);

        ConfigureWindowChrome();

        IDownloaderClient client;
        IFilePickerService filePicker;
        IExplorerService explorer;
        ITaskbarProgressService taskbar;
        INotificationService notifications;
        IClipboardService clipboard;
        IAppUpdateHost? appUpdateHost = null;

        if (_stressOutputDir is not null)
        {
            _stressClient = new StressTestDownloaderClient();
            client = _stressClient;
            filePicker = new NoOpFilePickerService();
            explorer = new NoOpExplorerService();
            taskbar = new NoOpTaskbarProgressService();
            notifications = new NoOpNotificationService();
            clipboard = new NoOpClipboardService();
        }
        else
        {
            var bundledBinDir = Path.Combine(AppContext.BaseDirectory, "bin");
            var eventBridge = new CoreEventBridge(DispatcherQueue);
            client = new Native.UniFfiClientAdapter(bundledBinDir, eventBridge);
            filePicker = new FolderPickerService(_hwnd);
            explorer = new ExplorerService();
            taskbar = new TaskbarProgressService(_hwnd);
            notifications = new ToastNotificationService();
            clipboard = new ClipboardService();
            appUpdateHost = new AppUpdateHostService(ShutdownCore);
        }

        _viewModel = new MainViewModel(
            client,
            filePicker,
            explorer,
            taskbar,
            notifications,
            clipboard,
            themeService: this,
            appUpdateHost: appUpdateHost);

        MainContentPage.Initialize(_viewModel);
        _viewModel.Initialize();

        RootGrid.ActualThemeChanged += (_, _) => UpdateTitleBarCaptionColors();
        // Turning High Contrast on or off doesn't raise ActualThemeChanged.
        _themeSettings.Changed += (_, _) => DispatcherQueue.TryEnqueue(UpdateTitleBarCaptionColors);
        RootGrid.Loaded += OnRootGridLoaded;
        Closed += OnWindowClosed;
    }

    private async void OnRootGridLoaded(object sender, RoutedEventArgs e)
    {
        if (RootGrid.XamlRoot is not null)
        {
            RootGrid.XamlRoot.Changed += (_, _) =>
            {
                var scale = RootGrid.XamlRoot.RasterizationScale;
                UpdateMinimumWindowSize(scale);
                UpdateTitleBarRightInset(scale);
            };
            var initialScale = RootGrid.XamlRoot.RasterizationScale;
            UpdateMinimumWindowSize(initialScale);
            UpdateTitleBarRightInset(initialScale);
        }

        RootGrid.SizeChanged += (_, _) =>
        {
            var scale = RootGrid.XamlRoot?.RasterizationScale ?? GetWindowDpiScale();
            UpdateTitleBarRightInset(scale);
        };

        // App self-update (docs/specs/APP_UPDATES.md §4): start background checks once the window is shown.
        // Never in --ui-stress-test runs, which use an isolated in-memory client.
        if (_stressOutputDir is null && !_appUpdateChecksStarted)
        {
            _appUpdateChecksStarted = true;
            _viewModel.StartAutomaticAppUpdateChecks();
        }

        if (_stressOutputDir is not null && _stressClient is not null && !_stressRunStarted)
        {
            _stressRunStarted = true;
            var exitCode = 1;
            try
            {
                var runner = new UiStressTestRunner(
                    _hwnd,
                    _appWindow,
                    RootGrid,
                    MainContentPage,
                    _viewModel,
                    _stressClient,
                    _stressOutputDir);
                exitCode = await runner.RunAsync();
            }
            catch (Exception ex)
            {
                try
                {
                    Directory.CreateDirectory(_stressOutputDir);
                    await File.WriteAllTextAsync(Path.Combine(_stressOutputDir, "crash.txt"), ex.ToString());
                }
                catch
                {
                    // Ignore logging failure.
                }
            }
            finally
            {
                Environment.ExitCode = exitCode;
                Close();
            }
        }
    }

    public void ApplyTheme(ThemePreference preference)
    {
        var elementTheme = preference switch
        {
            ThemePreference.Light => ElementTheme.Light,
            ThemePreference.Dark => ElementTheme.Dark,
            _ => ElementTheme.Default,
        };

        RootGrid.RequestedTheme = elementTheme;
        UpdateTitleBarCaptionColors();
    }

    internal void BringToForeground()
    {
        if (_appWindow.Presenter is OverlappedPresenter { State: OverlappedPresenterState.Minimized } presenter)
        {
            presenter.Restore();
        }

        Activate();
        _ = SetForegroundWindow(_hwnd);
    }

    public void ShutdownCore()
    {
        if (_coreShutdownDone)
        {
            return;
        }

        _coreShutdownDone = true;
        _viewModel.Shutdown();
    }

    private void OnWindowClosed(object sender, WindowEventArgs args)
    {
        ShutdownCore();
    }

    private void ConfigureWindowChrome()
    {
        ExtendsContentIntoTitleBar = true;
        SetTitleBar(MainContentPage.TitleBarDragRegion);

        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            // Tall caption buttons are 48 DIPs high, the same as MainPage's header strip.
            _appWindow.TitleBar.PreferredHeightOption = TitleBarHeightOption.Tall;
        }

        _appWindow.Title = "Dabbler";
        var iconPath = Path.Combine(AppContext.BaseDirectory, "Assets", "app-icon.ico");
        if (File.Exists(iconPath))
        {
            _appWindow.SetIcon(iconPath);
        }

        var scale = GetWindowDpiScale();
        _appWindow.Resize(new SizeInt32(
            (int)Math.Round(DefaultWidthDip * scale),
            (int)Math.Round(DefaultHeightDip * scale)));

        UpdateMinimumWindowSize(scale);
        UpdateTitleBarRightInset(scale);
        UpdateTitleBarCaptionColors();
    }

    private void UpdateTitleBarRightInset(double scale)
    {
        if (scale <= 0)
        {
            scale = 1.0;
        }

        var rightInsetDip = 138.0;
        if (AppWindowTitleBar.IsCustomizationSupported())
        {
            var rawRightInset = _appWindow.TitleBar.RightInset;
            if (rawRightInset > 0)
            {
                rightInsetDip = rawRightInset / scale;
            }
        }

        MainContentPage.UpdateCaptionButtonsInset(rightInsetDip);
    }

    private void UpdateMinimumWindowSize(double scale)
    {
        if (scale <= 0)
        {
            scale = 1.0;
        }

        if (_appWindow.Presenter is OverlappedPresenter presenter)
        {
            presenter.PreferredMinimumWidth = (int)Math.Round(MinWidthDip * scale);
            presenter.PreferredMinimumHeight = (int)Math.Round(MinHeightDip * scale);
        }
    }

    private double GetWindowDpiScale()
    {
        try
        {
            var dpi = GetDpiForWindow(_hwnd);
            if (dpi > 0)
            {
                return dpi / 96.0;
            }
        }
        catch
        {
            // Fallback to 1.0 if GetDpiForWindow is unavailable.
        }

        return 1.0;
    }

    [DllImport("user32.dll", ExactSpelling = true)]
    private static extern uint GetDpiForWindow(IntPtr hwnd);

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetForegroundWindow(IntPtr hwnd);

    private void UpdateTitleBarCaptionColors()
    {
        var isDark = RootGrid.RequestedTheme switch
        {
            ElementTheme.Dark => true,
            ElementTheme.Light => false,
            _ => RootGrid.ActualTheme == ElementTheme.Dark,
        };

        var isHighContrast = IsHighContrastEnabled();
        App.CurrentThemeDictionaryKey = isHighContrast
            ? "HighContrast"
            : isDark ? "Dark" : "Light";

        MainContentPage?.NotifyThemeChanged();

        if (!AppWindowTitleBar.IsCustomizationSupported())
        {
            return;
        }

        var titleBar = _appWindow.TitleBar;
        titleBar.ButtonBackgroundColor = Colors.Transparent;
        titleBar.ButtonInactiveBackgroundColor = Colors.Transparent;
        titleBar.ButtonForegroundColor = isDark ? Colors.White : Colors.Black;
        titleBar.ButtonHoverForegroundColor = isDark ? Colors.White : Colors.Black;
        titleBar.ButtonPressedForegroundColor = isDark ? Colors.White : Colors.Black;
        titleBar.ButtonInactiveForegroundColor = isDark
            ? Windows.UI.Color.FromArgb(0x99, 0xFF, 0xFF, 0xFF)
            : Windows.UI.Color.FromArgb(0x99, 0x00, 0x00, 0x00);
    }

    private static bool IsHighContrastEnabled()
    {
        try
        {
            return new AccessibilitySettings().HighContrast;
        }
        catch
        {
            return false;
        }
    }
}
