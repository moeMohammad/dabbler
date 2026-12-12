using System.Diagnostics;
using System.Runtime.InteropServices;
using UniversalDownloader.Core.Abstractions;

namespace UniversalDownloader.Services;

/// <summary>
/// Reveals downloaded files in Windows File Explorer using <c>SHOpenFolderAndSelectItems</c>
/// P/Invoke so filenames containing commas, quotes, or Unicode never break argument parsing.
/// Gracefully falls back to opening the output directory when the file was moved or deleted.
/// </summary>
public sealed class ExplorerService : IExplorerService
{
    public void RevealFileOrFolder(string? filePath, string fallbackDirectory)
    {
        if (!string.IsNullOrWhiteSpace(filePath) && File.Exists(filePath))
        {
            if (TryRevealWithShellApi(filePath))
            {
                return;
            }
        }

        var dirToOpen = !string.IsNullOrWhiteSpace(filePath) && Directory.Exists(Path.GetDirectoryName(filePath))
            ? Path.GetDirectoryName(filePath)!
            : fallbackDirectory;

        if (string.IsNullOrWhiteSpace(dirToOpen) || !Directory.Exists(dirToOpen))
        {
            return;
        }

        Process.Start(new ProcessStartInfo
        {
            FileName = "explorer.exe",
            Arguments = $"\"{dirToOpen}\"",
            UseShellExecute = true,
        });
    }

    private static bool TryRevealWithShellApi(string fullFilePath)
    {
        var normalizedPath = Path.GetFullPath(fullFilePath);
        var pidl = ILCreateFromPathW(normalizedPath);
        if (pidl == IntPtr.Zero)
        {
            return false;
        }

        try
        {
            var hr = SHOpenFolderAndSelectItems(pidl, 0, IntPtr.Zero, 0);
            return hr >= 0;
        }
        finally
        {
            ILFree(pidl);
        }
    }

    [DllImport("shell32.dll", CharSet = CharSet.Unicode, ExactSpelling = true)]
    private static extern IntPtr ILCreateFromPathW(string pszPath);

    [DllImport("shell32.dll", ExactSpelling = true)]
    private static extern int SHOpenFolderAndSelectItems(
        IntPtr pidlFolder,
        uint cidl,
        IntPtr apidl,
        uint dwFlags);

    [DllImport("shell32.dll", ExactSpelling = true)]
    private static extern void ILFree(IntPtr pidl);
}
