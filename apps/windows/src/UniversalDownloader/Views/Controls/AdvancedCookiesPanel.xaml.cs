using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;

namespace UniversalDownloader.Views.Controls;

public sealed partial class AdvancedCookiesPanel : UserControl
{
    public static readonly DependencyProperty ViewModelProperty = DependencyProperty.Register(
        nameof(ViewModel),
        typeof(MainViewModel),
        typeof(AdvancedCookiesPanel),
        new PropertyMetadata(null, OnViewModelChanged));

    private bool _syncingRadios;

    public AdvancedCookiesPanel()
    {
        InitializeComponent();
    }

    public MainViewModel? ViewModel
    {
        get => (MainViewModel?)GetValue(ViewModelProperty);
        set => SetValue(ViewModelProperty, value);
    }

    private static void OnViewModelChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not AdvancedCookiesPanel panel)
        {
            return;
        }

        if (e.OldValue is MainViewModel oldVm)
        {
            oldVm.PropertyChanged -= panel.OnViewModelPropertyChanged;
        }

        if (e.NewValue is MainViewModel newVm)
        {
            newVm.PropertyChanged += panel.OnViewModelPropertyChanged;
            panel.SyncRadioSelection(newVm.AdvancedCookieSource);
        }

        panel.Bindings.Update();
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MainViewModel.AdvancedCookieSource) && ViewModel is not null)
        {
            SyncRadioSelection(ViewModel.AdvancedCookieSource);
        }
    }

    private void SyncRadioSelection(AdvancedCookieSource source)
    {
        _syncingRadios = true;
        try
        {
            CookieModeRadioButtons.SelectedIndex = source switch
            {
                AdvancedCookieSource.OtherBrowser => 1,
                AdvancedCookieSource.CookieFile => 2,
                _ => 0,
            };
        }
        finally
        {
            _syncingRadios = false;
        }
    }

    private void OnCookieModeSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_syncingRadios || ViewModel is null)
        {
            return;
        }

        ViewModel.AdvancedCookieSource = CookieModeRadioButtons.SelectedIndex switch
        {
            1 => AdvancedCookieSource.OtherBrowser,
            2 => AdvancedCookieSource.CookieFile,
            _ => AdvancedCookieSource.None,
        };
    }

    private void OnBrowserSelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (ViewModel is null)
        {
            return;
        }

        if (BrowserComboBox.SelectedItem is BrowserInfo selected && !Equals(ViewModel.SelectedBrowser, selected))
        {
            ViewModel.SelectedBrowser = selected;
        }
    }
}
