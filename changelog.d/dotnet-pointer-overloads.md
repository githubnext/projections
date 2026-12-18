---
section: behaviour-changes
---

- **`dotnet-public-api` distinguishes direct function pointer parameters in method IDs**. Roslyn documentation IDs can omit the type, giving valid overloads the same ID. Identity version 2 includes each pointer parameter’s position and contract type even on a single overload. Regenerate saved IDs for those methods and their containment links.
