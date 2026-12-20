using System.Runtime.InteropServices;
using System.Text;
using Microsoft.Win32.SafeHandles;

namespace GitHubNext.Projections.Extractor;

/// <summary>
/// Opens a file for reading without following a symlink: at its last component (<see cref="OpenRead" />), as the Rust
/// SDK's <c>read_file</c> does, with <c>O_NOFOLLOW</c> on Unix and <c>FILE_FLAG_OPEN_REPARSE_POINT</c> on Windows (which
/// opens the link itself, so the regular-file check refuses it); or at any component below a root
/// (<see cref="OpenBeneath" />). A file or a directory swapped for a symlink after it was inspected can't be read
/// through.
/// </summary>
internal static partial class NoFollow
{
    private const uint GenericRead = 0x8000_0000;
    private const uint FileShareRead = 0x1;
    private const uint FileShareWrite = 0x2;
    private const uint OpenExisting = 3;
    private const uint FileFlagOpenReparsePoint = 0x0020_0000;
    private const uint FileFlagBackupSemantics = 0x0200_0000;

    /// <summary>
    /// A handle to read the regular file <paramref name="relative" /> (<c>/</c>-separated, without <c>.</c> or
    /// <c>..</c>) under the directory <paramref name="root" />, reached without following a symlink at any component
    /// below <paramref name="root" />. On Unix each directory is opened relative to the one before it
    /// (<c>openat</c> with <c>O_NOFOLLOW | O_DIRECTORY</c>); on Windows each is opened as itself and held open without
    /// delete sharing until the file is open, so none can be renamed or replaced meanwhile.
    /// </summary>
    /// <exception cref="IOException">It can't be opened, a component is a symlink, or it isn't a regular file.</exception>
    internal static SafeFileHandle OpenBeneath(string root, string relative)
    {
        var parts = relative.Split('/');
        var path = Path.Join([root, .. parts]);
        if (OperatingSystem.IsWindows())
        {
            var held = new List<SafeFileHandle>();
            try
            {
                var cursor = root;
                foreach (var part in parts[..^1])
                {
                    cursor = Path.Join(cursor, part);
                    var directory = CreateFile(cursor, GenericRead, FileShareRead | FileShareWrite, 0, OpenExisting, FileFlagBackupSemantics | FileFlagOpenReparsePoint, 0);
                    held.Add(directory);
                    if (directory.IsInvalid)
                    {
                        throw new IOException($"Cannot open {path}", new IOException(Marshal.GetPInvokeErrorMessage(Marshal.GetLastPInvokeError())));
                    }

                    if ((File.GetAttributes(directory) & (FileAttributes.Directory | FileAttributes.ReparsePoint)) != FileAttributes.Directory)
                    {
                        throw new IOException($"Cannot open {path}: {cursor} is a symlink or not a directory");
                    }
                }

                return OpenRead(path);
            }
            finally
            {
                foreach (var directory in held)
                {
                    directory.Dispose();
                }
            }
        }

        var (flags, directoryFlags) = (UnixFlags(), UnixDirectoryFlags());
        var (current, opened) = Open(root, directoryFlags & ~NoFollowFlag());
        if (current < 0)
        {
            throw new IOException($"Cannot open {path}", new IOException(Marshal.GetPInvokeErrorMessage(opened)));
        }

        foreach (var part in parts[..^1])
        {
            var (next, error) = OpenAt(current, part, directoryFlags);
            Close(current);
            if (next < 0)
            {
                throw new IOException($"Cannot open {path}: {part} is a symlink or not a directory", new IOException(Marshal.GetPInvokeErrorMessage(error)));
            }

            current = next;
        }

        var (descriptor, failed) = OpenAt(current, parts[^1], flags);
        Close(current);
        if (descriptor < 0)
        {
            throw new IOException($"Cannot open {path}", new IOException(Marshal.GetPInvokeErrorMessage(failed)));
        }

        return Checked(new SafeFileHandle(descriptor, ownsHandle: true), path);
    }

    /// <summary>A handle to read <paramref name="path" />, a regular file reached without following a final symlink.</summary>
    /// <exception cref="IOException">It can't be opened, or isn't a regular file.</exception>
    internal static SafeFileHandle OpenRead(string path)
    {
        SafeFileHandle handle;
        if (OperatingSystem.IsWindows())
        {
            handle = CreateFile(path, GenericRead, FileShareRead, 0, OpenExisting, FileFlagOpenReparsePoint, 0);
            if (handle.IsInvalid)
            {
                var error = Marshal.GetLastPInvokeError();
                handle.Dispose();
                throw new IOException($"Cannot open {path}", new IOException(Marshal.GetPInvokeErrorMessage(error)));
            }
        }
        else
        {
            var (descriptor, error) = Open(path, UnixFlags());
            if (descriptor < 0)
            {
                throw new IOException($"Cannot open {path}", new IOException(Marshal.GetPInvokeErrorMessage(error)));
            }

            handle = new SafeFileHandle(descriptor, ownsHandle: true);
        }

        return Checked(handle, path);
    }

    /// <summary>
    /// <paramref name="handle" />, once it is a regular file's; else it is closed and the open fails. On Unix the
    /// attributes don't tell a named pipe or a socket, which anyone can make, from a file, so it must also have a length
    /// to seek within, as neither has. A device, which only root can make and no checkout writes, is read within the
    /// caller's bound.
    /// </summary>
    private static SafeFileHandle Checked(SafeFileHandle handle, string path)
    {
        try
        {
            if ((File.GetAttributes(handle) & (FileAttributes.Directory | FileAttributes.ReparsePoint | FileAttributes.Device)) != 0)
            {
                throw new IOException($"Not a regular file: {path}");
            }

            if (!OperatingSystem.IsWindows())
            {
                try
                {
                    _ = RandomAccess.GetLength(handle);
                }
                catch (NotSupportedException error)
                {
                    throw new IOException($"Not a regular file: {path}", error);
                }
            }
        }
        catch
        {
            handle.Dispose();
            throw;
        }

        return handle;
    }

    /// <summary><c>O_NOFOLLOW</c> as this operating system and architecture number it.</summary>
    private static int NoFollowFlag()
    {
        if (OperatingSystem.IsMacOS() || OperatingSystem.IsIOS() || OperatingSystem.IsMacCatalyst() || OperatingSystem.IsFreeBSD())
        {
            return 0x0100;
        }

        return ArmOrPower() ? 0x8000 : 0x2_0000;
    }

    /// <summary><c>O_RDONLY | O_DIRECTORY | O_NOFOLLOW | O_CLOEXEC</c> as this operating system and architecture number them.</summary>
    private static int UnixDirectoryFlags()
    {
        if (OperatingSystem.IsMacOS() || OperatingSystem.IsIOS() || OperatingSystem.IsMacCatalyst())
        {
            return 0x10_0000 | 0x0100 | 0x0100_0000;
        }

        if (OperatingSystem.IsFreeBSD())
        {
            return 0x2_0000 | 0x0100 | 0x0010_0000;
        }

        // Linux: O_DIRECTORY and O_NOFOLLOW are 0x4000 and 0x8000 on ARM and POWER, 0x10000 and 0x20000 elsewhere.
        return (ArmOrPower() ? 0x4000 : 0x1_0000) | NoFollowFlag() | 0x8_0000;
    }

    /// <summary>Whether this is Linux on ARM or POWER, which number some <c>open</c> flags their own way.</summary>
    private static bool ArmOrPower() =>
        RuntimeInformation.ProcessArchitecture is Architecture.Arm or Architecture.Arm64 or Architecture.Armv6 or Architecture.Ppc64le;

    /// <summary>
    /// <c>O_RDONLY | O_NOFOLLOW | O_NONBLOCK | O_CLOEXEC</c> as this operating system and architecture number them:
    /// <c>O_NONBLOCK</c> so a FIFO swapped in doesn't block the open, and the regular-file check then refuses it.
    /// </summary>
    private static int UnixFlags()
    {
        if (OperatingSystem.IsMacOS() || OperatingSystem.IsIOS() || OperatingSystem.IsMacCatalyst())
        {
            return 0x0100 | 0x0004 | 0x0100_0000;
        }

        if (OperatingSystem.IsFreeBSD())
        {
            return 0x0100 | 0x0004 | 0x0010_0000;
        }

        return NoFollowFlag() | 0x0800 | 0x8_0000;
    }

    /// <summary><c>open(path, flags)</c> from the C library, and <c>errno</c> when it fails.</summary>
    private static unsafe (int Descriptor, int Error) Open(string path, int flags)
    {
        var open = (delegate* unmanaged<byte*, int, int>)NativeLibrary.GetExport(CLibrary.Value, "open");
        var bytes = Encoding.UTF8.GetBytes(path + '\0');
        fixed (byte* name = bytes)
        {
            var descriptor = open(name, flags);
            return (descriptor, descriptor < 0 ? Marshal.GetLastSystemError() : 0);
        }
    }

    /// <summary><c>openat(directory, name, flags)</c> from the C library, and <c>errno</c> when it fails.</summary>
    private static unsafe (int Descriptor, int Error) OpenAt(int directory, string name, int flags)
    {
        var openAt = (delegate* unmanaged<int, byte*, int, int>)NativeLibrary.GetExport(CLibrary.Value, "openat");
        var bytes = Encoding.UTF8.GetBytes(name + '\0');
        fixed (byte* named = bytes)
        {
            var descriptor = openAt(directory, named, flags);
            return (descriptor, descriptor < 0 ? Marshal.GetLastSystemError() : 0);
        }
    }

    /// <summary><c>close(descriptor)</c> from the C library.</summary>
    private static unsafe void Close(int descriptor)
    {
        var close = (delegate* unmanaged<int, int>)NativeLibrary.GetExport(CLibrary.Value, "close");
        _ = close(descriptor);
    }

    /// <summary>
    /// The C library, loaded by a name that resolves wherever .NET runs: glibc's <c>libc.so.6</c> (its <c>libc.so</c> is
    /// a linker script), musl's <c>libc.so</c>, or the runtime's own probing for <c>libc</c> (macOS's <c>libc.dylib</c>).
    /// </summary>
    private static readonly Lazy<nint> CLibrary = new(() =>
    {
        foreach (var name in (string[])["libc.so.6", "libc.so", "libc", "/usr/lib/libSystem.B.dylib"])
        {
            if (NativeLibrary.TryLoad(name, out var library))
            {
                return library;
            }
        }

        throw new PlatformNotSupportedException("The C library can't be loaded to open files without following symlinks");
    });

    [LibraryImport("kernel32.dll", EntryPoint = "CreateFileW", SetLastError = true, StringMarshalling = StringMarshalling.Utf16)]
    private static partial SafeFileHandle CreateFile(
        string path, uint access, uint share, nint security, uint disposition, uint flags, nint template);
}
