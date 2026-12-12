using System.ComponentModel;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using UniversalDownloader.Core.ViewModels;

namespace UniversalDownloader.Views.Controls;

public sealed partial class ActivityLogExpander : UserControl
{
    public static readonly DependencyProperty ViewModelProperty = DependencyProperty.Register(
        nameof(ViewModel),
        typeof(MainViewModel),
        typeof(ActivityLogExpander),
        new PropertyMetadata(null, OnViewModelChanged));

    public ActivityLogExpander()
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
        if (d is not ActivityLogExpander expander)
        {
            return;
        }

        if (e.OldValue is MainViewModel oldVm)
        {
            oldVm.PropertyChanged -= expander.OnViewModelPropertyChanged;
        }

        if (e.NewValue is MainViewModel newVm)
        {
            newVm.PropertyChanged += expander.OnViewModelPropertyChanged;
        }

        expander.Bindings.Update();
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName == nameof(MainViewModel.ActivityLogText) && ViewModel?.IsLogExpanded == true)
        {
            LogScrollViewer.ChangeView(null, LogScrollViewer.ScrollableHeight, null, disableAnimation: true);
        }
    }
}
