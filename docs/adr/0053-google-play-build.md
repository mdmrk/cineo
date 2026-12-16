# 0053. A Google Play build

- Status: Withdrawn (2026-12-16: the owner dropped Google Play before anything was published there; F-Droid and GitHub remain)
- Date: 2026-12-16
- Amends: 0030 (what the Play build shows, how its bundle is built and
  uploaded)

## Context
ADR-0030 accepted Google Play for later and left open whether store builds
list the Community addon catalog. On 2026-12-16 the owner decided to
publish on Play and to leave that list out of the Play build only.

Facts (2026-12-16):
- Play does not allow apps that "induce or encourage copyright
  infringement" (VERIFIED: <https://support.google.com/googleplay/android-developer/answer/9888072>).
- Cinemeta's `community` addon catalog lists addons by third parties,
  torrent ones included, and the Addons tab shows each with Install
  (VERIFIED: `docs/COMPATIBILITY.md`). Whether a Play reviewer would object
  to it is UNKNOWN.
- Nuvio, another client for these addons, was suspended from Play,
  reportedly after a complaint by the MPA (press:
  <https://troypoint.com/nuvio-removed-from-google-play/>). Whether a list
  like this played a part is UNKNOWN.
- An app from Play may not update itself by any method other than Play's
  (VERIFIED: <https://support.google.com/googleplay/android-developer/answer/16559646>).
  Cineo on Android asks GitHub for the latest release and links to its page,
  where the APK is (VERIFIED: source). Whether that link breaks the rule is
  UNKNOWN; Play updates the app anyway.
- F-Droid publishes our GitHub APK only if its own build matches it byte
  for byte (ADR-0030), so those two cannot differ.
- Play takes one bundle for all ABIs. Gradle builds one ABI at a time
  (VERIFIED: `android/app/build.gradle.kts`).

## Options considered
1. **A Cargo feature, `play`, on `cineo-android`**, turned on by a Gradle
   property. The other builds compile without it.
2. **A Gradle product flavor** with a `BuildConfig` flag passed to Rust. It
   renames every variant, task and output path that the scripts, CI and the
   F-Droid recipe use.
3. **Detect the installer at run time.** No second build, but the code that
   Play reviews would still hold what it hides, and a sideloaded copy of the
   same build would behave differently.

## Decision
Option 1.
- `State::play_store` is set by the shell from the feature. With it, the
  core leaves out addon catalogs whose id is `community`, from any addon,
  and never checks for a new release; the Android settings have no
  "check for updates" switch. Installing an addon by URL or link, torrents
  and everything else stay.
- `-Pcineo.play` turns the feature on. `-Pcineo.abi` takes several ABIs
  separated by commas.
- `scripts/release-android.sh play` builds `dist/cineo-play.aab` with both ABIs,
  signed with the upload key, never the release key, and checks it.
- The `play` workflow runs it by hand on a tag and keeps the bundle as a
  workflow artifact. It is not part of the GitHub release. The owner uploads
  it in the Play Console; uploading from CI through a service account, as
  ADR-0030 planned, can come once the app exists there.
- The app signing key on Play is our release key, as ADR-0030 decided. It
  is given to Play before the first open testing or production release,
  after which it can no longer be changed.

## Consequences
- The Play build differs from the others in two things, both tested in the
  core. Moving between GitHub and Play keeps the library.
- Play users find addons by URL, not in the Community list.
- A new secret: the upload keystore, with its passwords
  (`docs/SECURITY.md`).
- A release reaches Play only when the owner runs the workflow and uploads
  the bundle.

## Rejected alternatives
- Option 2: much more to change for the same result.
- Option 3: the reviewed app would still carry what it hides.
- Leaving the list out everywhere: the other channels have no such rule.
