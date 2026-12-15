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

    public AdvancedCookiesPanel()
    {
        InitializeComponent();
    }

    public MainViewModel? ViewModel
    {
        get => (MainViewModel?)GetValue(ViewModelProperty);
        set => SetValue(ViewModelProperty, value);
    }

    public void RefreshThemeBrushes()
    {
        Bindings.Update();
    }

    private static void OnViewModelChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is AdvancedCookiesPanel panel)
        {
            panel.Bindings.Update();
        }
    }

    private void OnNoneModeClick(object sender, RoutedEventArgs e)
    {
        if (ViewModel is not null)
        {
            ViewModel.AdvancedCookieSource = AdvancedCookieSource.None;
        }
    }

    private void OnBrowserModeClick(object sender, RoutedEventArgs e)
    {
        if (ViewModel is not null)
        {
            ViewModel.AdvancedCookieSource = AdvancedCookieSource.OtherBrowser;
        }
    }

    private void OnCookieFileModeClick(object sender, RoutedEventArgs e)
    {
        if (ViewModel is not null)
        {
            ViewModel.AdvancedCookieSource = AdvancedCookieSource.CookieFile;
        }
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
