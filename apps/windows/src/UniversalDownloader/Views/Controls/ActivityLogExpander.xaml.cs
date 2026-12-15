using System.ComponentModel;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Microsoft.UI.Xaml.Media;
using UniversalDownloader.Converters;
using UniversalDownloader.Core.Models;
using UniversalDownloader.Core.ViewModels;

namespace UniversalDownloader.Views.Controls;

public sealed partial class ActivityLogExpander : UserControl
{
    private const int RingBufferCap = 2000;

    public static readonly DependencyProperty ViewModelProperty = DependencyProperty.Register(
        nameof(ViewModel),
        typeof(MainViewModel),
        typeof(ActivityLogExpander),
        new PropertyMetadata(null, OnViewModelChanged));

    private Paragraph? _activeParagraph;
    private string? _renderedJobId;
    private int _renderedLineCount;

    public ActivityLogExpander()
    {
        InitializeComponent();
        Loaded += (_, _) => RenderTerminalLines(forceRebuild: true);
    }

    public MainViewModel? ViewModel
    {
        get => (MainViewModel?)GetValue(ViewModelProperty);
        set => SetValue(ViewModelProperty, value);
    }

    public void RefreshThemeBrushes()
    {
        Bindings.Update();
        if (ViewModel?.IsLogExpanded == true)
        {
            RenderTerminalLines(forceRebuild: true);
        }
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
        if (expander.ViewModel?.IsLogExpanded == true)
        {
            expander.RenderTerminalLines(forceRebuild: true);
        }
    }

    private void OnViewModelPropertyChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (ViewModel is null)
        {
            return;
        }

        if (e.PropertyName == nameof(MainViewModel.IsLogExpanded) && ViewModel.IsLogExpanded)
        {
            RenderTerminalLines(forceRebuild: true);
            LogScrollViewer.ChangeView(null, LogScrollViewer.ScrollableHeight, null, disableAnimation: true);
        }
        else if (e.PropertyName == nameof(MainViewModel.ActivityLogLines) && ViewModel.IsLogExpanded)
        {
            RenderTerminalLines(forceRebuild: false);
            LogScrollViewer.ChangeView(null, LogScrollViewer.ScrollableHeight, null, disableAnimation: true);
        }
    }

    private void RenderTerminalLines(bool forceRebuild)
    {
        var lines = ViewModel?.ActivityLogLines;
        var currentJobId = ViewModel?.DisplayedJob?.Id;

        if (lines is null || lines.Count == 0)
        {
            LogRichTextBlock.Blocks.Clear();
            var emptyParagraph = new Paragraph();
            emptyParagraph.Inlines.Add(new Run
            {
                Text = "No output yet.",
                Foreground = ThemeBrushHelper.ResolveBrush("TertiaryTextBrush", Colors.Gray),
            });
            LogRichTextBlock.Blocks.Add(emptyParagraph);
            _activeParagraph = null;
            _renderedJobId = currentJobId;
            _renderedLineCount = 0;
            return;
        }

        var canAppend = !forceRebuild &&
                        _activeParagraph is not null &&
                        string.Equals(_renderedJobId, currentJobId, StringComparison.Ordinal) &&
                        lines.Count >= _renderedLineCount &&
                        lines.Count < RingBufferCap;

        if (canAppend)
        {
            for (var i = _renderedLineCount; i < lines.Count; i++)
            {
                if (i > 0)
                {
                    _activeParagraph!.Inlines.Add(new LineBreak());
                }

                var entry = lines[i];
                _activeParagraph!.Inlines.Add(new Run
                {
                    Text = entry.Text,
                    Foreground = ResolveLineBrush(entry.Kind),
                });
            }

            _renderedLineCount = lines.Count;
            return;
        }

        LogRichTextBlock.Blocks.Clear();
        var paragraph = new Paragraph();

        for (var i = 0; i < lines.Count; i++)
        {
            var entry = lines[i];
            paragraph.Inlines.Add(new Run
            {
                Text = entry.Text,
                Foreground = ResolveLineBrush(entry.Kind),
            });

            if (i < lines.Count - 1)
            {
                paragraph.Inlines.Add(new LineBreak());
            }
        }

        LogRichTextBlock.Blocks.Add(paragraph);
        _activeParagraph = paragraph;
        _renderedJobId = currentJobId;
        _renderedLineCount = lines.Count;
    }

    private static Brush ResolveLineBrush(TerminalLineKind kind)
    {
        var key = kind switch
        {
            TerminalLineKind.Error => "DangerTextBrush",
            TerminalLineKind.Warning => "WarningTextBrush",
            _ => "LogForegroundBrush",
        };

        return ThemeBrushHelper.ResolveBrush(key, Colors.Gray);
    }
}
