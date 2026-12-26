package io.github.hearth_console.kit;

import android.app.Activity;
import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.job.JobInfo;
import android.app.job.JobScheduler;
import android.content.BroadcastReceiver;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.net.NetworkCapabilities;
import android.net.NetworkRequest;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.util.Log;

import java.util.function.Consumer;

/**
 * Keeps the application copying while it is not shown, and says so: with a job
 * that the user asked for, or before Android 14 with a service.
 *
 * <p>The system may start either in a process that has no screen.
 */
public final class Transfers {
    private static final String TAG = "Hearth";

    /** Of the job and of the notification. */
    static final int ID = 1;

    /** Of the question about notifications: that of {@link Drives} is 1. */
    private static final int ASKS_TO_NOTIFY = 2;

    private static final String CHANNEL = "downloads";

    /** The numbers are those of {@code kit-ui/src/transfers.rs}. */
    static final int COPYING = 0;

    private static final int WAITING_FOR_WIFI = 2;

    private static volatile boolean isLoaded;
    private static boolean hasAsked;

    private Transfers() {}

    static boolean isLoaded() {
        return isLoaded;
    }

    /**
     * Loads what copies, then tells {@code then} on the main thread whether it
     * could. It takes seconds in a process that the system has just started, which
     * the main thread has not.
     */
    static void loadThen(Context context, Consumer<Boolean> then) {
        final Context application = context.getApplicationContext();
        final Handler main = new Handler(Looper.getMainLooper());
        new Thread(() -> {
                    final boolean isLoadedNow = load(application);
                    main.post(() -> then.accept(isLoadedNow));
                })
                .start();
    }

    /** Loads what copies, in a process where Qt may never start. */
    static synchronized boolean load(Context context) {
        if (isLoaded) {
            return true;
        }
        Environment.prepare(context);
        try {
            final ComponentName launched =
                    context.getPackageManager().getLaunchIntentForPackage(context.getPackageName()).getComponent();
            final String library = context.getPackageManager()
                    .getActivityInfo(launched, PackageManager.GET_META_DATA)
                    .metaData
                    .getString("android.app.lib_name");
            loadLibrary(library);
        } catch (PackageManager.NameNotFoundException | UnsatisfiedLinkError error) {
            Log.e(TAG, "nothing can be copied", error);
            return false;
        }
        Connection.follow(context);
        prepare();
        isLoaded = true;
        return true;
    }

    /** Qt names its libraries after the architecture that they are for. */
    private static void loadLibrary(String name) {
        UnsatisfiedLinkError failure = null;
        for (String abi : Build.SUPPORTED_ABIS) {
            try {
                System.loadLibrary(name + "_" + abi);
                return;
            } catch (UnsatisfiedLinkError error) {
                failure = error;
            }
        }
        throw failure;
    }

    /**
     * For {@code kit-ui/cpp/transfers_android.cpp}, on the thread of the activity:
     * there is something to copy.
     */
    static void keep(Activity activity, boolean allowsMetered) {
        if (!load(activity)) {
            return;
        }
        askToNotify(activity);
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            schedule(activity, allowsMetered);
            return;
        }
        if (TransferService.isRunning()) {
            return;
        }
        try {
            activity.startForegroundService(new Intent(activity, TransferService.class));
        } catch (IllegalStateException error) {
            // Not from the background: the service of before still runs, or the
            // next time the application is shown starts it.
            Log.i(TAG, "the copies go on once the application is shown", error);
        }
    }

    private static void schedule(Context context, boolean allowsMetered) {
        final JobScheduler jobs = context.getSystemService(JobScheduler.class);
        final JobInfo pending = jobs.getPendingJob(ID);
        if (pending != null && isOfUnmeteredAlone(pending.getRequiredNetwork()) != allowsMetered) {
            return;
        }
        // Not a type of network: those ask that it reaches the whole Internet, which
        // that of a server at home may not. A server may also be behind a VPN.
        final NetworkRequest.Builder network = new NetworkRequest.Builder()
                .addCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
                .removeCapability(NetworkCapabilities.NET_CAPABILITY_NOT_VPN);
        if (!allowsMetered) {
            network.addCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED);
        }
        final JobInfo job = new JobInfo.Builder(ID, new ComponentName(context, TransferJob.class))
                .setUserInitiated(true)
                .setRequiredNetwork(network.build())
                .build();
        if (jobs.schedule(job) != JobScheduler.RESULT_SUCCESS) {
            Log.i(TAG, "the copies go on once the application is shown");
        }
    }

    private static boolean isOfUnmeteredAlone(NetworkRequest network) {
        return network.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED);
    }

    private static void askToNotify(Activity activity) {
        final String permission = "android.permission.POST_NOTIFICATIONS";
        if (hasAsked
                || Build.VERSION.SDK_INT < Build.VERSION_CODES.TIRAMISU
                || activity.checkSelfPermission(permission) == PackageManager.PERMISSION_GRANTED) {
            return;
        }
        hasAsked = true;
        activity.requestPermissions(new String[] {permission}, ASKS_TO_NOTIFY);
    }

    /** What is being copied: state, percent, how many are left and name, or {@code null}. */
    static String[] told() {
        final String told = describe();
        return told == null ? null : told.split("\t", 4);
    }

    /** Before anything is known of it. */
    static Notification starting(Context context) {
        return notification(context, new String[] {"1", "0", "0", ""});
    }

    /** {@code told}: as {@link #told()} gives it. */
    static Notification notification(Context context, String[] told) {
        final NotificationManager notifications = context.getSystemService(NotificationManager.class);
        notifications.createNotificationChannel(new NotificationChannel(
                CHANNEL, words(context, "downloads"), NotificationManager.IMPORTANCE_LOW));
        final int state = Integer.parseInt(told[0]);
        final int percent = Integer.parseInt(told[1]);
        final int left = Integer.parseInt(told[2]);
        final String name = told[3];
        final String said = words(
                context, state == COPYING ? "downloading" : state == WAITING_FOR_WIFI ? "waiting_for_wifi" : "waiting");
        final PendingIntent open = PendingIntent.getActivity(
                context,
                0,
                context.getPackageManager().getLaunchIntentForPackage(context.getPackageName()),
                PendingIntent.FLAG_IMMUTABLE);
        final PendingIntent cancel = PendingIntent.getBroadcast(
                context, 0, new Intent(context, Cancel.class), PendingIntent.FLAG_IMMUTABLE);
        final Notification.Builder notification = new Notification.Builder(context, CHANNEL)
                .setSmallIcon(android.R.drawable.stat_sys_download)
                .setContentTitle(name.isEmpty() ? words(context, "downloads") : name)
                .setContentText(said)
                .setContentIntent(open)
                .setOngoing(true)
                .setOnlyAlertOnce(true)
                .addAction(new Notification.Action.Builder(
                                null, words(context, left > 1 ? "cancel_all" : "cancel"), cancel)
                        .build());
        if (left > 1) {
            notification.setSubText(
                    context.getResources().getString(resource(context, "downloads_left"), left));
        }
        if (state == COPYING) {
            notification.setProgress(100, percent, false);
        }
        return notification.build();
    }

    /** Those of {@code packaging/android/common/res}, which each application holds. */
    private static String words(Context context, String name) {
        return context.getString(resource(context, name));
    }

    private static int resource(Context context, String name) {
        return context.getResources().getIdentifier(name, "string", context.getPackageName());
    }

    /** Hears the button of the notification. */
    public static final class Cancel extends BroadcastReceiver {
        @Override
        public void onReceive(Context context, Intent intent) {
            final PendingResult heard = goAsync();
            loadThen(context, isLoaded -> {
                if (isLoaded) {
                    cancel();
                }
                heard.finish();
            });
        }
    }

    /** See the library of the application. */
    private static native void prepare();

    /** See {@code kit-ui/src/transfers.rs}. */
    private static native String describe();

    private static native void cancel();
}
