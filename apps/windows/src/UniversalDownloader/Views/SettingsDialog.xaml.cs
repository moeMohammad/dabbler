using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using UniversalDownloader.Converters;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;

namespace UniversalDownloader.Views;

public sealed partial class SettingsDialog : ContentDialog
{
    public SettingsViewModel ViewModel { get; }

    public SettingsDialog(SettingsViewModel viewModel)
    {
        ViewModel = viewModel;
        InitializeComponent();

        SectionSelectorBar.SelectedItem = ViewModel.SelectedTabIndex == 1
            ? ToolsSectionItem
            : GeneralSectionItem;
        ApplyVisibleSection();
        ApplyMatteCtaHoverBrushes();
    }

    private void ApplyMatteCtaHoverBrushes()
    {
        var baseBrush = ThemeBrushHelper.ResolveBrush("PrimaryCtaBackgroundBrush", Colors.Black);
        var hoverBrush = ThemeBrushHelper.ResolveBrush("PrimaryCtaHoverBrush", Colors.DimGray);
        var fgBrush = ThemeBrushHelper.ResolveBrush("PrimaryCtaForegroundBrush", Colors.White);

        UpdateYtDlpButton.Resources["ButtonBackgroundPointerOver"] = hoverBrush;
        UpdateYtDlpButton.Resources["ButtonBackgroundPressed"] = baseBrush;
        UpdateYtDlpButton.Resources["ButtonForegroundPointerOver"] = fgBrush;
        UpdateYtDlpButton.Resources["ButtonForegroundPressed"] = fgBrush;
    }

    private void OnSectionSelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        ViewModel.SelectedTabIndex = ReferenceEquals(sender.SelectedItem, ToolsSectionItem) ? 1 : 0;
        ApplyVisibleSection();
    }

    private void ApplyVisibleSection()
    {
        var showTools = ViewModel.SelectedTabIndex == 1;
        GeneralPanel.Visibility = showTools ? Visibility.Collapsed : Visibility.Visible;
        ToolsPanel.Visibility = showTools ? Visibility.Visible : Visibility.Collapsed;
    }

    private void OnSystemThemeClick(object sender, RoutedEventArgs e)
    {
        ViewModel.SelectTheme(ThemePreference.System);
    }

    private void OnLightThemeClick(object sender, RoutedEventArgs e)
    {
        ViewModel.SelectTheme(ThemePreference.Light);
    }

    private void OnDarkThemeClick(object sender, RoutedEventArgs e)
    {
        ViewModel.SelectTheme(ThemePreference.Dark);
    }

    private void OnPrimaryButtonClick(ContentDialog sender, ContentDialogButtonClickEventArgs args)
    {
        if (!ViewModel.SaveSettings())
        {
            args.Cancel = true;
        }
    }
}
