using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Media;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Converters;

public sealed class BoolToNullableBoolConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is bool b ? (bool?)b : (bool?)false;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        value is bool b && b;
}

public sealed class BoolToVisibilityConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? Visibility.Visible : Visibility.Collapsed;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        value is Visibility.Visible;
}

public sealed class InverseBoolToVisibilityConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? Visibility.Collapsed : Visibility.Visible;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        value is not Visibility.Visible;
}

public sealed class NullOrEmptyToVisibilityConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is string text && !string.IsNullOrWhiteSpace(text)
            ? Visibility.Visible
            : Visibility.Collapsed;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class ResolutionLabelConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is VideoResolution resolution
            ? DisplayFormatters.FormatResolutionLabel(resolution)
            : string.Empty;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class ThemeLabelConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is ThemePreference theme
            ? DisplayFormatters.FormatThemeLabel(theme)
            : string.Empty;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class YouTubeModeLabelConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is YouTubeMode mode
            ? mode == YouTubeMode.AudioMp3 ? "Audio MP3 (192 kbps)" : "Video (MP4)"
            : string.Empty;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class JobStateToBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language)
    {
        var key = value is JobState state
            ? state switch
            {
                JobState.Completed => "SuccessTextBrush",
                JobState.Failed => "DangerTextBrush",
                JobState.Preparing or JobState.Downloading or JobState.Processing => "BrandAccentBrush",
                JobState.Cancelled => "WarningTextBrush",
                _ => "TextFillColorSecondaryBrush",
            }
            : "TextFillColorSecondaryBrush";

        return LookupBrush(key);
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();

    private static Brush LookupBrush(string key) =>
        Application.Current.Resources.TryGetValue(key, out var brush) && brush is Brush resolved
            ? resolved
            : new SolidColorBrush(Colors.Gray);
}

public sealed class JobStateToBackgroundBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language)
    {
        var key = value is JobState state
            ? state switch
            {
                JobState.Completed => "SuccessBackgroundBrush",
                JobState.Failed => "DangerBackgroundBrush",
                JobState.Cancelled => "WarningBackgroundBrush",
                _ => "SubtleFillColorSecondaryBrush",
            }
            : "SubtleFillColorSecondaryBrush";

        return Application.Current.Resources.TryGetValue(key, out var brush) && brush is Brush resolved
            ? resolved
            : new SolidColorBrush(Colors.Transparent);
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class SidecarHealthToBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language)
    {
        var key = value is SidecarHealth health
            ? health switch
            {
                SidecarHealth.Ready => "SuccessTextBrush",
                SidecarHealth.Updating => "BrandAccentBrush",
                SidecarHealth.Degraded => "WarningTextBrush",
                SidecarHealth.Missing => "DangerTextBrush",
                _ => "TextFillColorSecondaryBrush",
            }
            : "TextFillColorSecondaryBrush";

        return Application.Current.Resources.TryGetValue(key, out var brush) && brush is Brush resolved
            ? resolved
            : new SolidColorBrush(Colors.Gray);
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class TargetToGlyphConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is DownloadTarget target && target == DownloadTarget.Instagram
            ? "\uE722" // Camera glyph
            : "\uE714"; // Video glyph

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}
