package io.github.hearth_console.kit;

import android.app.NotificationManager;
import android.app.job.JobParameters;
import android.app.job.JobService;
import android.os.Handler;
import android.os.Looper;

/** The job that the user asked for, from Android 14 on: see {@link Transfers}. */
public final class TransferJob extends JobService {
    private final Handler handler = new Handler(Looper.getMainLooper());

    private Runnable watch;

    /** The job that runs, if one does. */
    private JobParameters running;

    @Override
    public boolean onStartJob(JobParameters job) {
        running = job;
        setNotification(job, Transfers.ID, Transfers.starting(this), JOB_END_NOTIFICATION_POLICY_REMOVE);
        final NotificationManager notifications = getSystemService(NotificationManager.class);
        watch = new Runnable() {
            @Override
            public void run() {
                final String[] told = Transfers.told();
                if (told == null) {
                    jobFinished(job, false);
                    return;
                }
                notifications.notify(Transfers.ID, Transfers.notification(TransferJob.this, told));
                handler.postDelayed(this, 1000);
            }
        };
        Transfers.loadThen(this, isLoaded -> {
            // It may have been stopped meanwhile.
            if (running != job) {
                return;
            }
            if (isLoaded) {
                watch.run();
            } else {
                jobFinished(job, false);
            }
        });
        return true;
    }

    /** The system takes the job back, as when the network changes: it comes again. */
    @Override
    public boolean onStopJob(JobParameters job) {
        running = null;
        handler.removeCallbacks(watch);
        // Nothing is known before it is loaded.
        return !Transfers.isLoaded() || Transfers.told() != null;
    }
}
