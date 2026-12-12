using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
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

    private bool _syncingSelectors;

    public HeroDownloadCard()
    {
        InitializeComponent();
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
            card.SyncTargetSelector(newVm.SelectedTarget);
            card.SyncFormatSelector(newVm.YouTubeMode);
        }

        card.Bindings.Update();
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (ViewModel is null)
        {
            return;
        }

        if (e.PropertyName == nameof(MainViewModel.SelectedTarget))
        {
            SyncTargetSelector(ViewModel.SelectedTarget);
        }
        else if (e.PropertyName == nameof(MainViewModel.YouTubeMode))
        {
            SyncFormatSelector(ViewModel.YouTubeMode);
        }
    }

    private void SyncTargetSelector(DownloadTarget target)
    {
        _syncingSelectors = true;
        try
        {
            TargetSelectorBar.SelectedItem = target == DownloadTarget.Instagram
                ? InstagramTab
                : YouTubeTab;
        }
        finally
        {
            _syncingSelectors = false;
        }
    }

    private void SyncFormatSelector(YouTubeMode mode)
    {
        _syncingSelectors = true;
        try
        {
            FormatSelectorBar.SelectedItem = mode == YouTubeMode.AudioMp3
                ? AudioFormatItem
                : VideoFormatItem;
        }
        finally
        {
            _syncingSelectors = false;
        }
    }

    private void OnTargetSelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (_syncingSelectors || ViewModel is null || sender.SelectedItem is null)
        {
            return;
        }

        var selected = ReferenceEquals(sender.SelectedItem, InstagramTab)
            ? DownloadTarget.Instagram
            : DownloadTarget.YouTube;
        ViewModel.SelectTarget(selected);
    }

    private void OnFormatSelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (_syncingSelectors || ViewModel is null || sender.SelectedItem is null)
        {
            return;
        }

        var selected = ReferenceEquals(sender.SelectedItem, AudioFormatItem)
            ? YouTubeMode.AudioMp3
            : YouTubeMode.Video;
        ViewModel.SelectYouTubeMode(selected);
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
