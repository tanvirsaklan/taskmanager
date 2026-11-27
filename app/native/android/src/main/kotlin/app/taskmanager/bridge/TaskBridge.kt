package app.taskmanager.bridge

import android.content.Context
import android.content.res.Configuration
import org.json.JSONObject
import java.util.Calendar
import java.util.GregorianCalendar

/**
 * The single entry point called from Rust: one JSON request, one JSON reply.
 *
 * Replies are `{"ok": ...}` or `{"error": "message"}`. Nothing here blocks:
 * dialogs run in their own activities and Rust polls for the outcome.
 */
object TaskBridge {
    @JvmStatic
    fun invoke(context: Context, request: String): String {
        return try {
            val json = JSONObject(request)
            JSONObject().put("ok", handle(context, json)).toString()
        } catch (e: Exception) {
            JSONObject().put("error", e.message ?: e.javaClass.simpleName).toString()
        }
    }

    private fun handle(context: Context, request: JSONObject): Any {
        val app = context.applicationContext
        return when (val op = request.getString("op")) {
            "data_dir" -> app.filesDir.absolutePath
            "now" -> {
                // Always Gregorian, whatever the device locale prefers.
                val c = GregorianCalendar()
                JSONObject()
                    .put("year", c.get(Calendar.YEAR))
                    .put("month", c.get(Calendar.MONTH) + 1)
                    .put("day", c.get(Calendar.DAY_OF_MONTH))
                    .put("hour", c.get(Calendar.HOUR_OF_DAY))
                    .put("minute", c.get(Calendar.MINUTE))
            }
            "system_theme" -> {
                val night = app.resources.configuration.uiMode and
                    Configuration.UI_MODE_NIGHT_MASK
                JSONObject().put("dark", night == Configuration.UI_MODE_NIGHT_YES)
            }
            // The status bar follows the system theme on Android.
            "set_theme" -> true
            "notify_status" -> Notifications.status(app)
            "notify_request" -> {
                PermissionActivity.request(app)
                true
            }
            "exact_settings" -> {
                Notifications.openExactAlarmSettings(app)
                true
            }
            "notify_sync" -> Notifications.sync(app, request.getJSONArray("items"))
            "notify_test" -> {
                Notifications.show(
                    app, "test", "Notifications work",
                    "Reminders and deadlines will appear like this."
                )
                true
            }
            "export_file" -> {
                PickerActivity.export(app, request.getString("path"), request.getString("name"))
                true
            }
            "import_file" -> {
                PickerActivity.pick(app, request.getLong("max_bytes"))
                true
            }
            "picker_result" -> PickerState.take()
            else -> throw IllegalArgumentException("Unknown operation $op")
        }
    }
}
