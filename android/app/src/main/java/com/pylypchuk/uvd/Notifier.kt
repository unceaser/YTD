package com.pylypchuk.uvd

import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Build
import androidx.core.app.NotificationCompat
import androidx.core.app.NotificationManagerCompat

/**
 * Tells the user how a download ended when they are not looking at UVD — which is the usual
 * case after "Share → UVD" from another app. Tapping a finished one opens the file.
 */
object Notifier {
    private const val CHANNEL = "results"

    /** True while the main screen is on display; nothing is announced then, the queue shows it. */
    @Volatile
    var appVisible = false

    fun finished(appContext: Context, job: Job) {
        val context = appContext.inAppLanguage()
        if (appVisible || (job.status != Status.DONE && job.status != Status.FAILED)) return
        val manager = NotificationManagerCompat.from(context)
        if (!manager.areNotificationsEnabled()) return
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            manager.createNotificationChannel(NotificationChannel(CHANNEL, context.getString(R.string.notif_results), NotificationManager.IMPORTANCE_DEFAULT))
        }
        val done = job.status == Status.DONE
        val target = if (done && job.uri != null) {
            Intent(Intent.ACTION_VIEW).setDataAndType(job.uri, job.mime ?: "*/*").addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
        } else {
            Intent(context, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_SINGLE_TOP or Intent.FLAG_ACTIVITY_NEW_TASK)
        }
        val open = PendingIntent.getActivity(context, job.id, target, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val text = job.detailText(context)
        val notification = NotificationCompat.Builder(context, CHANNEL)
            .setSmallIcon(if (done) R.drawable.ic_stat_done else R.drawable.ic_stat_failed)
            .setContentTitle(job.title)
            .setContentText(text)
            .setStyle(NotificationCompat.BigTextStyle().bigText(text))
            .setAutoCancel(true)
            .setContentIntent(open)
            .build()
        // Never let a notification problem (a missing permission, say) disturb the download itself.
        runCatching { manager.notify(FIRST_ID + job.id, notification) }
    }

    private const val FIRST_ID = 100
}
