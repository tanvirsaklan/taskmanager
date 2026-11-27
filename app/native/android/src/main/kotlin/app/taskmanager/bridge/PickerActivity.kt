package app.taskmanager.bridge

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.provider.DocumentsContract
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.InputStream
import kotlin.concurrent.thread

/** Outcome of the current file dialog, polled by Rust. */
object PickerState {
    private var state = "idle"
    private var path = ""
    private var message = ""

    @Synchronized
    fun begin() {
        check(state != "pending") { "A file dialog is already open." }
        state = "pending"
        path = ""
        message = ""
    }

    @Synchronized
    fun finish(newState: String, newPath: String = "", newMessage: String = "") {
        state = newState
        path = newPath
        message = newMessage
    }

    @Synchronized
    fun cancelIfPending() {
        if (state == "pending") state = "cancelled"
    }

    /** Returns the state and, once it is final, resets it. */
    @Synchronized
    fun take(): JSONObject {
        val result = JSONObject().put("state", state).put("path", path).put("message", message)
        if (state != "pending") state = "idle"
        return result
    }
}

/** Invisible helper around the system "save as" and "open" dialogs. */
class PickerActivity : Activity() {
    companion object {
        private const val EXPORT = 1
        private const val IMPORT = 2

        fun export(context: Context, path: String, name: String) {
            requirePrivate(context, File(path))
            start(context) {
                putExtra("mode", EXPORT).putExtra("path", path).putExtra("name", name)
            }
        }

        fun pick(context: Context, maxBytes: Long) {
            start(context) { putExtra("mode", IMPORT).putExtra("max", maxBytes) }
        }

        private fun start(context: Context, configure: Intent.() -> Unit) {
            PickerState.begin()
            try {
                context.startActivity(
                    Intent(context, PickerActivity::class.java)
                        .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                        .apply(configure)
                )
            } catch (e: Exception) {
                PickerState.finish("error", newMessage = "Could not open the file dialog.")
                throw e
            }
        }

        private fun requirePrivate(context: Context, file: File) {
            val inside = file.canonicalPath.startsWith(context.filesDir.canonicalPath + File.separator)
            require(inside) { "Only files owned by the app can be exported." }
        }

        private fun readLimited(input: InputStream, max: Long): ByteArray {
            val out = ByteArrayOutputStream()
            val buffer = ByteArray(64 * 1024)
            while (true) {
                val n = input.read(buffer)
                if (n < 0) return out.toByteArray()
                require(out.size() + n.toLong() <= max) { "The file is too large to be a backup." }
                out.write(buffer, 0, n)
            }
        }
    }

    private var delivered = false

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (savedInstanceState != null) return
        val mode = intent.getIntExtra("mode", 0)
        val dialog = if (mode == EXPORT) {
            Intent(Intent.ACTION_CREATE_DOCUMENT)
                .setType("application/zip")
                .putExtra(Intent.EXTRA_TITLE, intent.getStringExtra("name"))
        } else {
            // Providers disagree about ZIP types; the contents are validated anyway.
            Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*")
        }
        dialog.addCategory(Intent.CATEGORY_OPENABLE)
        try {
            startActivityForResult(dialog, mode)
        } catch (e: Exception) {
            delivered = true
            PickerState.finish("error", newMessage = "No file manager is available.")
            finish()
        }
    }

    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        delivered = true
        val uri = data?.data
        if (resultCode != RESULT_OK || uri == null) {
            PickerState.finish("cancelled")
            finish()
            return
        }
        // Cloud-backed providers can be slow, so copy off the UI thread.
        val source = intent.getStringExtra("path") ?: ""
        val max = intent.getLongExtra("max", 0)
        thread {
            try {
                if (requestCode == EXPORT) save(File(source), uri) else load(uri, max)
            } catch (e: Exception) {
                PickerState.finish("error", newMessage = e.message ?: "The file could not be copied.")
            }
            runOnUiThread { finish() }
        }
    }

    override fun onDestroy() {
        if (isFinishing && !delivered) PickerState.cancelIfPending()
        super.onDestroy()
    }

    /** Writes the backup, then reads it back and compares every byte. */
    private fun save(source: File, target: Uri) {
        val bytes = source.readBytes()
        try {
            contentResolver.openOutputStream(target, "wt").use { out ->
                requireNotNull(out) { "The destination could not be opened." }
                out.write(bytes)
                out.flush()
            }
            val written = contentResolver.openInputStream(target).use { input ->
                requireNotNull(input) { "The saved file could not be checked." }
                readLimited(input, bytes.size.toLong())
            }
            check(written.contentEquals(bytes)) { "The saved file does not match the backup." }
        } catch (e: Exception) {
            // Never leave a broken backup behind that looks like a good one.
            runCatching { DocumentsContract.deleteDocument(contentResolver, target) }
            throw e
        } finally {
            source.delete()
        }
        PickerState.finish("done")
    }

    private fun load(source: Uri, max: Long) {
        val bytes = contentResolver.openInputStream(source).use { input ->
            requireNotNull(input) { "The file could not be opened." }
            readLimited(input, max)
        }
        val copy = File(filesDir, "import.zip")
        copy.writeBytes(bytes)
        PickerState.finish("done", newPath = copy.absolutePath)
    }
}
