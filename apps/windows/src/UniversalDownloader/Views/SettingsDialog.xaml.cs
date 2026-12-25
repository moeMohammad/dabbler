using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using UniversalDownloader.Converters;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;

namespace UniversalDownloader.Views;

public sealed partial class SettingsDialog : ContentDialog
{
    public SettingsViewModel ViewModel { get; }

    private bool _isInitializingSelection = true;

    public SettingsDialog(SettingsViewModel viewModel)
    {
        ViewModel = viewModel;
        InitializeComponent();

        SyncSelectedSection();
        Loaded += (_, _) =>
        {
            SyncSelectedSection();
            var activeItem = ViewModel.SelectedTabIndex == 1 ? ToolsSectionItem : GeneralSectionItem;
            activeItem.Focus(FocusState.Programmatic);
        };
        ThemeBrushHelper.ApplyPrimaryCtaStateBrushes(UpdateYtDlpButton);
    }

    private void SyncSelectedSection()
    {
        _isInitializingSelection = true;
        try
        {
            var openTools = ViewModel.SelectedTabIndex == 1;
            GeneralSectionItem.IsSelected = !openTools;
            ToolsSectionItem.IsSelected = openTools;
            SectionSelectorBar.SelectedItem = openTools ? ToolsSectionItem : GeneralSectionItem;
            ApplyVisibleSection();
        }
        finally
        {
            _isInitializingSelection = false;
        }
    }

    private void OnSectionSelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (_isInitializingSelection || sender.SelectedItem is null)
        {
            return;
        }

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
