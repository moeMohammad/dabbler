using System.Diagnostics.CodeAnalysis;
using System.Runtime.InteropServices;
using Microsoft.UI;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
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
    private readonly MainViewModel _viewModel;
    private bool _coreShutdownDone;

    public MainWindow()
    {
        InitializeComponent();

        _hwnd = WindowNative.GetWindowHandle(this);
        var windowId = Win32Interop.GetWindowIdFromWindow(_hwnd);
        _appWindow = AppWindow.GetFromWindowId(windowId);

        ConfigureWindowChrome();

        var bundledBinDir = Path.Combine(AppContext.BaseDirectory, "bin");
        var eventBridge = new CoreEventBridge(DispatcherQueue);
        var client = new Native.UniFfiClientAdapter(bundledBinDir, eventBridge);

        var filePicker = new FolderPickerService(_hwnd);
        var explorer = new ExplorerService();
        var taskbar = new TaskbarProgressService(_hwnd);
        var notifications = new ToastNotificationService();
        var clipboard = new ClipboardService();

        _viewModel = new MainViewModel(
            client,
            filePicker,
            explorer,
            taskbar,
            notifications,
            clipboard,
            themeService: this);

        MainContentPage.Initialize(_viewModel);
        _viewModel.Initialize();

        RootGrid.ActualThemeChanged += (_, _) => UpdateTitleBarCaptionColors();
        RootGrid.Loaded += OnRootGridLoaded;
        Closed += OnWindowClosed;
    }

    private void OnRootGridLoaded(object sender, RoutedEventArgs e)
    {
        if (RootGrid.XamlRoot is not null)
        {
            RootGrid.XamlRoot.Changed += (_, _) => UpdateMinimumWindowSize(RootGrid.XamlRoot.RasterizationScale);
            UpdateMinimumWindowSize(RootGrid.XamlRoot.RasterizationScale);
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
        SetTitleBar(AppTitleBar);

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

        UpdateTitleBarCaptionColors();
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
