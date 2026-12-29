# Code signing policy

**Status:** SwiftPad is applying to SignPath Foundation. Releases aren't signed yet. Until they are, check your download against the SHA-256 hash on its [release page](https://github.com/888slln/SwiftPad/releases).

Once the application is approved, this applies to every signed release:

> Free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

## What gets signed

Only `SwiftPad.exe` and `SwiftPad-Setup-x64.exe`, built by [GitHub Actions](https://github.com/888slln/SwiftPad/actions) from the source code in this repository. `Scintilla.dll` and `Lexilla.dll` come from another open source project and won't be signed with this certificate. [Building](building.md#the-editing-engine) explains where they come from and the changes made to Scintilla.

## Team

| Role | Member |
|---|---|
| Author | [888slln](https://github.com/888slln) |
| Reviewer | [888slln](https://github.com/888slln) |
| Approver | [888slln](https://github.com/888slln) |

Changes proposed by anyone else are reviewed before they are merged. The approver approves each release by hand before it is signed.

## Privacy

This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

SwiftPad has no telemetry, accounts or update checks. Settings, sessions and remembered tabs stay on your PC in `%LOCALAPPDATA%\SwiftPad`. Notepad++ plugins that you choose to load are separate software and aren't covered by this policy.

## Report a problem

If a signed SwiftPad file looks wrong or harmful, [open an issue](https://github.com/888slln/SwiftPad/issues) or write to SignPath at support@signpath.io.
