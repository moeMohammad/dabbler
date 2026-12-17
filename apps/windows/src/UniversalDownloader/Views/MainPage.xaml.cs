using System.ComponentModel;
using System.Numerics;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using Windows.ApplicationModel.DataTransfer;
using Windows.System;
using Windows.UI;

namespace UniversalDownloader.Views;

public sealed partial class MainPage : Page
{
    private const double InlineSidebarBreakpointDip = 820.0;
    private const double WideSidebarThresholdDip = 920.0;
    private const double SidebarWidthDip = 330.0;
    private const double CompactInlineSidebarWidthDip = 316.0;
    private const double MinOverlaySidebarWidthDip = 260.0;
    private const double MinOverlayMarginDip = 40.0;
    private const double CompactMainPaneThresholdDip = 540.0;

    private readonly ThemeShadow _overlayShadow = new();

    public MainViewModel? ViewModel { get; private set; }

    public UIElement TitleBarDragRegion => AppTitleBar;

    internal Grid WorkbenchRootControl => WorkbenchRoot;
    internal ScrollViewer MainScrollViewerControl => MainScrollViewer;
    internal Border SidebarHostControl => SidebarHost;
    internal Border OverlayBackdropControl => OverlayBackdrop;
    internal ColumnDefinition InlineSidebarColumnDef => InlineSidebarColumn;
    internal StackPanel HeaderActionsPanelControl => HeaderActionsPanel;
    internal double CaptionButtonsRightInsetDip => CaptionButtonsColumn.Width.Value;

    public void UpdateCaptionButtonsInset(double rightInsetDip)
    {
        var safeInset = Math.Max(120.0, rightInsetDip);
        if (Math.Abs(CaptionButtonsColumn.Width.Value - safeInset) > 0.5)
        {
            CaptionButtonsColumn.Width = new GridLength(safeInset);
        }
    }

    public MainPage()
    {
        InitializeComponent();
        RegisterOemAccelerators();
        ActualThemeChanged += OnActualThemeChanged;
        Loaded += OnPageLoaded;
        Unloaded += OnPageUnloaded;
    }

    public void Initialize(MainViewModel viewModel)
    {
        if (ViewModel is not null)
        {
            ViewModel.PropertyChanged -= OnViewModelPropertyChanged;
        }

        ViewModel = viewModel;
        ViewModel.PropertyChanged += OnViewModelPropertyChanged;
        DataContext = viewModel;
        Bindings.Update();
        UpdateSidebarLayout();
    }

    public void NotifyThemeChanged()
    {
        Bindings.Update();
        UpdateOverlayBackdropBrush();
        HeroCard?.RefreshThemeBrushes();
        StatusCard?.RefreshThemeBrushes();
        QueueRail?.RefreshThemeBrushes();
        LogExpander?.RefreshThemeBrushes();
    }

    private void OnPageLoaded(object sender, RoutedEventArgs e)
    {
        if (!_overlayShadow.Receivers.Contains(OverlayBackdrop))
        {
            _overlayShadow.Receivers.Add(OverlayBackdrop);
        }

        UpdateOverlayBackdropBrush();
        UpdateSidebarLayout();
        HeroCard.FocusUrlInput();
    }

    private void OnPageUnloaded(object sender, RoutedEventArgs e)
    {
        if (ViewModel is not null)
        {
            ViewModel.PropertyChanged -= OnViewModelPropertyChanged;
        }
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MainViewModel.IsDownloadsSidebarOpen))
        {
            UpdateSidebarLayout();
        }
    }

    private void OnWorkbenchSizeChanged(object sender, SizeChangedEventArgs e)
    {
        UpdateSidebarLayout();
    }

    private void OnOverlayBackdropTapped(object sender, TappedRoutedEventArgs e)
    {
        if (ViewModel is { IsDownloadsSidebarOpen: true })
        {
            ViewModel.IsDownloadsSidebarOpen = false;
        }
    }

    private void OnWorkbenchKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Escape &&
            ViewModel is { IsDownloadsSidebarOpen: true } &&
            WorkbenchRoot.ActualWidth < InlineSidebarBreakpointDip)
        {
            ViewModel.IsDownloadsSidebarOpen = false;
            e.Handled = true;
        }
    }

    private void UpdateOverlayBackdropBrush()
    {
        var isLight = string.Equals(App.CurrentThemeDictionaryKey, "Light", StringComparison.Ordinal);
        OverlayBackdrop.Background = new SolidColorBrush(
            isLight ? Color.FromArgb(0x2E, 0x00, 0x00, 0x00) : Color.FromArgb(0x5C, 0x00, 0x00, 0x00));
    }

    private void UpdateSidebarLayout()
    {
        var availableWidth = WorkbenchRoot.ActualWidth;
        var isOpen = ViewModel?.IsDownloadsSidebarOpen == true;
        double reservedInlineWidth = 0;

        if (!isOpen)
        {
            InlineSidebarColumn.Width = new GridLength(0);
            SidebarHost.Visibility = Visibility.Collapsed;
            OverlayBackdrop.Visibility = Visibility.Collapsed;
            SidebarHost.Shadow = null;
            SidebarHost.Translation = Vector3.Zero;
        }
        else
        {
            var isWide = availableWidth >= InlineSidebarBreakpointDip;

            if (isWide)
            {
                var inlineWidth = availableWidth >= WideSidebarThresholdDip
                    ? SidebarWidthDip
                    : CompactInlineSidebarWidthDip;
                reservedInlineWidth = inlineWidth;

                InlineSidebarColumn.Width = new GridLength(inlineWidth);
                Grid.SetColumn(SidebarHost, 1);
                Grid.SetColumnSpan(SidebarHost, 1);
                SidebarHost.Width = inlineWidth;
                SidebarHost.Visibility = Visibility.Visible;
                OverlayBackdrop.Visibility = Visibility.Collapsed;
                SidebarHost.Shadow = null;
                SidebarHost.Translation = Vector3.Zero;
            }
            else
            {
                InlineSidebarColumn.Width = new GridLength(0);
                Grid.SetColumn(SidebarHost, 0);
                Grid.SetColumnSpan(SidebarHost, 2);
                var clampedWidth = availableWidth > 0
                    ? Math.Max(MinOverlaySidebarWidthDip, Math.Min(SidebarWidthDip, availableWidth - MinOverlayMarginDip))
                    : SidebarWidthDip;
                SidebarHost.Width = clampedWidth;
                SidebarHost.Visibility = Visibility.Visible;
                OverlayBackdrop.Visibility = Visibility.Visible;
                SidebarHost.Shadow = _overlayShadow;
                SidebarHost.Translation = new Vector3(0, 0, 32);
            }
        }

        // Adapt main pane padding gently when remaining pane width is compact (< 540 DIPs)
        var mainPaneWidth = availableWidth > 0 ? Math.Max(0, availableWidth - reservedInlineWidth) : 720.0;
        MainContentStack.Padding = mainPaneWidth < CompactMainPaneThresholdDip
            ? new Thickness(20, 18, 20, 18)
            : new Thickness(28, 22, 28, 20);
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
