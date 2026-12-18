package com.vios.launcher

import android.app.Activity
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.system.Os
import android.system.OsConstants
import android.widget.Button
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject
import java.io.BufferedWriter
import java.io.File
import java.io.OutputStreamWriter
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger

/**
 * ViOS launcher, milestone A1.
 *
 * The app spawns `libviosd.so` (the Rust daemon, packaged in jniLibs), speaks newline
 * delimited JSON with it over the child's stdin/stdout and shows what comes back.
 *
 * A1 is unprivileged on purpose: the daemon runs as the app's own uid, loads nothing,
 * opens no device node and writes no file. When the app goes away the pipe closes and
 * the daemon exits, so nothing is left running.
 */
class MainActivity : Activity() {
    private val ui = Handler(Looper.getMainLooper())
    private val clock = SimpleDateFormat("HH:mm:ss.SSS", Locale.US)
    private val nextId = AtomicInteger(1)
    private val logLines = ArrayDeque<String>()

    private lateinit var factsView: TextView
    private lateinit var statusView: TextView
    private lateinit var logView: TextView
    private lateinit var logScroll: ScrollView
    private lateinit var startButton: Button
    private lateinit var stopButton: Button
    private lateinit var pingButton: Button
    private lateinit var clearButton: Button

    @Volatile private var daemon: Process? = null
    @Volatile private var daemonIn: BufferedWriter? = null

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        factsView = findViewById(R.id.facts)
        statusView = findViewById(R.id.status)
        logView = findViewById(R.id.log)
        logScroll = findViewById(R.id.log_scroll)
        startButton = findViewById(R.id.start)
        stopButton = findViewById(R.id.stop)
        pingButton = findViewById(R.id.ping)
        clearButton = findViewById(R.id.clear)

        factsView.text = deviceFacts()
        setState("not running", "press Start")
        log("ViOS launcher, milestone A1")
        log("unprivileged stub: no XNU, no image set, no device access, nothing flashed")

        startButton.setOnClickListener { startDaemon() }
        stopButton.setOnClickListener { stopDaemon() }
        pingButton.setOnClickListener { sendCommand("hello") }
        clearButton.setOnClickListener {
            logLines.clear()
            renderLog()
        }
    }

    override fun onDestroy() {
        val process = daemon
        if (process != null && process.isAlive) {
            // Ask, then wait off the UI thread; the pipe closing would also end the daemon.
            sendCommand("shutdown")
            Thread({
                try {
                    if (!process.waitFor(1, TimeUnit.SECONDS)) {
                        process.destroy()
                    }
                } catch (_: InterruptedException) {
                    process.destroy()
                }
            }, "viosd-destroy").apply { isDaemon = true }.start()
        }
        daemon = null
        daemonIn = null
        super.onDestroy()
    }

    private fun startDaemon() {
        val running = daemon
        if (running != null && running.isAlive) {
            log("daemon already running")
            return
        }
        val binary = File(applicationInfo.nativeLibraryDir, DAEMON_NAME)
        if (!binary.exists()) {
            log("daemon missing: ${binary.absolutePath}")
            log("the APK was built without it - use the CI build (see docs/app-milestone-a1.md)")
            return
        }
        if (!binary.canExecute()) {
            log("daemon is not executable: ${binary.absolutePath}")
            return
        }

        try {
            val builder = ProcessBuilder(binary.absolutePath, "--stdio")
            builder.redirectErrorStream(true)
            val process = builder.start()
            daemon = process
            daemonIn = BufferedWriter(OutputStreamWriter(process.outputStream, Charsets.UTF_8))
            log("spawned ${binary.name} (${applicationInfo.nativeLibraryDir})")
            setState("starting", "handshake")
            Thread({ pump(process) }, "viosd-reader").apply { isDaemon = true }.start()
            sendCommand("hello")
            sendCommand("start")
        } catch (t: Throwable) {
            log("spawn failed: ${t.javaClass.simpleName}: ${t.message}")
            daemon = null
            daemonIn = null
            setState("not running", "spawn failed")
        }
    }

    private fun pump(process: Process) {
        try {
            process.inputStream.bufferedReader(Charsets.UTF_8).use { reader ->
                while (true) {
                    val line = reader.readLine() ?: break
                    ui.post { onDaemonLine(line) }
                }
            }
        } catch (_: Throwable) {
            // A destroyed process closes the pipe; the exit is reported below.
        }
        val code = try {
            process.waitFor()
        } catch (_: InterruptedException) {
            -1
        }
        ui.post {
            log("daemon exited (code $code)")
            if (daemon === process) {
                daemon = null
                daemonIn = null
            }
            setState("not running", "exited")
        }
    }

    private fun onDaemonLine(line: String) {
        val text = line.trim()
        if (text.isEmpty()) return
        if (!text.startsWith("{")) {
            // The daemon's stderr, merged in: a startup banner or a warning.
            log("daemon| $text")
            return
        }
        val json = try {
            JSONObject(text)
        } catch (_: Throwable) {
            log("daemon| $text")
            return
        }

        if (json.optString("event") == "log") {
            val level = json.optString("level", "info")
            log("daemon| $level: ${json.optString("line")}")
            return
        }

        val ok = json.optBoolean("ok", false)
        val cmd = json.optString("cmd")
        val state = json.optString("state")
        val message = json.optString("message")
        if (state.isNotEmpty()) {
            setState(state, describe(json))
        }
        log((if (ok) "reply| $cmd: " else "error| $cmd: ") + message)
    }

    private fun describe(json: JSONObject): String {
        val data = json.optJSONObject("data") ?: return "stub"
        val uid = data.opt("uid")?.toString() ?: "?"
        val pid = data.optInt("pid", 0)
        val root = if (data.optBoolean("root", false)) "root" else "unprivileged"
        return "pid $pid, uid $uid, $root, stub"
    }

    private fun sendCommand(command: String) {
        val writer = daemonIn
        if (writer == null) {
            log("no daemon; press Start first")
            return
        }
        val id = nextId.getAndIncrement()
        try {
            val request = JSONObject().put("id", id).put("cmd", command).toString()
            writer.write(request)
            writer.write("\n")
            writer.flush()
            log("app| $command (#$id)")
        } catch (t: Throwable) {
            log("send failed: ${t.javaClass.simpleName}: ${t.message}")
            daemonIn = null
        }
    }

    private fun stopDaemon() {
        val process = daemon
        if (process == null || !process.isAlive) {
            log("daemon not running")
            setState("not running", "stopped")
            return
        }
        sendCommand("shutdown")
        Thread({
            val exited = try {
                process.waitFor(3, TimeUnit.SECONDS)
            } catch (_: InterruptedException) {
                false
            }
            if (!exited) {
                process.destroy()
                ui.post { log("daemon did not exit in 3 s; killed it") }
            }
        }, "viosd-stop").apply { isDaemon = true }.start()
    }

    private fun deviceFacts(): String {
        val abi = Build.SUPPORTED_ABIS.firstOrNull() ?: "?"
        val pageSize = try {
            Os.sysconf(OsConstants._SC_PAGESIZE).toString()
        } catch (_: Throwable) {
            "?"
        }
        val iosData = File("/data/iOS_data")
        val ios = when {
            iosData.isDirectory -> "present"
            iosData.exists() -> "present, not a directory"
            else -> "absent or not readable"
        }
        return buildString {
            appendLine("device    ${Build.MANUFACTURER} ${Build.MODEL} (${Build.DEVICE})")
            appendLine("android   ${Build.VERSION.RELEASE} (API ${Build.VERSION.SDK_INT})")
            appendLine("abi       $abi")
            appendLine("page      $pageSize bytes")
            appendLine("iOS data  $ios")
            append("launcher  ${BuildConfig.VERSION_NAME} (A1)")
        }
    }

    private fun setState(state: String, detail: String) {
        statusView.text = getString(R.string.status_format, state, detail)
    }

    private fun log(line: String) {
        if (isDestroyed) return
        logLines.addLast("${clock.format(Date())}  $line")
        while (logLines.size > MAX_LOG_LINES) {
            logLines.removeFirst()
        }
        renderLog()
    }

    private fun renderLog() {
        logView.text = logLines.joinToString("\n")
        logScroll.post { logScroll.fullScroll(ScrollView.FOCUS_DOWN) }
    }

    private companion object {
        const val DAEMON_NAME = "libviosd.so"
        const val MAX_LOG_LINES = 400
    }
}
