package io.github.hearth_console.kit;

import android.content.Intent;
import android.content.res.Configuration;
import android.os.Bundle;
import android.system.ErrnoException;
import android.system.Os;
import android.util.Base64;
import android.util.Log;
import android.view.InputDevice;
import android.view.KeyEvent;
import android.view.MotionEvent;

import org.qtproject.qt.android.bindings.QtActivity;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.KeyStore;
import java.util.Collections;

/** The only screen of an application, which Qt draws. */
public class HearthActivity extends QtActivity {
    private static final String TAG = "Hearth";

    /** What a finger does: the numbers are those of {@code kit-ui/src/touch.rs}. */
    private static final int PRESS = 0;
    private static final int GO = 1;
    private static final int RELEASE = 2;
    private static final int LOSE = 3;

    /** Whether this process had another one before. */
    private static boolean isAgain;

    private Drives drives;

    @Override
    public void onCreate(Bundle state) {
        try {
            final File authorities = new File(getNoBackupFilesDir(), "authorities.pem");
            writeAuthorities(authorities);
            // Where the libraries look for them.
            Os.setenv("SSL_CERT_FILE", authorities.getPath(), true);
        } catch (IOException | GeneralSecurityException | ErrnoException error) {
            Log.e(TAG, "no server can be trusted", error);
        }
        try {
            // Where the programs that the application starts are.
            Os.setenv("HEARTH_LIBRARIES", getApplicationInfo().nativeLibraryDir, true);
        } catch (ErrnoException error) {
            Log.e(TAG, "the application cannot start its programs", error);
        }
        try {
            // Qt counts its animations in pictures of the screen, which go twice as
            // fast on one that changes its rate from 60 to 120 Hz.
            Os.setenv("QSG_USE_SIMPLE_ANIMATION_DRIVER", "1", true);
        } catch (ErrnoException error) {
            Log.e(TAG, "the animations may not have the right speed", error);
        }
        if (getResources().getConfiguration().touchscreen != Configuration.TOUCHSCREEN_NOTOUCH) {
            try {
                // The first screen is for a finger, until a button is pressed.
                Os.setenv("HEARTH_TOUCH", "1", true);
            } catch (ErrnoException error) {
                Log.e(TAG, "the first screen is that of a controller", error);
            }
        }
        // Before Qt, which starts what asks for them.
        drives = new Drives(this);
        Stage.prepare(this);
        super.onCreate(state);
        if (isAgain) {
            // Qt restarts the application when Android makes the screen anew, but
            // not before its own start, which would then never come.
            startActivity(Intent.makeRestartActivityTask(getComponentName()));
            Runtime.getRuntime().exit(0);
        }
        isAgain = true;
    }

    /**
     * Nothing comes back from before Android ended the application: Qt would take
     * itself for started, and show nothing.
     */
    @Override
    protected void onRestoreInstanceState(Bundle state) {}

    @Override
    protected void onResume() {
        super.onResume();
        drives.resume();
        Updates.resume(this);
    }

    @Override
    protected void onPause() {
        Updates.pause();
        super.onPause();
    }

    @Override
    protected void onDestroy() {
        drives.close();
        super.onDestroy();
    }

    @Override
    public void onRequestPermissionsResult(int request, String[] permissions, int[] answers) {
        if (!drives.takeAnswer(request, answers)) {
            super.onRequestPermissionsResult(request, permissions, answers);
        }
    }

    /** For {@code kit-ui/cpp/drives_android.cpp}. */
    Drives drives() {
        return drives;
    }

    /** Before Qt, which gives a finger the time when it hears of it. */
    @Override
    public boolean dispatchTouchEvent(MotionEvent event) {
        switch (event.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                trace(event, PRESS);
                break;
            case MotionEvent.ACTION_MOVE:
                trace(event, GO);
                break;
            case MotionEvent.ACTION_UP:
                trace(event, RELEASE);
                break;
            default:
                // Another finger, or the system takes this one.
                trace(event, LOSE);
                break;
        }
        return super.dispatchTouchEvent(event);
    }

    private void trace(MotionEvent event, int step) {
        final float density = getResources().getDisplayMetrics().density;
        for (int past = 0; past < event.getHistorySize(); ++past) {
            trace(
                    step,
                    event.getHistoricalEventTime(past),
                    event.getHistoricalX(past) / density,
                    event.getHistoricalY(past) / density);
        }
        trace(step, event.getEventTime(), event.getX() / density, event.getY() / density);
    }

    /** Before Qt, which does not know the buttons of a controller. */
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        // Those of the keyboard of the system are for the text.
        if ((event.getFlags() & KeyEvent.FLAG_SOFT_KEYBOARD) != 0) {
            return super.dispatchKeyEvent(event);
        }
        final InputDevice device = event.getDevice();
        final boolean isController = event.isFromSource(InputDevice.SOURCE_GAMEPAD)
                || event.isFromSource(InputDevice.SOURCE_JOYSTICK);
        final boolean isTaken = take(
                event.getKeyCode(),
                event.getAction() == KeyEvent.ACTION_DOWN,
                event.getRepeatCount() > 0,
                event.getDeviceId(),
                isController,
                device != null ? device.getVendorId() : 0,
                device != null ? device.getProductId() : 0);
        return isTaken || super.dispatchKeyEvent(event);
    }

    /** Qt would keep the keys of what plays, which another application may wait for. */
    @Override
    public boolean onKeyDown(int code, KeyEvent event) {
        return !isOfWhatPlays(code) && super.onKeyDown(code, event);
    }

    @Override
    public boolean onKeyUp(int code, KeyEvent event) {
        return !isOfWhatPlays(code) && super.onKeyUp(code, event);
    }

    private static boolean isOfWhatPlays(int code) {
        switch (code) {
            case KeyEvent.KEYCODE_HEADSETHOOK:
            case KeyEvent.KEYCODE_MEDIA_FAST_FORWARD:
            case KeyEvent.KEYCODE_MEDIA_NEXT:
            case KeyEvent.KEYCODE_MEDIA_PAUSE:
            case KeyEvent.KEYCODE_MEDIA_PLAY:
            case KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE:
            case KeyEvent.KEYCODE_MEDIA_PREVIOUS:
            case KeyEvent.KEYCODE_MEDIA_REWIND:
            case KeyEvent.KEYCODE_MEDIA_STOP:
                return true;
            default:
                return false;
        }
    }

    /** The certificate authorities of the system, and those that its owner added. */
    private static void writeAuthorities(File file) throws IOException, GeneralSecurityException {
        final KeyStore store = KeyStore.getInstance("AndroidCAStore");
        store.load(null);
        try (OutputStream out = new FileOutputStream(file)) {
            for (String name : Collections.list(store.aliases())) {
                final byte[] certificate = store.getCertificate(name).getEncoded();
                final String text = "-----BEGIN CERTIFICATE-----\n"
                        + Base64.encodeToString(certificate, Base64.DEFAULT)
                        + "-----END CERTIFICATE-----\n";
                out.write(text.getBytes(StandardCharsets.US_ASCII));
            }
        }
    }

    /** Where the finger is, in points: see {@code kit-ui/src/touch.rs}. */
    private static native void trace(int step, double milliseconds, float x, float y);

    /** Whether the key does something: see {@code kit-ui/src/android.rs}. */
    private static native boolean take(
            int code, boolean isDown, boolean repeats, int device, boolean isController, int vendor, int product);
}
