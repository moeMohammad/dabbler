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

    public App()
    {
        InitializeComponent();
        UnhandledException += OnUnhandledException;
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        try
        {
            AppNotificationManager.Default.Register();
        }
        catch
        {
            // Toast notification registration is optional in headless/restricted environments.
        }

        _mainWindow = new MainWindow();
        _mainWindow.Closed += (_, _) =>
        {
            try
            {
                AppNotificationManager.Default.Unregister();
            }
            catch
            {
                // Best-effort cleanup on shutdown.
            }
        };
        _mainWindow.Activate();
    }

    private void OnUnhandledException(object sender, Microsoft.UI.Xaml.UnhandledExceptionEventArgs e)
    {
        // Ensure child sidecar process trees are cleaned up before termination.
        _mainWindow?.ShutdownCore();
    }
}
