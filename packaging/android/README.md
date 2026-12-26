# Android

One file for each application, as `hearth-cinema-android.apk`, installs it on a television, a box, a phone or a tablet with Android 9 or later. Hearth Cinema plays the films with the decoders of the device. The remote drives it, and so do a controller and the fingers.

On a phone, the pages stay upright, a film lies down and a book turns as the phone is held; a tablet turns freely. What the applications share is in `kit-ui/android`, `kit-ui/src/android.rs` and `packaging/android/common`. What the package of Hearth Cinema has of its own is in `packaging/android/package`, that of Hearth Reader in `reader/packaging/android/package`, and that of Hearth Music in `music/packaging/android/package`: a service lets its music go on while the screen is off.

```sh
rustup target add aarch64-linux-android armv7-linux-androideabi
packaging/android/toolchain.sh target/android/toolchain arm64-v8a armeabi-v7a
for abi in arm64-v8a armeabi-v7a; do
  ANDROID_NDK_ROOT=$(realpath target/android/toolchain/sdk/ndk/*) \
    packaging/android/dependencies.sh hearth-cinema $abi target/android/dependencies/$abi target/android/work/$abi
done
packaging/android/package.sh hearth-cinema target/android/toolchain target/android/dependencies target/android/hearth-cinema-android.apk arm64-v8a armeabi-v7a
```

It is built from Linux, which needs what the build for Linux needs, without libmpv and FFmpeg, and `meson`, `cmake`, `ninja`, `nasm`, `gperf`, `7z` and a JDK 17 or later. `packaging/android/run.sh` runs any other command of cargo for Android. `packaging/android/check-television.sh` installs the file on an emulator, opens it, plays a film, pauses it and goes back with the remote, then plugs in a drive and plays its film. `packaging/android/check-phone.sh` turns the emulator of a phone, leaves a film for another application and comes back, plays the film of a drive without a network, and then does as a tablet. Hearth Reader has its own two in `reader/packaging/android`, and Hearth Music in `music/packaging/android`, where the music also plays with the screen off and stops for a call. The checks of each change run it, so what the file holds for ARM is built but never run.

A download of Hearth Cinema goes on while the application is not shown: from Android 14 as a job that the viewer asked for, before as a service, both in `kit-ui/android`. Its notification tells how far it is and cancels it. The system may start it in a process without a screen, where the application is loaded without Qt. It keeps off the networks that Android calls metered, unless the viewer allows them in the settings.

The files of a drive are only for the applications that their owner allows on a page of the system. An application asks as a drive is plugged in, and the answer changes in its settings. It starts again once allowed, since Android gives the right to a process as it starts. Televisions only have this page since Android 13. Before, a permission lets it read the drives that the system shows to all of them, and Android 11 and 12 then hide the files that are not videos, pictures or music. Android closes an application when the drive that it reads is pulled out.

Android only replaces an application with one signed with the same key: `package.sh` tells how to give it.

`res/drawable-xhdpi/banner.png` is what a television shows of an application, made with the typeface in `kit-ui/assets/manrope`:

```sh
rsvg-convert --width 320 --height 180 packaging/android/banner.svg --output packaging/android/package/res/drawable-xhdpi/banner.png
```
