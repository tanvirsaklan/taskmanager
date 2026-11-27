package app.taskmanager.bridge

import android.Manifest
import android.app.Activity
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.provider.Settings

/** Invisible helper that shows the Android 13+ notification permission dialog. */
class PermissionActivity : Activity() {
    companion object {
        fun request(context: Context) {
            context.startActivity(
                Intent(context, PermissionActivity::class.java)
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            )
        }
    }

    private var startedAt = 0L

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return
        if (Build.VERSION.SDK_INT >= 33) {
            startedAt = System.currentTimeMillis()
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), 1)
        } else {
            openSettings()
            finish()
        }
    }

    override fun onRequestPermissionsResult(code: Int, names: Array<out String>, results: IntArray) {
        // An instant refusal means Android no longer shows the dialog.
        val silent = System.currentTimeMillis() - startedAt < 400
        if (silent && results.firstOrNull() != android.content.pm.PackageManager.PERMISSION_GRANTED) {
            openSettings()
        }
        finish()
    }

    private fun openSettings() {
        startActivity(
            Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                .putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
        )
    }
}
