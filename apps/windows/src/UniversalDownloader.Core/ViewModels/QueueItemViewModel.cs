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
    [NotifyPropertyChangedFor(nameof(DisplayTitle))]
    private string? _title;

    [ObservableProperty]
    private string _formatSummary;

    [ObservableProperty]
    private string _outputDir;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(PrimaryOutputFile))]
    [NotifyPropertyChangedFor(nameof(CanReveal))]
    private IReadOnlyList<string> _outputFiles;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(StatePill))]
    [NotifyPropertyChangedFor(nameof(CanCancel))]
    [NotifyPropertyChangedFor(nameof(CanReveal))]
    [NotifyPropertyChangedFor(nameof(CanRetry))]
    [NotifyPropertyChangedFor(nameof(CanRemove))]
    [NotifyPropertyChangedFor(nameof(IsActive))]
    private JobState _state;

    [ObservableProperty]
    private string? _errorMessage;

    [ObservableProperty]
    private string? _errorHint;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(ProgressBadge))]
    private float? _percent;

    public long CreatedAtMs { get; }

    public QueueItemViewModel(JobSnapshot snapshot)
    {
        Id = snapshot.Id;
        IsHistoryEntry = false;
        _target = snapshot.Target;
        _url = snapshot.Url;
        _title = snapshot.Title;
        _formatSummary = snapshot.FormatSummary;
        _outputDir = snapshot.OutputDir;
        _outputFiles = snapshot.OutputFiles;
        _state = snapshot.State;
        _errorMessage = snapshot.Error;
        _errorHint = snapshot.ErrorHint;
        _percent = snapshot.Percent;
        CreatedAtMs = snapshot.CreatedAtMs;
    }

    public QueueItemViewModel(HistoryEntryDto entry)
    {
        Id = entry.Id;
        IsHistoryEntry = true;
        _target = entry.Target;
        _url = entry.Url;
        _title = entry.Title;
        _formatSummary = entry.FormatSummary;
        _outputDir = entry.OutputDir;
        _outputFiles = entry.OutputFiles;
        _state = entry.State;
        _errorMessage = entry.ErrorMessage;
        _errorHint = null;
        _percent = entry.State == JobState.Completed ? 100f : null;
        CreatedAtMs = entry.CreatedAtMs;
    }

    public string DisplayTitle
    {
        get
        {
            if (!string.IsNullOrWhiteSpace(Title))
            {
                return Title!;
            }

            if (PrimaryOutputFile is { } file)
            {
                var trimmed = file.TrimEnd('\\', '/');
                var sepIndex = trimmed.LastIndexOfAny(['\\', '/']);
                var fileName = sepIndex >= 0 ? trimmed[(sepIndex + 1)..] : trimmed;
                if (!string.IsNullOrWhiteSpace(fileName))
                {
                    return fileName;
                }
            }

            return Url;
        }
    }

    public string? PrimaryOutputFile => OutputFiles.Count > 0 ? OutputFiles[0] : null;

    public string StatePill => DisplayFormatters.FormatStatePill(State);

    public string ProgressBadge =>
        State == JobState.Downloading && Percent is { } p
            ? $"{Math.Clamp(p, 0f, 100f):0.0}%"
            : StatePill;

    public bool IsActive => DisplayFormatters.IsActiveState(State);

    public bool CanCancel =>
        !IsHistoryEntry && (State == JobState.Queued || DisplayFormatters.IsActiveState(State));

    public bool CanReveal => State == JobState.Completed;

    public bool CanRetry =>
        !IsHistoryEntry && State is JobState.Failed or JobState.Cancelled;

    public bool CanRemove =>
        IsHistoryEntry || DisplayFormatters.IsTerminalState(State);

    public bool CanCopyUrl => !string.IsNullOrWhiteSpace(Url);

    public void UpdateFromSnapshot(JobSnapshot snapshot)
    {
        Target = snapshot.Target;
        Url = snapshot.Url;
        Title = snapshot.Title;
        FormatSummary = snapshot.FormatSummary;
        OutputDir = snapshot.OutputDir;
        OutputFiles = snapshot.OutputFiles;
        State = snapshot.State;
        ErrorMessage = snapshot.Error;
        ErrorHint = snapshot.ErrorHint;
        Percent = snapshot.Percent;
    }
}
