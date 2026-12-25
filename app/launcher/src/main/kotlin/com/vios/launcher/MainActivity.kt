package com.vios.launcher

import android.app.Activity
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.system.Os
import android.system.OsConstants
import android.widget.Button
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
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
 * ViOS launcher, milestone A6.
 *
 * The app spawns `libviosd.so` (the Rust daemon, packaged in jniLibs), speaks newline
 * delimited JSON with it over the child's stdin/stdout and shows what comes back.
 *
 * A2 requests the daemon through KazeSU and reports its actual UID and SELinux context.
 * If KazeSU/su is unavailable or exits without a handshake, the launcher falls back to
 * spawning the daemon unprivileged (the A1 behavior) and says so. A3 adds the read-only
 * probe command button and log copy; A4 adds a Status button and keeps the last daemon
 * identity (pid/uid/context) when a reply such as `probe` does not repeat the pid, while
 * extending the read-only probe with input/binder/backlight inventory. A5 (daemon 0.3.0,
 * protocol 5) trims the NUL off the reported SELinux context and adds read-only
 * touch-axis caps, current backlight, battery, thermal-zone and VINTF counts to the
 * probe. A6 auto-runs probe when the daemon enters `running` state, so the inventory
 * is shown immediately after start without pressing the Probe button. A7 (daemon 0.4.0,
 * protocol 6) adds the read-only touch-stream row: `touch.on`/`touch.off` start and stop
 * a daemon-side reader thread that emits `{"event":"touch",...}` frames; the node is
 * opened O_RDONLY and never grabbed, so Android keeps full input. Frames update the
 * live touch readout and are deliberately not appended to the 500-line log ring.
 * A8 (daemon 0.5.0, protocol 7) adds the app-driven iOS session: the Session status /
 * Start iOS / Return to Origin buttons send `ios.status` / `ios.start` / `ios.stop`,
 * which viosd runs as the staged root script `/data/local/tmp/oneios/bin/oneios_root.sh`
 * (`status`, `switch <versionCode> 1`, `return`) — the same contract as the host tool's
 * `phone status/switch/return`. The session panel shows the script's `@@RESULT` state;
 * the Start button takes the installed OneOS app's versionCode on the phone.
 */
class MainActivity : Activity() {
    private val ui = Handler(Looper.getMainLooper())
    private val clock = SimpleDateFormat("HH:mm:ss.SSS", Locale.US)
    private val nextId = AtomicInteger(1)

    /** Log ring, written from the daemon reader thread and read by the UI thread: guard with `logLock`. */
    private val logLines = ArrayDeque<String>()
    private val logLock = Any()

    private lateinit var factsView: TextView
    private lateinit var statusView: TextView
    private lateinit var inventoryView: TextView
    private lateinit var logView: TextView
    private lateinit var logScroll: ScrollView
    private lateinit var startButton: Button
    private lateinit var stopButton: Button
    private lateinit var pingButton: Button
    private lateinit var statusButton: Button
    private lateinit var probeButton: Button
    private lateinit var copyButton: Button
    private lateinit var clearButton: Button
    private lateinit var touchOnButton: Button
    private lateinit var touchOffButton: Button
    private lateinit var touchLiveView: TextView
    private lateinit var iosStatusButton: Button
    private lateinit var iosStartButton: Button
    private lateinit var iosStopButton: Button
    private lateinit var iosSessionView: TextView

    // A8: last rendered iOS session panel text (null = placeholder).
    private var iosSessionText: String? = null

    @Volatile private var daemon: Process? = null
    @Volatile private var daemonIn: BufferedWriter? = null
    @Volatile private var handshakeSeen = false
    @Volatile private var suppressFallback = false
    @Volatile private var autoProbeRequested = false

    // Last identity reported by a reply that carried the full facts (hello/status).
    private var knownPid: Int? = null
    private var knownUid: String? = null
    private var knownRooted = false
    private var knownContext: String? = null
    private var lastProbeAt: String? = null
    private var lastState = ""

    // Hardware inventory from the last probe reply, shown in its own panel.
    private var inventory: Inventory? = null

    // A7: live read-only touch stream. `touchStreaming`/`touchNode`/`touchLast` describe
    // the daemon-side stream; the readout is rebuilt from them plus each unsolicited
    // frame. All UI-thread state (daemon lines arrive via `ui.post`), no extra locks.
    private var touchStreaming = false
    private var touchNode: String? = null
    private var touchLast: String? = null
    private var touchSummary: String? = null

    /**
     * Key fields of the daemon's `probe` reply (`data` object, protocol 5). Everything here
     * comes straight from the JSON payload, so the panel cannot drift from what the daemon
     * actually read; absent values stay null/"?" rather than 0.
     */
    private data class Inventory(
        val kernel: String?,
        val batteryPercent: String?,
        val batteryStatus: String?,
        val backlightCur: String?,
        val backlightMax: String?,
        val thermalZones: String?,
        val vintfManifests: String?,
        val inputNodes: Int,
        val touch: String?,
        val gpu: String?,
        val ipc: String?
    )

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(R.layout.activity_main)

        factsView = findViewById(R.id.facts)
        statusView = findViewById(R.id.status)
        inventoryView = findViewById(R.id.inventory)
        logView = findViewById(R.id.log)
        logScroll = findViewById(R.id.log_scroll)
        startButton = findViewById(R.id.start)
        stopButton = findViewById(R.id.stop)
        pingButton = findViewById(R.id.ping)
        statusButton = findViewById(R.id.status_button)
        probeButton = findViewById(R.id.probe)
        copyButton = findViewById(R.id.copy)
        clearButton = findViewById(R.id.clear)
        touchOnButton = findViewById(R.id.touch_on)
        touchOffButton = findViewById(R.id.touch_off)
        touchLiveView = findViewById(R.id.touch_live)
        iosStatusButton = findViewById(R.id.ios_status)
        iosStartButton = findViewById(R.id.ios_start)
        iosStopButton = findViewById(R.id.ios_stop)
        iosSessionView = findViewById(R.id.ios_session)

        factsView.text = deviceFacts()
        setState("not running", "press Start")
        showIosSession()
        log("ViOS launcher, milestone A8")
        log("stub: no XNU, no image set, no device access, nothing flashed")

        startButton.setOnClickListener { startDaemon() }
        stopButton.setOnClickListener { stopDaemon() }
        pingButton.setOnClickListener { sendCommand("hello") }
        statusButton.setOnClickListener { sendCommand("status") }
        probeButton.setOnClickListener { sendCommand("probe") }
        copyButton.setOnClickListener { copyLog() }
        // A7: the daemon picks the primary node itself (most multitouch slots); frames
        // arrive as unsolicited {"event":"touch"} lines, never grabbed, read-only.
        touchOnButton.setOnClickListener { sendCommand("touch.on") }
        touchOffButton.setOnClickListener { sendCommand("touch.off") }
        // A8: the app drives the OneiOS session through viosd (oneios_root.sh verbs).
        iosStatusButton.setOnClickListener { sendCommand("ios.status") }
        // The switch records an app versionCode (switch.log, ONEIOS_APP_VERSION_CODE). The
        // OneOS app (com.fahadali.oneos) is not installed on this phone, so pass the ViOS
        // launcher's own versionCode explicitly instead of letting viosd look it up.
        iosStartButton.setOnClickListener {
            sendCommand("ios.start", BuildConfig.VERSION_CODE.toString())
        }
        iosStopButton.setOnClickListener { sendCommand("ios.stop") }
        clearButton.setOnClickListener {
            synchronized(logLock) { logLines.clear() }
            renderLog()
        }
    }

    override fun onDestroy() {
        suppressFallback = true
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

        handshakeSeen = false
        suppressFallback = false
        // Arm the A6 auto-probe: the first successful `start` reply triggers one read-only
        // probe so the inventory shows without pressing the Probe button.
        autoProbeRequested = true
        knownPid = null
        knownUid = null
        knownRooted = false
        knownContext = null
        lastProbeAt = null
        inventory = null
        showInventory(null)
        resetTouchUi()
        lastState = ""
        try {
            val command = "exec ${shellQuote(binary.absolutePath)} --stdio"
            launchProcess(ProcessBuilder("su", "-c", command), viaSu = true, binary = binary)
        } catch (t: Throwable) {
            log("KazeSU spawn failed: ${t.javaClass.simpleName}: ${t.message}")
            startUnprivilegedFallback(binary)
        }
    }

    private fun launchProcess(builder: ProcessBuilder, viaSu: Boolean, binary: File) {
        builder.redirectErrorStream(true)
        val process = builder.start()
        daemon = process
        daemonIn = BufferedWriter(OutputStreamWriter(process.outputStream, Charsets.UTF_8))
        if (viaSu) {
            log("requested KazeSU for ${binary.name}; waiting for daemon identity")
            setState("starting", "KazeSU handshake")
        } else {
            log("root unavailable; spawned ${binary.name} unprivileged (A1 fallback)")
            setState("starting", "unprivileged handshake")
        }
        Thread({ pump(process, viaSu, binary) }, "viosd-reader").apply { isDaemon = true }.start()
        sendCommand("hello")
        sendCommand("start")
        // After start succeeds, auto-run probe to show inventory immediately.
        // The actual probe send happens in onDaemonLine when state becomes "running".
    }

    private fun startUnprivilegedFallback(binary: File) {
        if (isDestroyed || suppressFallback) return
        log("root unavailable: grant this app root in KazeSU and retry for a rooted daemon")
        try {
            launchProcess(ProcessBuilder(binary.absolutePath, "--stdio"), viaSu = false, binary = binary)
        } catch (t: Throwable) {
            log("unprivileged spawn failed: ${t.javaClass.simpleName}: ${t.message}")
            daemon = null
            daemonIn = null
            resetTouchUi()
            setState("not running", "spawn failed")
        }
    }

    private fun pump(process: Process, viaSu: Boolean, binary: File) {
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
            val wasCurrent = daemon === process
            if (wasCurrent) {
                daemon = null
                daemonIn = null
            }
            if (wasCurrent && viaSu && !handshakeSeen && !suppressFallback && !isDestroyed) {
                startUnprivilegedFallback(binary)
            } else {
                if (wasCurrent) {
                    inventory = null
                    showInventory(null)
                    resetTouchUi()
                }
                setState("not running", if (code == 0) "stopped" else "exited")
            }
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
        // A7: an unsolicited touch frame from the daemon's reader thread. It is not a
        // reply to any command, it does not count as the handshake, and it is not
        // appended to the log (frames can arrive many per second while a finger moves;
        // the 400-line ring would scroll away the useful output).
        if (json.optString("event") == "touch") {
            onTouchFrame(json)
            return
        }
        handshakeSeen = true

        val ok = json.optBoolean("ok", false)
        val cmd = json.optString("cmd")
        val state = json.optString("state")
        val message = json.optString("message")
        val data = json.optJSONObject("data")
        if (data != null) {
            val uid = field(data, "uid")
            val context = field(data, "selinux_context")
            val rooted = data.optBoolean("root", false) && uid == "0"
            if (data.has("pid")) {
                // hello/status carry the full daemon facts, including the pid.
                val pid = data.optInt("pid", 0)
                knownPid = if (pid > 0) pid else null
                knownUid = uid
                knownContext = context
                knownRooted = rooted
                if (cmd == "hello" || cmd == "status") {
                    val launch = if (rooted) "rooted" else "unprivileged (root not obtained)"
                    log("identity| $launch uid=$uid context=$context")
                }
            } else if (knownUid == null) {
                // `probe` reports uid/context too but has no pid; remember the identity
                // without letting a probe reply replace the pid from hello/status.
                knownUid = uid
                knownContext = context
                knownRooted = rooted
            }
        }
        if (cmd == "probe" && ok && data != null) {
            lastProbeAt = clock.format(Date())
            inventory = parseInventory(data)
            showInventory(inventory)
        }
        // A7: keep the live readout in sync with the daemon's stream state.
        if (ok && (cmd == "touch" || cmd == "touch.on" || cmd == "touch.off")) {
            val streaming = data?.optBoolean("streaming", false) ?: false
            val frames = data?.opt("frames")
            val events = data?.opt("events")
            when {
                cmd == "touch.on" && streaming -> {
                    touchStreaming = true
                    touchNode = data?.optString("node")?.takeIf { it.isNotEmpty() }
                    touchLast = null
                    touchSummary = null
                    log("touch| stream started on ${touchNode ?: "?"} (read-only, no grab)")
                }
                streaming -> {
                    // `touch` status while a stream is up: keep the node, show counters.
                    touchStreaming = true
                    touchNode = data?.optString("node")?.takeIf { it.isNotEmpty() } ?: touchNode
                    touchSummary =
                        if (frames != null && events != null) "${frames} frames, ${events} events" else null
                }
                else -> {
                    // `touch.off` (or `touch` while idle): back to off, keep the summary.
                    if (touchStreaming) log("touch| stream stopped")
                    touchStreaming = false
                    if (frames != null && events != null) {
                        touchSummary = "$frames frames, $events events"
                    }
                }
            }
            showTouchLive()
        }
        // A8: iOS session panel. `ios.status` carries the parsed @@RESULT state; a
        // successful start/stop reply triggers one status refresh so the panel shows
        // the new session state without another tap.
        if (cmd == "ios.status" && ok && data != null) {
            iosSessionText = parseIosStatus(data)
            showIosSession()
        }
        if ((cmd == "ios.start" || cmd == "ios.stop") && ok) {
            sendCommand("ios.status")
        }
        if (state.isNotEmpty()) {
            setState(state, describe())
            // A6: auto-run one read-only probe after the daemon enters `running`, so the
            // inventory shows without pressing the Probe button.
            if (state == "running" && autoProbeRequested && cmd == "start" && ok) {
                autoProbeRequested = false
                log("auto: probe after start (read-only)")
                sendCommand("probe")
            }
        } else if (cmd == "probe" && ok) {
            // Probe replies may omit the state; refresh the status line anyway.
            setState(lastState, describe())
        }
        log((if (ok) "reply| $cmd: " else "error| $cmd: ") + message)
    }

    private fun describe(): String {
        val uid = knownUid ?: return "stub"
        val context = knownContext ?: "?"
        val pid = knownPid?.let { "pid $it, " } ?: ""
        val root = if (knownRooted) "root" else "unprivileged"
        val probed = lastProbeAt?.let { ", probed $it" } ?: ""

        return "${pid}uid=$uid context=$context, $root, stub$probed"
    }

    /**
     * Build the inventory from the probe reply's structured `data` object. Nothing is guessed:
     * a key the daemon could not read stays null and renders as `?`.
     */
    private fun parseInventory(data: JSONObject): Inventory {
        val present = data.optJSONObject("present")

        // The primary touchscreen is the node with the most multitouch slots; a fingerprint
        // or proximity sensor tops out at one. Ties fall back to surface area, then a
        // device that self-reports `direct`. (None self-report `direct` on this device — the
        // ioctl reads 0 even though /proc/bus shows PROP=2 — so slots is the reliable signal.)
        val caps = data.optJSONArray("input_caps")
        var best: JSONObject? = null
        var bestSlots = -1L
        var bestArea = -1L
        var bestDirect = false
        if (caps != null) {
            for (i in 0 until caps.length()) {
                val c = caps.optJSONObject(i) ?: continue
                val slots = c.optLong("slots", 1L)
                val area = c.optLong("x_max") * c.optLong("y_max")
                val direct = c.optBoolean("direct", false)
                val better = when {
                    slots > bestSlots -> true
                    slots < bestSlots -> false
                    area > bestArea -> true
                    area < bestArea -> false
                    else -> direct && !bestDirect
                }
                if (better || best == null) {
                    best = c
                    bestSlots = slots
                    bestArea = area
                    bestDirect = direct
                }
            }
        }
        val touch = best?.let {
            val size = "${it.opt("x_max") ?: "?"}x${it.opt("y_max") ?: "?"}"
            val slots = if (it.isNull("slots")) "?" else it.opt("slots")
            val direct = if (it.optBoolean("direct")) " direct" else ""
            "${it.optString("event")} ${it.optString("name")} $size slots=$slots$direct"
        }

        fun flag(key: String): String? =
            present?.let { if (it.isNull(key)) "?" else if (it.optBoolean(key)) "yes" else "no" }

        return Inventory(
            kernel = str(data, "kernel_release"),
            batteryPercent = str(data, "battery_capacity"),
            batteryStatus = str(data, "battery_status"),
            backlightCur = str(data, "backlight_brightness"),
            backlightMax = str(data, "backlight_max"),
            thermalZones = str(data, "thermal_zones"),
            vintfManifests = str(data, "vintf_manifests"),
            inputNodes = data.optJSONArray("input_nodes")?.length() ?: 0,
            touch = touch,
            gpu = listOfNotNull(
                flag("mali0")?.let { "mali0 $it" },
                flag("dri_card0")?.let { "card0 $it" },
                flag("libvulkan")?.let { "vulkan $it" },
                flag("libGLESv2")?.let { "gles $it" }
            ).takeIf { it.isNotEmpty() }?.joinToString("  "),
            ipc = listOfNotNull(
                flag("binder")?.let { "binder $it" },
                flag("hwbinder")?.let { "hwbinder $it" },
                flag("ashmem")?.let { "ashmem $it" },
                flag("udmabuf")?.let { "udmabuf $it" }
            ).takeIf { it.isNotEmpty() }?.joinToString("  ")
        )
    }

    /** Render the hardware inventory panel (cleared when there is no probe yet). */
    private fun showInventory(inv: Inventory?) {
        if (inv == null) {
            inventoryView.text = getString(R.string.inventory_placeholder)
            return
        }
        val lines = listOfNotNull(
            listOfNotNull(
                inv.kernel?.let { "kernel $it" },
                knownUid?.let { "uid $it" }
            ).joinToString("  "),
            listOfNotNull(
                inv.batteryPercent?.let { "battery $it%${inv.batteryStatus?.let { s -> " $s" } ?: ""}" },
                if (inv.backlightMax != null) "bl ${inv.backlightCur ?: "?"}/${inv.backlightMax}" else null
            ).joinToString("  "),
            listOfNotNull(
                inv.thermalZones?.let { "thermal $it zones" },
                inv.vintfManifests?.let { "vintf $it" }
            ).joinToString("  "),
            inv.touch?.let { "touch $it  (${inv.inputNodes} event nodes)" },
            inv.gpu,
            inv.ipc
        ).filter { it.isNotEmpty() && it != "  " }
        inventoryView.text = lines.joinToString("\n")
    }

    /**
     * A7: one unsolicited `{"event":"touch"}` frame. Rebuilds only the live readout;
     * the log ring is never touched. Coordinates are in the panel's native axis space
     * (this device: 0..10799 x 0..23999), not screen pixels.
     */
    private fun onTouchFrame(json: JSONObject) {
        val seq = json.optLong("seq")
        val down = json.optInt("down")
        val slotsJson = json.optJSONArray("slots")
        val shown = (0 until (slotsJson?.length() ?: 0))
            .map { i ->
                val pair = slotsJson?.optJSONArray(i)
                if (pair != null && pair.length() >= 2) "s$i=${pair.optInt(0)},${pair.optInt(1)}"
                else "s$i=?"
            }
        val slotsText = when {
            shown.isEmpty() -> ""
            shown.size <= 4 -> shown.joinToString("  ")
            else -> shown.take(4).joinToString("  ") + "  +${shown.size - 4} more"
        }
        touchLast = "seq=$seq down=$down${if (slotsText.isNotEmpty()) "  $slotsText" else ""}"
        showTouchLive()
    }

    /** A7: render the live touch readout from the current stream state. */
    private fun showTouchLive() {
        val text = when {
            !touchStreaming -> getString(R.string.touch_live_off)
            else -> {
                val node = touchNode?.let { " ($it)" } ?: ""
                val last = touchLast?.let { "  last $it" } ?: ""
                val summary = touchSummary?.let { "  [$it]" } ?: ""
                "touch stream: on$node$summary$last"
            }
        }
        postUi { touchLiveView.text = text }
    }

    /** A7: back to the off state after the daemon stopped, exited, or fell back. */
    private fun resetTouchUi() {
        touchStreaming = false
        touchNode = null
        touchLast = null
        touchSummary = null
        showTouchLive()
    }

    /**
     * A8: one-line-per-fact rendering of the `ios.status` reply (`data` object built by
     * viosd from `oneios_root.sh status` plus the live session check).
     */
    private fun parseIosStatus(data: JSONObject): String {
        val open = data.optBoolean("session_open", false)
        val session = data.optString("session")
        val stage = data.optString("stage")
        val ready = when {
            data.isNull("ready") -> "?"
            data.optBoolean("ready") -> "1"
            else -> "0"
        }
        val detail = data.optString("ready_detail")
        val outcome = data.optString("outcome")
        val scriptOk = data.optBoolean("script_ok", false)
        return buildString {
            append("iOS session: ")
            append(if (open) "OPEN" else "closed")
            if (session.isNotEmpty()) append(" ($session)")
            append("  stage=${stage.ifEmpty { "?" }}  ready=$ready")
            if (detail.isNotEmpty()) append("\n  $detail")
            if (outcome.isNotEmpty() && outcome != "none") append("\n  outcome: $outcome")
            if (!scriptOk) append("\n  oneios_root.sh status gave no @@OK status line")
        }
    }

    /** A8: render the session panel (placeholder when nothing was asked yet). */
    private fun showIosSession() {
        val text = iosSessionText ?: getString(R.string.ios_session_placeholder)
        postUi { iosSessionView.text = text }
    }

    /** Probe string/number field as text, or null when the daemon could not read it. */
    private fun str(data: JSONObject, key: String): String? {
        val value = data.opt(key)
        if (value == null || value == JSONObject.NULL) return null
        val text = value.toString()
        return text.takeIf { it.isNotEmpty() && it != "?" }
    }

    private fun field(data: JSONObject, key: String): String {
        val value = data.opt(key)
        return if (value == null || value == JSONObject.NULL) "?" else value.toString()
    }

    /**
     * Send one command. `arg` is optional (A7: `touch.on` accepts `eventX`); when null the
     * daemon runs the command with its default behavior.
     */
    private fun sendCommand(command: String, arg: String? = null) {
        val writer = daemonIn
        if (writer == null) {
            log("no daemon; press Start first")
            return
        }
        // Auto-probe is triggered by the start reply; manual probe is still available.
        if (command == "probe") {
            autoProbeRequested = false // manual probe overrides auto
        }
        val id = nextId.getAndIncrement()
        try {
            val request = JSONObject()
                .put("id", id)
                .put("cmd", command)
                .apply { if (arg != null) put("arg", arg) }
                .toString()
            writer.write(request)
            writer.write("\n")
            writer.flush()
            log(if (arg != null) "app| $command $arg (#$id)" else "app| $command (#$id)")
        } catch (t: Throwable) {
            log("send failed: ${t.javaClass.simpleName}: ${t.message}")
            daemonIn = null
        }
    }

    private fun stopDaemon() {
        suppressFallback = true
        autoProbeRequested = false
        lastProbeAt = null
        inventory = null
        showInventory(null)
        resetTouchUi()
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
            append("launcher  ${BuildConfig.VERSION_NAME} (A8)")
        }
    }

    private fun copyLog() {
        val text = synchronized(logLock) { logLines.joinToString("\n") }
        if (text.isEmpty()) {
            Toast.makeText(this, "log is empty", Toast.LENGTH_SHORT).show()
            return
        }
        val clipboard = getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager
        clipboard.setPrimaryClip(ClipData.newPlainText("ViOS log", text))
        Toast.makeText(this, "log copied", Toast.LENGTH_SHORT).show()
    }

    private fun setState(state: String, detail: String) {
        lastState = state
        postUi { statusView.text = getString(R.string.status_format, state, detail) }
    }

    /** View updates come from the daemon reader thread too; always land them on the UI thread. */
    private fun postUi(block: () -> Unit) {
        runOnUiThread {
            if (!isDestroyed) block()
        }
    }

    private fun log(line: String) {
        val stamp = synchronized(clock) { clock.format(Date()) }
        val snapshot = synchronized(logLock) {
            logLines.addLast("$stamp  $line")
            while (logLines.size > MAX_LOG_LINES) {
                logLines.removeFirst()
            }
            logLines.toList()
        }
        renderLog(snapshot)
    }

    private fun renderLog(snapshot: List<String> = synchronized(logLock) { logLines.toList() }) {
        postUi {
            logView.text = snapshot.joinToString("\n")
            logScroll.post { logScroll.fullScroll(ScrollView.FOCUS_DOWN) }
        }
    }

    private companion object {
        const val DAEMON_NAME = "libviosd.so"
        const val MAX_LOG_LINES = 400
    }

    private fun shellQuote(value: String): String = "'" + value.replace("'", "'\\''") + "'"
}
