using Microsoft.UI.Dispatching;
using Microsoft.UI.Xaml;
using Microsoft.Windows.AppNotifications;

namespace UniversalDownloader;

/// <summary>
/// WinUI 3 application entrypoint for Universal Downloader.
/// Coordinates native AppNotificationManager lifecycle and clean shutdown of the Rust core.
/// </summary>
public partial class App : Application
{
    private MainWindow? _mainWindow;

    /// <summary>
    /// Tracks the active effective theme dictionary key (<c>"Light"</c>, <c>"Dark"</c>,
    /// or <c>"HighContrast"</c>) so value converters resolve theme-accurate brushes even
    /// when <c>RootGrid.RequestedTheme</c> overrides the OS theme dynamically.
    /// </summary>
    public static string CurrentThemeDictionaryKey { get; internal set; } = "Light";

    public App()
    {
        InitializeComponent();
        UnhandledException += OnUnhandledException;
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var stressOutputDir = ResolveStressTestOutputDir();

        if (string.IsNullOrWhiteSpace(stressOutputDir))
        {
            try
            {
                // Subscribe before Register(): without a handler, Windows starts a second Dabbler.exe
                // for every toast click. The event arrives on a background thread.
                var dispatcherQueue = DispatcherQueue.GetForCurrentThread();
                AppNotificationManager.Default.NotificationInvoked += (_, _) =>
                    dispatcherQueue.TryEnqueue(() => _mainWindow?.BringToForeground());
                AppNotificationManager.Default.Register();
            }
            catch
            {
                // Toast notification registration is optional in headless/restricted environments.
            }
        }

        _mainWindow = new MainWindow(stressOutputDir);
        _mainWindow.Closed += (_, _) =>
        {
            if (string.IsNullOrWhiteSpace(stressOutputDir))
            {
                try
                {
                    AppNotificationManager.Default.Unregister();
                }
                catch
                {
                    // Best-effort cleanup on shutdown.
                }
            }
        };
        _mainWindow.Activate();
    }

    private static string? ResolveStressTestOutputDir()
    {
        var cmdArgs = Environment.GetCommandLineArgs();
        for (var i = 0; i < cmdArgs.Length; i++)
        {
            if (string.Equals(cmdArgs[i], "--ui-stress-test", StringComparison.OrdinalIgnoreCase) &&
                i + 1 < cmdArgs.Length &&
                !string.IsNullOrWhiteSpace(cmdArgs[i + 1]))
            {
                return cmdArgs[i + 1];
            }
        }

        return null;
    }

    private void OnUnhandledException(object sender, Microsoft.UI.Xaml.UnhandledExceptionEventArgs e)
    {
        // Ensure child sidecar process trees are cleaned up before termination.
        _mainWindow?.ShutdownCore();
    }
}
