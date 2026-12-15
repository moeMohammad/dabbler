using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Views.Controls;

/// <summary>
/// Minimal monochrome vector source glyph rendering either the YouTube rounded-rectangle play mark
/// or the authentic Instagram rounded-square camera mark on a 24x24 canvas.
/// </summary>
public sealed partial class SourceIcon : UserControl
{
    public static readonly DependencyProperty TargetProperty = DependencyProperty.Register(
        nameof(Target),
        typeof(DownloadTarget),
        typeof(SourceIcon),
        new PropertyMetadata(DownloadTarget.YouTube, OnTargetChanged));

    public static readonly DependencyProperty IconSizeProperty = DependencyProperty.Register(
        nameof(IconSize),
        typeof(double),
        typeof(SourceIcon),
        new PropertyMetadata(14d));

    public SourceIcon()
    {
        InitializeComponent();
        UpdateVisibleGlyph();
    }

    public DownloadTarget Target
    {
        get => (DownloadTarget)GetValue(TargetProperty);
        set => SetValue(TargetProperty, value);
    }

    public double IconSize
    {
        get => (double)GetValue(IconSizeProperty);
        set => SetValue(IconSizeProperty, value);
    }

    private static void OnTargetChanged(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is SourceIcon icon)
        {
            icon.UpdateVisibleGlyph();
        }
    }

    private void UpdateVisibleGlyph()
    {
        var isInstagram = Target == DownloadTarget.Instagram;
        YouTubeGlyphCanvas.Visibility = isInstagram ? Visibility.Collapsed : Visibility.Visible;
        InstagramGlyphCanvas.Visibility = isInstagram ? Visibility.Visible : Visibility.Collapsed;
    }
}
