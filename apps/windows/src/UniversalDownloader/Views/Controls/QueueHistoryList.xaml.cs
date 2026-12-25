using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;

namespace UniversalDownloader.Views.Controls;

public sealed partial class QueueHistoryList : UserControl
{
    public static readonly DependencyProperty ViewModelProperty = DependencyProperty.Register(
        nameof(ViewModel),
        typeof(MainViewModel),
        typeof(QueueHistoryList),
        new PropertyMetadata(null, OnViewModelChanged));

    public QueueHistoryList()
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
        if (ViewModel is not null && QueueListView.ItemsSource is not null)
        {
            var source = QueueListView.ItemsSource;
            QueueListView.ItemsSource = null;
            QueueListView.ItemsSource = source;
        }
    }

    private static void OnViewModelChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is QueueHistoryList list)
        {
            list.Bindings.Update();
        }
    }

    private void OnFilterAllClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectQueueFilter(QueueFilter.All);
    }

    private void OnFilterActiveClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectQueueFilter(QueueFilter.Active);
    }

    private void OnFilterHistoryClick(object sender, RoutedEventArgs e)
    {
        ViewModel?.SelectQueueFilter(QueueFilter.History);
    }

    private static QueueItemViewModel? RowItem(object sender) =>
        (sender as FrameworkElement)?.Tag as QueueItemViewModel;

    private void OnCancelRowClick(object sender, RoutedEventArgs e) => ViewModel?.CancelItem(RowItem(sender));

    private void OnRevealRowClick(object sender, RoutedEventArgs e) => ViewModel?.RevealItem(RowItem(sender));

    private void OnCopyUrlRowClick(object sender, RoutedEventArgs e) => ViewModel?.CopyItemUrl(RowItem(sender));

    private void OnRetryRowClick(object sender, RoutedEventArgs e) => ViewModel?.RetryItem(RowItem(sender));

    private void OnRemoveRowClick(object sender, RoutedEventArgs e) => ViewModel?.RemoveItem(RowItem(sender));
}
