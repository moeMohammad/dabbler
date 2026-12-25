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

    public static void ApplyPrimaryCtaStateBrushes(Button button)
    {
        var baseBrush = ResolveBrush("PrimaryCtaBackgroundBrush", Colors.Black);
        var foreground = ResolveBrush("PrimaryCtaForegroundBrush", Colors.White);

        button.Resources["ButtonBackgroundPointerOver"] = ResolveBrush("PrimaryCtaHoverBrush", Colors.DimGray);
        button.Resources["ButtonBackgroundPressed"] = baseBrush;
        button.Resources["ButtonForegroundPointerOver"] = foreground;
        button.Resources["ButtonForegroundPressed"] = foreground;
    }
}

public sealed class BoolToNullableBoolConverter : IValueConverter
{
    public object Convert(object value, Type targetType, object parameter, string language) =>
        value is bool b ? (bool?)b : (bool?)false;

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        value is bool b && b;
}

public abstract class OneWayConverter : IValueConverter
{
    public abstract object Convert(object value, Type targetType, object parameter, string language);

    public object ConvertBack(object value, Type targetType, object parameter, string language) =>
        throw new NotSupportedException();
}

public sealed class BoolToVisibilityConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? Visibility.Visible : Visibility.Collapsed;
}

public sealed class InverseBoolToVisibilityConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? Visibility.Collapsed : Visibility.Visible;
}

public sealed class NullOrEmptyToVisibilityConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is string text && !string.IsNullOrWhiteSpace(text)
            ? Visibility.Visible
            : Visibility.Collapsed;
}

public sealed class ResolutionLabelConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is VideoResolution resolution
            ? DisplayFormatters.FormatResolutionLabel(resolution)
            : string.Empty;
}

public sealed class YouTubeModeLabelConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is YouTubeMode mode
            ? mode == YouTubeMode.AudioMp3 ? "Audio MP3 (192 kbps)" : "Video (MP4)"
            : string.Empty;
}

public sealed class JobStateToBrushConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language)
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
}

public sealed class TransferToneToBrushConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language)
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
}

public sealed class SidecarHealthToBrushConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language)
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
}

public sealed class SidecarHealthToHeaderBgConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is SidecarHealth health
            ? health switch
            {
                SidecarHealth.Degraded => ThemeBrushHelper.ResolveBrush("WarningBackgroundBrush", Colors.Transparent),
                SidecarHealth.Missing => ThemeBrushHelper.ResolveBrush("DangerBackgroundBrush", Colors.Transparent),
                _ => new SolidColorBrush(Colors.Transparent),
            }
            : new SolidColorBrush(Colors.Transparent);
}

public sealed class SidecarHealthToHeaderTextBrushConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language)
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
}

/// <summary>
/// Picks one of two theme brushes by key. Transparent when the chosen key is not set.
/// </summary>
public sealed class BoolToBrushConverter : OneWayConverter
{
    public string? TrueKey { get; set; }
    public string? FalseKey { get; set; }

    public override object Convert(object value, Type targetType, object parameter, string language) =>
        (value is true ? TrueKey : FalseKey) is { } key
            ? ThemeBrushHelper.ResolveBrush(key, Colors.Gray)
            : new SolidColorBrush(Colors.Transparent);
}

/// <summary>
/// Accessible name for a segment button. Plain buttons have no selection pattern, so without this
/// the current choice is conveyed by colour only.
/// </summary>
public sealed class SelectedNameConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? $"{parameter}, selected" : $"{parameter}";
}

public sealed class BoolToInfoBarSeverityConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? InfoBarSeverity.Error : InfoBarSeverity.Informational;
}

public sealed class BoolToToolAvailabilityGlyphConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? "\uE73E" : "\uE7BA";
}

public sealed class BoolToChevronGlyphConverter : OneWayConverter
{
    public override object Convert(object value, Type targetType, object parameter, string language) =>
        value is true ? "\uE70D" : "\uE76C";
}
