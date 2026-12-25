using CommunityToolkit.Mvvm.ComponentModel;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Core.ViewModels;

/// <summary>
/// Observable row item representing either an active/queued <see cref="JobSnapshot"/>
/// or a persisted <see cref="HistoryEntryDto"/> in the Queue &amp; Recent list.
/// </summary>
public sealed partial class QueueItemViewModel : ObservableObject
{
    public string Id { get; }
    public bool IsHistoryEntry { get; }

    [ObservableProperty]
    private DownloadTarget _target;

    [ObservableProperty]
    private string _url;

    [ObservableProperty]
    private string _displayTitle;

    [ObservableProperty]
    private string _formatSummary;

    [ObservableProperty]
    private string _outputDir;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PrimaryOutputFile))]
    private IReadOnlyList<string> _outputFiles;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsFailedState))]
    [NotifyPropertyChangedFor(nameof(CanCancel))]
    [NotifyPropertyChangedFor(nameof(CanReveal))]
    [NotifyPropertyChangedFor(nameof(CanRetryAction))]
    [NotifyPropertyChangedFor(nameof(CanRemove))]
    [NotifyPropertyChangedFor(nameof(IsActive))]
    [NotifyPropertyChangedFor(nameof(IsActiveOrQueued))]
    [NotifyPropertyChangedFor(nameof(ShowRowProgress))]
    [NotifyPropertyChangedFor(nameof(IsRowProgressIndeterminate))]
    private JobState _state;

    [ObservableProperty]
    private string _rowStatusText;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsRowProgressIndeterminate))]
    [NotifyPropertyChangedFor(nameof(RowProgressValue))]
    private double? _displayPercent;

    public QueueItemViewModel(JobSnapshot snapshot)
    {
        Id = snapshot.Id;
        IsHistoryEntry = false;
        _target = snapshot.Target;
        _url = snapshot.Url;
        _displayTitle = DisplayFormatters.FormatDisplayTitle(snapshot);
        _formatSummary = snapshot.FormatSummary;
        _outputDir = snapshot.OutputDir;
        _outputFiles = snapshot.OutputFiles;
        _state = snapshot.State;
        _rowStatusText = DisplayFormatters.FormatRowStatusText(snapshot);
        _displayPercent = DisplayFormatters.ResolveDisplayPercent(snapshot);
    }

    public QueueItemViewModel(HistoryEntryDto entry)
    {
        Id = entry.Id;
        IsHistoryEntry = true;
        _target = entry.Target;
        _url = entry.Url;
        _displayTitle = string.IsNullOrWhiteSpace(entry.Title)
            ? DisplayFormatters.FormatFallbackTitle(entry.OutputFiles, entry.Url)
            : entry.Title;
        _formatSummary = entry.FormatSummary;
        _outputDir = entry.OutputDir;
        _outputFiles = entry.OutputFiles;
        _state = entry.State;
        _rowStatusText = DisplayFormatters.FormatRowStatusText(entry.State);
        _displayPercent = entry.State == JobState.Completed ? 100d : null;
    }

    public string? PrimaryOutputFile => OutputFiles.Count > 0 ? OutputFiles[0] : null;

    public bool IsFailedState => State == JobState.Failed;

    public bool IsActive => DisplayFormatters.IsActiveState(State);

    public bool IsActiveOrQueued => State == JobState.Queued || DisplayFormatters.IsActiveState(State);

    public bool ShowRowProgress => DisplayFormatters.IsActiveState(State);

    public bool IsRowProgressIndeterminate => IsActive && DisplayPercent is null;

    public double RowProgressValue => DisplayPercent ?? 0d;

    public bool CanCancel =>
        !IsHistoryEntry && (State == JobState.Queued || DisplayFormatters.IsActiveState(State));

    public bool CanReveal => State == JobState.Completed;

    public bool CanRetryAction =>
        State is JobState.Failed or JobState.Cancelled;

    public bool CanRemove =>
        IsHistoryEntry || DisplayFormatters.IsTerminalState(State);

    public bool CanCopyUrl => !string.IsNullOrWhiteSpace(Url);

    public void UpdateFromSnapshot(JobSnapshot snapshot)
    {
        Target = snapshot.Target;
        Url = snapshot.Url;
        DisplayTitle = DisplayFormatters.FormatDisplayTitle(snapshot);
        FormatSummary = snapshot.FormatSummary;
        OutputDir = snapshot.OutputDir;
        OutputFiles = snapshot.OutputFiles;
        State = snapshot.State;
        RowStatusText = DisplayFormatters.FormatRowStatusText(snapshot);
        DisplayPercent = DisplayFormatters.ResolveDisplayPercent(snapshot);
    }
}
