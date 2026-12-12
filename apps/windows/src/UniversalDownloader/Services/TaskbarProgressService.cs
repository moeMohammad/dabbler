using System.Runtime.InteropServices;
using UniversalDownloader.Core.Abstractions;
using UniversalDownloader.Core.Models;

namespace UniversalDownloader.Services;

/// <summary>
/// Updates the Windows taskbar button progress bar via COM <c>ITaskbarList3</c>
/// tied to <see cref="MainWindow"/>'s HWND.
/// </summary>
public sealed class TaskbarProgressService : ITaskbarProgressService
{
    private readonly IntPtr _hwnd;
    private readonly ITaskbarList3? _taskbarList;

    public TaskbarProgressService(IntPtr hwnd)
    {
        _hwnd = hwnd;
        try
        {
            var taskbarType = Type.GetTypeFromCLSID(new Guid("56FDF344-FD6D-11D0-958A-006097C9A090"));
            if (taskbarType is not null && Activator.CreateInstance(taskbarType) is ITaskbarList3 instance)
            {
                instance.HrInit();
                _taskbarList = instance;
            }
        }
        catch
        {
            // Taskbar COM object may be unavailable in non-interactive sessions.
            _taskbarList = null;
        }
    }

    public void SetProgressState(TaskbarProgressState state)
    {
        if (_taskbarList is null || _hwnd == IntPtr.Zero)
        {
            return;
        }

        var flag = state switch
        {
            TaskbarProgressState.Indeterminate => TbpFlag.Indeterminate,
            TaskbarProgressState.Normal => TbpFlag.Normal,
            TaskbarProgressState.Error => TbpFlag.Error,
            _ => TbpFlag.NoProgress,
        };

        try
        {
            _taskbarList.SetProgressState(_hwnd, flag);
        }
        catch
        {
            // Ignore shell COM transient failures.
        }
    }

    public void SetProgressValue(ulong completed, ulong total)
    {
        if (_taskbarList is null || _hwnd == IntPtr.Zero || total == 0)
        {
            return;
        }

        try
        {
            _taskbarList.SetProgressValue(_hwnd, completed, total);
        }
        catch
        {
            // Ignore shell COM transient failures.
        }
    }

    [Flags]
    private enum TbpFlag : uint
    {
        NoProgress = 0x00000000,
        Indeterminate = 0x00000001,
        Normal = 0x00000002,
        Error = 0x00000004,
        Paused = 0x00000008,
    }

    [ComImport]
    [Guid("EA1AFB91-9E28-4B86-90E9-9E9F8A5EEFAF")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    private interface ITaskbarList3
    {
        // ITaskbarList
        void HrInit();
        void AddTab(IntPtr hwnd);
        void DeleteTab(IntPtr hwnd);
        void ActivateTab(IntPtr hwnd);
        void SetActiveAlt(IntPtr hwnd);

        // ITaskbarList2
        void MarkFullscreenWindow(IntPtr hwnd, [MarshalAs(UnmanagedType.Bool)] bool fFullscreen);

        // ITaskbarList3
        void SetProgressValue(IntPtr hwnd, ulong ullCompleted, ulong ullTotal);
        void SetProgressState(IntPtr hwnd, TbpFlag tbpFlags);
    }
}
