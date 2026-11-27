package app.taskmanager.bridge

import android.Manifest
import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.provider.Settings
import org.json.JSONArray
import org.json.JSONObject
import java.util.GregorianCalendar

object Notifications {
    private const val CHANNEL = "task_alerts"
    private const val PREFS = "task_alerts"
    private const val ITEMS = "items"

    private fun manager(context: Context) =
        context.getSystemService(Context.NOTIFICATION_SERVICE) as NotificationManager

    private fun alarms(context: Context) =
        context.getSystemService(Context.ALARM_SERVICE) as AlarmManager

    private fun canBeExact(context: Context) =
        Build.VERSION.SDK_INT < 31 || alarms(context).canScheduleExactAlarms()

    private fun allowed(context: Context): Boolean {
        val permitted = Build.VERSION.SDK_INT < 33 ||
            context.checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) ==
            PackageManager.PERMISSION_GRANTED
        return permitted && manager(context).areNotificationsEnabled()
    }

    fun status(context: Context): JSONObject = JSONObject()
        .put("permission", if (allowed(context)) "granted" else "denied")
        .put("exact", canBeExact(context))

    fun openExactAlarmSettings(context: Context) {
        if (Build.VERSION.SDK_INT >= 31) {
            context.startActivity(
                Intent(
                    Settings.ACTION_REQUEST_SCHEDULE_EXACT_ALARM,
                    Uri.parse("package:${context.packageName}")
                ).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            )
        }
    }

    /** The data URI makes each reminder's PendingIntent distinct and replaceable. */
    private fun intent(context: Context, id: String) =
        Intent(context, AlarmReceiver::class.java)
            .setData(Uri.parse("taskmanager://alert/${Uri.encode(id)}"))

    /** Times are wall-clock, so they are resolved in the current time zone. */
    private fun epoch(item: JSONObject): Long =
        GregorianCalendar(
            item.getInt("year"), item.getInt("month") - 1, item.getInt("day"),
            item.getInt("hour"), item.getInt("minute")
        ).timeInMillis

    private fun stored(context: Context): JSONArray =
        JSONArray(
            context.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getString(ITEMS, "[]") ?: "[]"
        )

    fun sync(context: Context, items: JSONArray): Int {
        val now = System.currentTimeMillis()
        val old = stored(context)
        for (i in 0 until old.length()) {
            val item = old.getJSONObject(i)
            // An alarm that is already due but delayed by the system is left to fire.
            if (epoch(item) <= now) continue
            val pending = PendingIntent.getBroadcast(
                context, 0, intent(context, item.getString("id")),
                PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE
            ) ?: continue
            alarms(context).cancel(pending)
            pending.cancel()
        }
        context.getSharedPreferences(PREFS, Context.MODE_PRIVATE)
            .edit().putString(ITEMS, items.toString()).commit()
        return schedule(context)
    }

    fun schedule(context: Context): Int {
        val now = System.currentTimeMillis()
        val items = stored(context)
        var count = 0
        for (i in 0 until items.length()) {
            val item = items.getJSONObject(i)
            val at = epoch(item)
            if (at <= now) continue
            val pending = PendingIntent.getBroadcast(
                context, 0,
                intent(context, item.getString("id"))
                    .putExtra("id", item.getString("id"))
                    .putExtra("title", item.getString("title"))
                    .putExtra("body", item.getString("body")),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
            try {
                if (canBeExact(context)) {
                    alarms(context).setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
                } else {
                    alarms(context).setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
                }
            } catch (e: SecurityException) {
                // Permission was revoked between the check and the call.
                alarms(context).setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pending)
            }
            count++
        }
        return count
    }

    fun show(context: Context, id: String, title: String, body: String) {
        if (!allowed(context)) return
        manager(context).createNotificationChannel(
            NotificationChannel(CHANNEL, "Reminders and deadlines", NotificationManager.IMPORTANCE_HIGH)
        )
        val open = context.packageManager.getLaunchIntentForPackage(context.packageName)
        val builder = Notification.Builder(context, CHANNEL)
            .setSmallIcon(R.drawable.tm_ic_notification)
            .setContentTitle(title)
            .setContentText(body)
            .setCategory(Notification.CATEGORY_REMINDER)
            .setVisibility(Notification.VISIBILITY_PRIVATE)
            .setAutoCancel(true)
        if (open != null) {
            builder.setContentIntent(
                PendingIntent.getActivity(context, 0, open, PendingIntent.FLAG_IMMUTABLE)
            )
        }
        manager(context).notify(id, 0, builder.build())
    }
}

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Notifications.show(
            context,
            intent.getStringExtra("id") ?: return,
            intent.getStringExtra("title") ?: return,
            intent.getStringExtra("body") ?: ""
        )
    }
}

/** Alarms are lost on reboot and shift with clock changes; schedule them again. */
class RescheduleReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        Notifications.schedule(context.applicationContext)
    }
}
