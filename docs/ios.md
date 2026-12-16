# RuzTune on iPhone

Requires iOS 15 or later. In GitHub Actions, open a successful **Build iOS**
run for the commit you trust. Download **RuzTune-ios-unsigned** under
Artifacts and unzip the outer archive once. Keep `RuzTune-ios-unsigned.ipa`
intact. It is an unsigned ARM64 device build. Opening it in Files alone
will not install it.

## Installation without a paid developer account

Choose one method. With free Apple ID signing, expect a seven-day expiry
and a limit of three active sideloaded apps, including the installer.
Refresh before expiry. Reuse the same Apple ID and bundle identifier to
update in place. Deleting the app can erase imported tracks and settings.

- **[AltStore Classic](https://altstore.io/)**. Install AltServer on Mac or
  Windows. Connect and trust the iPhone, enable Wi-Fi sync in Finder or
  iTunes, then use AltServer's Install AltStore menu. Save the IPA to Files
  on the phone. In AltStore Classic → My Apps → +, select the IPA. Keep
  AltServer running on the same network for refreshes.
- **[SideStore](https://sidestore.io/)**. Follow the current setup guide
  to install SideStore and configure its pairing file and local VPN.
  With Wi-Fi and the VPN active, open My Apps → +, select the IPA from
  Files and sign in when prompted. Refresh through SideStore.
- **[Sideloadly](https://sideloadly.io/)**. On Mac or Windows connect and
  trust the phone, select it in Sideloadly, drag in the IPA, enter your
  Apple ID and click Start. Complete two-factor authentication if asked.
  Enable automatic refresh or repeat the installation before expiry.
- **[TrollStore](https://github.com/opa334/TrollStore)**. Only for devices
  running a supported iOS build with TrollStore installed. Check the exact
  OS build against its compatibility list first. Share the IPA from Files
  to TrollStore and tap Install. No weekly signing refresh is required.

For free developer signing, trust your developer profile under Settings →
General → VPN & Device Management. On iOS 16+ enable Developer Mode under
Privacy & Security when prompted, restart and confirm. Use only trusted
builds. RuzTune stores session data in the app's local state.

## Building and checking

The [workflow](../.github/workflows/build-ios.yml) contains the macOS commands.
Start with a fresh checkout. Tauri CLI generates the Xcode project under
`src-tauri/gen/apple`. The Ruby overlay adds Swift sources, frameworks and
plist keys and removes the CLI build phase. Supply the Rust static library
as shown in the workflow before invoking Xcode. The Swift symbols resolve
at final app link time. Wry configures inline playback and autoplay when
creating the player web view.

On a device, play two queued tracks, lock the screen and check transitions,
metadata, seek, pause/resume and previous/next in Control Center. Try an
interruption while playing and while paused. Check VK login cancellation
and successful return to the player. CI checks the archive and device
platform. It cannot verify WebKit background suspension or live VK access.
