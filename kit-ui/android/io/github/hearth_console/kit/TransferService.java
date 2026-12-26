package io.github.hearth_console.kit;

import android.app.Notification;
import android.app.NotificationManager;
import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.net.wifi.WifiManager;
import android.os.Build;
import android.os.Handler;
import android.os.IBinder;
import android.os.Looper;
import android.os.PowerManager;
import android.util.Log;

/** What keeps the copies going before Android 14: see {@link Transfers}. */
public final class TransferService extends Service {
    private static final String TAG = "hearth:downloads";

    /** How long the device stays awake after something was last received. */
    private static final long AWAKE = 10 * 60 * 1000;

    /** It is then not to be started again. */
    private static boolean isRunning;

    private final Handler handler = new Handler(Looper.getMainLooper());

    private PowerManager.WakeLock awake;
    private WifiManager.WifiLock connected;
    private int lastStart;
    private boolean isDestroyed;

    static boolean isRunning() {
        return isRunning;
    }

    private final Runnable rest = () -> {
        if (connected.isHeld()) {
            connected.release();
        }
    };

    private final Runnable watch = new Runnable() {
        @Override
        public void run() {
            final String[] told = Transfers.told();
            if (told == null) {
                stop();
                return;
            }
            // While nothing comes, the device may sleep again after a while.
            if (Integer.parseInt(told[0]) == Transfers.COPYING) {
                stayAwake();
            }
            getSystemService(NotificationManager.class)
                    .notify(Transfers.ID, Transfers.notification(TransferService.this, told));
            handler.postDelayed(this, 1000);
        }
    };

    @Override
    public void onCreate() {
        awake = getSystemService(PowerManager.class).newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, TAG);
        awake.setReferenceCounted(false);
        connected = getApplicationContext()
                .getSystemService(WifiManager.class)
                .createWifiLock(WifiManager.WIFI_MODE_FULL_HIGH_PERF, TAG);
        connected.setReferenceCounted(false);
    }

    /** Not if it was started again meanwhile. */
    private void stop() {
        if (stopSelfResult(lastStart)) {
            isRunning = false;
        }
    }

    /** The screen goes off without it. */
    private void stayAwake() {
        awake.acquire(AWAKE);
        connected.acquire();
        handler.removeCallbacks(rest);
        handler.postDelayed(rest, AWAKE);
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int start) {
        lastStart = start;
        final String[] told = Transfers.isLoaded() ? Transfers.told() : null;
        final Notification notification =
                told == null ? Transfers.starting(this) : Transfers.notification(this, told);
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                startForeground(Transfers.ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_DATA_SYNC);
            } else {
                startForeground(Transfers.ID, notification);
            }
        } catch (IllegalStateException error) {
            // Android 12 may refuse it as the system restarts the service.
            Log.i("Hearth", "the copies go on once the application is shown", error);
            stopSelf(start);
            return START_NOT_STICKY;
        }
        isRunning = true;
        stayAwake();
        Transfers.loadThen(this, isLoaded -> {
            if (isDestroyed) {
                return;
            }
            handler.removeCallbacks(watch);
            if (isLoaded) {
                handler.postDelayed(watch, 1000);
            } else {
                stop();
            }
        });
        // The system starts it again if it ends the process.
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        isDestroyed = true;
        isRunning = false;
        handler.removeCallbacks(watch);
        handler.removeCallbacks(rest);
        rest.run();
        if (awake.isHeld()) {
            awake.release();
        }
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
