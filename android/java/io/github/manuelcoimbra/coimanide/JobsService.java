package io.github.manuelcoimbra.coimanide;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.Service;
import android.content.Context;
import android.content.Intent;
import android.os.IBinder;
import android.os.PowerManager;

/** Keeps Coiman going while programs run in its terminal, with a notification that can stop them. */
public final class JobsService extends Service {
    private static final String CHANNEL = "jobs";
    private static final String STOP = "stop";
    private static final int ID = 1;
    /** A server left running must not keep the device awake for days. */
    private static final long AWAKE_MS = 60 * 60 * 1000L;

    /** Something runs. Android ends an app whose service is stopped before it said what it does. */
    private static boolean wanted;
    private static boolean started;

    private PowerManager.WakeLock awake;

    static {
        System.loadLibrary("coiman_android");
    }

    /** Interrupts the programs that run in the terminals, as Ctrl+C does. */
    private static native void stopJobs();

    /** Called by Coiman: what runs, in words, or null when nothing does any more. */
    public static synchronized void show(Context context, String title, String names, String stop) {
        Intent intent = new Intent(context, JobsService.class);
        wanted = names != null;
        if (!wanted) {
            if (started) {
                context.stopService(intent);
            }
            return;
        }
        intent.putExtra("title", title).putExtra("names", names).putExtra("stop", stop);
        context.startForegroundService(intent);
    }

    /** Coiman closes: what runs is ended, and the notification goes. */
    static synchronized void end(Context context) {
        stopJobs();
        wanted = false;
        if (started) {
            context.stopService(new Intent(context, JobsService.class));
        }
    }

    @Override
    public int onStartCommand(Intent intent, int flags, int startId) {
        if (intent != null && STOP.equals(intent.getAction())) {
            stopJobs();
            if (awake == null) {
                stopSelf();
            }
            return START_NOT_STICKY;
        }
        if (intent == null) {
            stopSelf();
            return START_NOT_STICKY;
        }
        startForeground(ID, notification(intent));
        if (awake == null) {
            PowerManager power = (PowerManager) getSystemService(Context.POWER_SERVICE);
            awake = power.newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "coiman:jobs");
            awake.acquire(AWAKE_MS);
        }
        synchronized (JobsService.class) {
            started = true;
            if (!wanted) {
                stopSelf();
            }
        }
        return START_NOT_STICKY;
    }

    private Notification notification(Intent intent) {
        String title = intent.getStringExtra("title");
        NotificationManager manager = (NotificationManager) getSystemService(Context.NOTIFICATION_SERVICE);
        // Low: no sound, no pop-up.
        manager.createNotificationChannel(new NotificationChannel(CHANNEL, title, NotificationManager.IMPORTANCE_LOW));
        Intent open = getPackageManager().getLaunchIntentForPackage(getPackageName());
        Intent stop = new Intent(this, JobsService.class).setAction(STOP);
        return new Notification.Builder(this, CHANNEL)
                .setSmallIcon(R.drawable.ic_notification)
                .setContentTitle(title)
                .setContentText(intent.getStringExtra("names"))
                .setContentIntent(PendingIntent.getActivity(this, 0, open, PendingIntent.FLAG_IMMUTABLE))
                .addAction(new Notification.Action.Builder(
                        null,
                        intent.getStringExtra("stop"),
                        PendingIntent.getService(this, 1, stop, PendingIntent.FLAG_IMMUTABLE)).build())
                .setOngoing(true)
                .build();
    }

    @Override
    public void onDestroy() {
        synchronized (JobsService.class) {
            started = false;
        }
        if (awake != null && awake.isHeld()) {
            awake.release();
        }
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
