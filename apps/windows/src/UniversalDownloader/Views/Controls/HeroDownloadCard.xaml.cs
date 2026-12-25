using System.ComponentModel;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Automation.Peers;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using UniversalDownloader.Converters;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;
using Windows.System;

namespace UniversalDownloader.Views.Controls;

public sealed partial class HeroDownloadCard : UserControl
{
    public static readonly DependencyProperty ViewModelProperty = DependencyProperty.Register(
        nameof(ViewModel),
        typeof(MainViewModel),
        typeof(HeroDownloadCard),
        new PropertyMetadata(null, OnViewModelChanged));

    private bool _isUrlFocused;

    public HeroDownloadCard()
    {
        InitializeComponent();
        Loaded += (_, _) =>
        {
            RefreshThemeBrushes();
            SuppressBuiltInDeleteButton(UrlTextBox);
            SuppressBuiltInDeleteButton(OutputDirTextBox);
        };
    }

    private static void SuppressBuiltInDeleteButton(DependencyObject root)
    {
        var queue = new Queue<DependencyObject>();
        queue.Enqueue(root);
        while (queue.Count > 0)
        {
            var node = queue.Dequeue();
            if (node is Button btn && string.Equals(btn.Name, "DeleteButton", StringComparison.Ordinal))
            {
                btn.MaxWidth = 0;
                btn.MinWidth = 0;
                btn.Padding = new Thickness(0);
                btn.Margin = new Thickness(0);
                btn.Opacity = 0;
                btn.IsHitTestVisible = false;
                btn.IsTabStop = false;
                return;
            }

            var count = VisualTreeHelper.GetChildrenCount(node);
            for (var i = 0; i < count; i++)
            {
                queue.Enqueue(VisualTreeHelper.GetChild(node, i));
            }
        }
    }

    public MainViewModel? ViewModel
    {
        get => (MainViewModel?)GetValue(ViewModelProperty);
        set => SetValue(ViewModelProperty, value);
    }

    public void FocusUrlInput()
    {
        UrlTextBox.Focus(FocusState.Programmatic);
        UrlTextBox.SelectAll();
    }

    public void RefreshThemeBrushes()
    {
        Bindings.Update();
        UpdateUrlWellAppearance();
        UpdatePrimaryCtaResources();
        AdvancedCookiesDrawer?.RefreshThemeBrushes();
    }

    private static void OnViewModelChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not HeroDownloadCard card)
        {
            return;
        }

        if (e.OldValue is MainViewModel oldVm)
        {
            oldVm.PropertyChanged -= card.OnViewModelPropertyChanged;
        }

        if (e.NewValue is MainViewModel newVm)
        {
            newVm.PropertyChanged += card.OnViewModelPropertyChanged;
        }

        card.RefreshThemeBrushes();
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(MainViewModel.IsDragOver):
                UpdateUrlWellAppearance();
                break;
            case nameof(MainViewModel.FormError):
                Announce(ViewModel?.FormError, AutomationNotificationProcessing.ImportantMostRecent);
                break;
            case nameof(MainViewModel.AutoSwitchHint):
                Announce(ViewModel?.AutoSwitchHint, AutomationNotificationProcessing.CurrentThenMostRecent);
                break;
        }
    }

    // AutomationProperties.LiveSetting alone is silent: XAML never raises LiveRegionChanged itself.
    private void Announce(string? message, AutomationNotificationProcessing processing)
    {
        if (!string.IsNullOrWhiteSpace(message))
        {
            FrameworkElementAutomationPeer.CreatePeerForElement(UrlTextBox)?.RaiseNotificationEvent(
                AutomationNotificationKind.Other,
                processing,
                message,
                "HeroDownloadCardStatus");
        }
    }

    private void UpdateUrlWellAppearance()
    {
        var isHighlighted = _isUrlFocused || ViewModel?.IsDragOver == true;
        UrlWellBorder.BorderThickness = isHighlighted ? new Thickness(1.5) : new Thickness(1);
        UrlWellBorder.BorderBrush = isHighlighted
            ? ThemeBrushHelper.ResolveBrush("QuietAccentBrush", Colors.RoyalBlue)
            : ThemeBrushHelper.ResolveBrush("ControlBorderBrush", Colors.Gray);
    }

    private void UpdatePrimaryCtaResources()
    {
        var baseBrush = ThemeBrushHelper.ResolveBrush("PrimaryCtaBackgroundBrush", Colors.Black);
        var hoverBrush = ThemeBrushHelper.ResolveBrush("PrimaryCtaHoverBrush", Colors.DimGray);
        var fgBrush = ThemeBrushHelper.ResolveBrush("PrimaryCtaForegroundBrush", Colors.White);

        PrimaryCtaButton.Background = baseBrush;
        PrimaryCtaButton.Foreground = fgBrush;
        PrimaryCtaButton.Resources["ButtonBackgroundPointerOver"] = hoverBrush;
        PrimaryCtaButton.Resources["ButtonBackgroundPressed"] = baseBrush;
        PrimaryCtaButton.Resources["ButtonForegroundPointerOver"] = fgBrush;
        PrimaryCtaButton.Resources["ButtonForegroundPressed"] = fgBrush;
    }

    private void OnYouTubeTargetClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectTarget(DownloadTarget.YouTube);
    }

    private void OnInstagramTargetClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectTarget(DownloadTarget.Instagram);
    }

    private void OnVideoModeClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectYouTubeMode(YouTubeMode.Video);
    }

    private void OnAudioModeClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectYouTubeMode(YouTubeMode.AudioMp3);
    }

    private void OnRes1080Click(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectResolution(VideoResolution.P1080);
    }

    private void OnRes720Click(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectResolution(VideoResolution.P720);
    }

    private void OnRes480Click(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectResolution(VideoResolution.P480);
    }

    private void OnClearUrlClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.ClearUrlCommand.Execute(null);
        UrlTextBox.Focus(FocusState.Programmatic);
    }

    private void OnUrlGotFocus(object sender, RoutedEventArgs e)
    {
        _isUrlFocused = true;
        UpdateUrlWellAppearance();
    }

    private void OnUrlLostFocus(object sender, RoutedEventArgs e)
    {
        _isUrlFocused = false;
        UpdateUrlWellAppearance();
    }

    private void OnUrlKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter && ViewModel is not null)
        {
            e.Handled = true;
            ViewModel.StartDownload();
        }
    }

    private void OnOutputDirKeyDown(object sender, KeyRoutedEventArgs e)
    {
        if (e.Key == VirtualKey.Enter && ViewModel is not null)
        {
            e.Handled = true;
            ViewModel.CommitOutputDir(OutputDirTextBox.Text);
        }
    }

    private void OnOutputDirLostFocus(object sender, RoutedEventArgs e)
    {
        ViewModel?.CommitOutputDir(OutputDirTextBox.Text);
    }
}
