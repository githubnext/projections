---
section: fixes
---

- **`doctor` asks a slow `dotnet` once more, and says when it couldn't check NuGet** (#PR). `doctor` checks that NuGet works by running `dotnet nuget locals global-packages --list` with a 30-second limit. `dotnet`'s first run on a machine reads the SDK from disk and can take longer, and doctor then skipped the check without saying so. It now asks once more, which a warm `dotnet` answers in under a second. If `dotnet` still doesn't answer, doctor warns that it couldn't check NuGet.
