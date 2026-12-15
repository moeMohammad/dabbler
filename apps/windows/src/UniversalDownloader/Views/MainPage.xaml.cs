using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;

namespace UniversalDownloader.Views;

public sealed partial class MainPage : Page
{
    public MainViewModel? ViewModel { get; private set; }

    public MainPage()
    {
        InitializeComponent();
        RegisterOemAccelerators();
        ActualThemeChanged += OnActualThemeChanged;
    }

    public void Initialize(MainViewModel viewModel)
    {
        ViewModel = viewModel;
        DataContext = viewModel;
        Bindings.Update();
    }

    public void NotifyThemeChanged()
    {
        Bindings.Update();
        HeroCard?.RefreshThemeBrushes();
        StatusCard?.RefreshThemeBrushes();
        QueueRail?.RefreshThemeBrushes();
        LogExpander?.RefreshThemeBrushes();
    }

    private void OnActualThemeChanged(FrameworkElement sender, object args)
    {
        NotifyThemeChanged();
    }

    private void OnWorkbenchDragOver(object sender, DragEventArgs e)
    {
        if (e.DataView.Contains(StandardDataFormats.WebLink) ||
            e.DataView.Contains(StandardDataFormats.Uri) ||
            e.DataView.Contains(StandardDataFormats.Text))
        {
            e.AcceptedOperation = DataPackageOperation.Copy;
            if (e.DragUIOverride is not null)
            {
                e.DragUIOverride.Caption = "Drop link to capture";
                e.DragUIOverride.IsCaptionVisible = true;
                e.DragUIOverride.IsGlyphVisible = false;
            }

            if (ViewModel is not null)
            {
                ViewModel.IsDragOver = true;
            }
        }
    }

    private void OnWorkbenchDragLeave(object sender, DragEventArgs e)
    {
        if (ViewModel is not null)
        {
            ViewModel.IsDragOver = false;
        }
    }

    private async void OnWorkbenchDrop(object sender, DragEventArgs e)
    {
        if (ViewModel is not null)
        {
            ViewModel.IsDragOver = false;
        }

        try
        {
            string? dropped = null;
            if (e.DataView.Contains(StandardDataFormats.WebLink))
            {
                var uri = await e.DataView.GetWebLinkAsync();
                dropped = uri?.AbsoluteUri;
            }
            else if (e.DataView.Contains(StandardDataFormats.Uri))
            {
                var uri = await e.DataView.GetUriAsync();
                dropped = uri?.AbsoluteUri;
            }
            else if (e.DataView.Contains(StandardDataFormats.Text))
            {
                dropped = await e.DataView.GetTextAsync();
            }

            if (!string.IsNullOrWhiteSpace(dropped))
            {
                ViewModel?.AcceptDroppedText(dropped);
                HeroCard.FocusUrlInput();
            }
        }
        catch
        {
            // Ignore unsupported or malformed drag payloads from external apps.
        }
    }

    private void RegisterOemAccelerators()
    {
        // Ctrl + , (OEM Comma = 0xBC / 188): Open Settings
        var settingsAccelerator = new KeyboardAccelerator
        {
            Key = (VirtualKey)188,
            Modifiers = VirtualKeyModifiers.Control,
        };
        settingsAccelerator.Invoked += OnOpenSettingsAccelerator;
        KeyboardAccelerators.Add(settingsAccelerator);

        // Ctrl + . (OEM Period = 0xBE / 190): Cancel Active Download
        var cancelAccelerator = new KeyboardAccelerator
        {
            Key = (VirtualKey)190,
            Modifiers = VirtualKeyModifiers.Control,
        };
        cancelAccelerator.Invoked += OnCancelActiveAccelerator;
        KeyboardAccelerators.Add(cancelAccelerator);
    }

    private async void OnSettingsClick(object sender, RoutedEventArgs e)
    {
        await ShowSettingsDialogAsync(openToolsTab: false);
    }

    private async void OnToolsChipClick(object sender, RoutedEventArgs e)
    {
        await ShowSettingsDialogAsync(openToolsTab: true);
    }

    private async Task ShowSettingsDialogAsync(bool openToolsTab)
    {
        if (ViewModel is null || XamlRoot is null)
        {
            return;
        }

        ViewModel.Settings.LoadFromClient();
        ViewModel.Settings.SelectedTabIndex = openToolsTab ? 1 : 0;

        var dialog = new SettingsDialog(ViewModel.Settings)
        {
            XamlRoot = XamlRoot,
            RequestedTheme = ActualTheme,
        };

        await dialog.ShowAsync();
    }

    private void OnFocusUrlAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        HeroCard.FocusUrlInput();
        args.Handled = true;
    }

    private async void OnPasteAndFocusAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        HeroCard.FocusUrlInput();
        if (ViewModel is not null)
        {
            await ViewModel.PasteUrlCommand.ExecuteAsync(null);
        }
    }

    private void OnSwitchYouTubeAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        ViewModel?.SelectTarget(DownloadTarget.YouTube);
        args.Handled = true;
    }

    private void OnSwitchInstagramAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        ViewModel?.SelectTarget(DownloadTarget.Instagram);
        args.Handled = true;
    }

    private async void OnBrowseFolderAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        if (ViewModel is not null)
        {
            await ViewModel.BrowseOutputDirCommand.ExecuteAsync(null);
        }
    }

    private void OnToggleLogAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        ViewModel?.ToggleLog();
        args.Handled = true;
    }

    private void OnToggleSidebarAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        ViewModel?.ToggleDownloadsSidebar();
        args.Handled = true;
    }

    private async void OnOpenSettingsAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        args.Handled = true;
        await ShowSettingsDialogAsync(openToolsTab: false);
    }

    private void OnCancelActiveAccelerator(KeyboardAccelerator sender, KeyboardAcceleratorInvokedEventArgs args)
    {
        if (ViewModel is { CanCancelDisplayedJob: true })
        {
            ViewModel.CancelDisplayedJob();
            args.Handled = true;
        }
    }
}
