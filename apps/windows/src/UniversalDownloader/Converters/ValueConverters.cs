using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Data;
using Microsoft.UI.Xaml.Media;
using UniversalDownloader.Core.Models;
using Windows.UI;

namespace UniversalDownloader.Converters;

/// <summary>
/// Resolves ThemeDictionary brushes safely with dynamic in-app Light/Dark/HighContrast support.
/// </summary>
internal static class ThemeBrushHelper
{
    public static Brush ResolveBrush(string key, Color fallbackColor)
    {
        var resources = Application.Current?.Resources;
        if (resources is not null)
        {
            var themeKey = App.CurrentThemeDictionaryKey;
            if (resources.ThemeDictionaries.TryGetValue(themeKey, out var dictObj) &&
                dictObj is ResourceDictionary themeDict &&
                themeDict.TryGetValue(key, out var themedValue) &&
                themedValue is Brush themedBrush)
            {
                return themedBrush;
            }

            if (resources.TryGetValue(key, out var value) && value is Brush resolvedBrush)
            {
                return resolvedBrush;
            }
        }

        return new SolidColorBrush(fallbackColor);
    }
}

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
                JobState.Preparing or JobState.Downloading or JobState.Processing => "QuietAccentBrush",
                _ => "SecondaryTextBrush",
            }
            : "SecondaryTextBrush";

        return ThemeBrushHelper.ResolveBrush(key, Colors.Gray);
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class TransferToneToBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language)
    {
        var key = value is TransferTone tone
            ? tone switch
            {
                TransferTone.Accent => "QuietAccentBrush",
                TransferTone.Success => "SuccessTextBrush",
                TransferTone.Danger => "DangerTextBrush",
                _ => "TertiaryTextBrush",
            }
            : "TertiaryTextBrush";

        return ThemeBrushHelper.ResolveBrush(key, Colors.Gray);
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
                SidecarHealth.Updating => "QuietAccentBrush",
                SidecarHealth.Degraded => "WarningTextBrush",
                SidecarHealth.Missing => "DangerTextBrush",
                _ => "TertiaryTextBrush",
            }
            : "TertiaryTextBrush";

        return ThemeBrushHelper.ResolveBrush(key, Colors.Gray);
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class SidecarHealthToHeaderBgConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is SidecarHealth health
            ? health switch
            {
                SidecarHealth.Degraded => ThemeBrushHelper.ResolveBrush("WarningBackgroundBrush", Colors.Transparent),
                SidecarHealth.Missing => ThemeBrushHelper.ResolveBrush("DangerBackgroundBrush", Colors.Transparent),
                _ => new SolidColorBrush(Colors.Transparent),
            }
            : new SolidColorBrush(Colors.Transparent);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class SidecarHealthToHeaderTextBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language)
    {
        var key = value is SidecarHealth health
            ? health switch
            {
                SidecarHealth.Degraded => "WarningTextBrush",
                SidecarHealth.Missing => "DangerTextBrush",
                _ => "SecondaryTextBrush",
            }
            : "SecondaryTextBrush";

        return ThemeBrushHelper.ResolveBrush(key, Colors.Gray);
    }

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToSegmentBackgroundConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true
            ? ThemeBrushHelper.ResolveBrush("ControlActiveBrush", Colors.White)
            : new SolidColorBrush(Colors.Transparent);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToSegmentForegroundConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        ThemeBrushHelper.ResolveBrush(
            value is true ? "PrimaryTextBrush" : "SecondaryTextBrush",
            Colors.Gray);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

/// <summary>
/// Accessible name for a segment button. Plain buttons have no selection pattern, so without this
/// the current choice is conveyed by colour only.
/// </summary>
public sealed class SelectedNameConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? $"{parameter}, selected" : $"{parameter}";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToSidebarButtonBgConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true
            ? ThemeBrushHelper.ResolveBrush("ControlTrackBrush", Colors.Transparent)
            : new SolidColorBrush(Colors.Transparent);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToUnderlineBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true
            ? ThemeBrushHelper.ResolveBrush("PrimaryTextBrush", Colors.Black)
            : new SolidColorBrush(Colors.Transparent);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToInfoBarSeverityConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? InfoBarSeverity.Error : InfoBarSeverity.Informational;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToToolAvailabilityGlyphConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? "\uE73E" : "\uE7BA";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToToolAvailabilityBrushConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        ThemeBrushHelper.ResolveBrush(
            value is true ? "SuccessTextBrush" : "WarningTextBrush",
            Colors.Gray);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToChevronGlyphConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? "\uE70D" : "\uE76C";

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}
