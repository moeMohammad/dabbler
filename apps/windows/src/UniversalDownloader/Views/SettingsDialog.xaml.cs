using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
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

    private void OnPrimaryButtonClick(ContentDialog sender, ContentDialogButtonClickEventArgs args)
    {
        if (!ViewModel.SaveSettings())
        {
            args.Cancel = true;
        }
    }
}
