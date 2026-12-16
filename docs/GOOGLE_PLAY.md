# Google Play: listing and Play Console answers

What to enter in the Play Console for the Play build (ADR-0053). How the
bundle is built and signed is in
[DEVELOPMENT.md](DEVELOPMENT.md#google-play). Nothing here has been submitted
yet, so how a reviewer takes it is UNKNOWN. Google's rules below were read on
2026-12-16; the answers are our reading of them (INFERRED) and the owner
confirms each one when submitting.

## Store listing

| Field | Where |
| ----- | ----- |
| Name, short and full description | `fastlane/play/<locale>/` (limits: 30, 80 and 4000 characters) |
| Feature graphic, 1024 × 500 | `fastlane/play/feature-graphic.png` |
| Icon, 512 × 512 | `fastlane/metadata/android/en-US/images/icon.png` |
| Phone screenshots | `fastlane/metadata/android/en-US/images/phoneScreenshots/` |
| Category | Video Players & Editors |
| Privacy policy | https://mdmrk.github.io/cineo/privacy.html |

The Play texts are not the F-Droid ones: they cover both ABIs, use no HTML
and put the player first. They still say that Cineo plays BitTorrent streams.
Do not remove that: the listing must describe what the app does.

Leave the Android TV form factor off. The TV interface is experimental
(ADR-0049).

## App content

| Question | Answer |
| -------- | ------ |
| Ads | No |
| Advertising ID | Not used |
| Sign-in needed | No. There is no account |
| Target audience | 18 and over. Addons are by third parties and can return anything |
| News, health, financial or government app | No |
| Content rating | Answer as a player that can show third-party, unrated internet content. Cineo has no chat, no purchases and no content of its own |

### Foreground service

Type: media playback. Use case: continue video or audio playback from the
background.

> The service starts when the user plays a video and keeps the sound playing
> when they leave the app. It shows a media notification with play, pause and
> seek, and it ends when playback ends. If the system stopped it, the video
> the user is listening to would cut off.

Google asks for a link to a video. Record: open a film, press play, go to the
home screen with the sound still on, pause from the notification, return and
close the player. Use a Creative Commons film.

### Data safety

"Collect" in this form means sending data off the device, to us or to anyone
else. That makes the answer "Yes" although the developer receives nothing.

| Question | Answer | Why |
| -------- | ------ | --- |
| Collects or shares data | Yes | Searches and opened titles go to the addons |
| All of it encrypted in transit | No | Addons may use plain HTTP, and torrents are not encrypted |
| Can users request deletion | No | The developer holds nothing to delete; addons are run by others |
| In-app search history | Collected and shared, for app functionality | Sent to installed addons |
| App interactions | Collected and shared, for app functionality | Opened titles go to addons, and torrents to trackers and peers |
| Location, contacts, files, identifiers and the rest | No | Not sent |

- Google exempts data sent by a user-initiated action from "shared". Cinemeta
  is installed without asking, so we declare it as shared.
- Sync is exempt: it is end-to-end encrypted, and the server cannot read it
  (`docs/SECURITY.md`).
- QR images from the camera never leave the device.
- The form is needed from the closed test on; internal testing is exempt.

Keep these answers, `site/privacy.html` and `docs/SECURITY.md` in step.
