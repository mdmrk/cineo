# 0054. A Windows setup program, and winget

- Status: Accepted
- Date: 2026-12-16
- Amends: 0027 (how Cineo is installed on Windows)

## Context
The owner wants Cineo in winget, Microsoft's package manager. Windows users
install it today by pasting a PowerShell line that runs `install.ps1`, and
the release only holds the executable as a `.gz` (ADR-0052).

Facts (2026-12-16):
- winget takes MSIX, MSI, setup programs (Inno Setup, NSIS, WiX, other
  `.exe`), portable executables and ZIP files holding one of them
  (VERIFIED: winget-pkgs `doc/Policies.md` and the manifest schema). `.gz`
  is not named there (INFERRED: not accepted), and scripts are refused.
- winget makes no shortcut for a portable app (VERIFIED: winget-cli
  specification 182, "No shortcuts or icons will be created"), so Cineo
  would not be in the Start menu.
- winget keeps the hash of a portable executable and checks it before it
  changes the package (VERIFIED: winget-cli `PortableInstaller.cpp`). Our
  in-app update (ADR-0040) replaces the executable.
- `RequireExplicitUpgrade` in a manifest marks packages that update
  themselves; `winget upgrade --all` leaves them out (VERIFIED: manifest
  schema documentation).
- GitHub's `windows-latest` runner has Inno Setup 6.7.1 (VERIFIED:
  `actions/runner-images`).
- winget runs antivirus scans on each submission and refuses what they flag
  (VERIFIED: winget-pkgs policies). Whether they flag Cineo is UNKNOWN.

## Options considered
1. **A setup program made with Inno Setup.** A Start menu shortcut, an entry
   in Windows' installed apps and an uninstaller. A download that people can
   open without PowerShell. One more release file and one more tool.
2. **A ZIP with the portable executable.** Nothing to write, but no Start
   menu shortcut, and the in-app update has to be turned off for copies
   winget installed.
3. **MSIX.** Needs a signature, so a certificate or the Microsoft Store.

## Decision
Option 1.
- `scripts/windows-setup.iss` describes the setup program. It installs for
  the current user, without administrator rights, into the folder that
  `install.ps1` uses (`%LOCALAPPDATA%\Programs\Cineo`), with the same
  shortcut. Either can be run over the other.
- CI builds `cineo-x86_64-windows-setup.exe` from the executable and
  `cineo-licenses.zip` of the same run, installs it silently, checks it,
  uninstalls it and checks that nothing stays. The release does not publish
  without it.
- The in-app update stays as it is. The winget manifest says
  `RequireExplicitUpgrade`.
- `install.ps1` stays. When it uninstalls, it first runs the setup program's
  uninstaller if there is one.
- `scripts/winget-manifest.sh` writes the winget manifest of a published
  release. The owner sends it to `microsoft/winget-pkgs`; nothing in CI
  submits it.

## Consequences
- After an in-app update, Windows' installed apps and `winget list` still
  show the version that was installed (`docs/TECHNICAL_DEBT.md`).
- The setup program is not signed, so SmartScreen can warn about it when it
  is downloaded with a browser.
- Each release reaches winget only when its manifest is sent.
- Inno Setup is a build tool from the runner; its version follows the runner
  image.

## Rejected alternatives
- Option 2: an app with a window that is not in the Start menu.
- Option 3: no certificate, and the Store is a separate decision.
