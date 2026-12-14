package app.ruztune.player

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.pm.ServiceInfo
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.media.AudioAttributes
import android.media.AudioFocusRequest
import android.media.AudioManager
import android.media.MediaMetadata
import android.media.session.MediaSession
import android.media.session.PlaybackState
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.os.PowerManager
import android.util.Log
import android.view.KeyEvent
import org.json.JSONObject
import java.io.ByteArrayOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

class MediaPlaybackService : Service() {
    companion object {
        private const val CHANNEL = "playback"
        private const val ID = 1
        private const val MAX_ARTWORK_BYTES = 4 * 1024 * 1024
        private const val MAX_ARTWORK_DIM = 512
        // Activity and service share the main looper. Avoid sending every
        // progress tick through startForegroundService or a Binder parcel.
        private var current: MediaPlaybackService? = null
        private var latest: JSONObject? = null

        fun sync(context: Context, state: JSONObject) {
            latest = state
            current?.let {
                it.update(state)
                return
            }
            if (!state.optBoolean("playing", false)) return
            val intent = Intent(context, MediaPlaybackService::class.java)
            try {
                if (Build.VERSION.SDK_INT >= 26) context.startForegroundService(intent)
                else context.startService(intent)
            } catch (error: IllegalStateException) {
                // Android 12+ can reject a start if the activity just lost visibility.
                Log.w("RuzTune", "Cannot start playback service", error)
            }
        }
    }

    private lateinit var session: MediaSession
    private lateinit var wake: PowerManager.WakeLock
    private var audioManager: AudioManager? = null
    private var focusRequest: AudioFocusRequest? = null
    private var resumeAfterTransientLoss = false
    private val artworkExecutor = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())
    private var previous: JSONObject? = null
    private var currentCoverUrl: String = ""
    private var loadedCoverUrl: String = ""
    private var loadedArtwork: Bitmap? = null
    private var noisyRegistered = false
    private val becomingNoisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                resumeAfterTransientLoss = false
                send("pause")
            }
        }
    }
    private val audioFocusListener = AudioManager.OnAudioFocusChangeListener { change ->
        when (change) {
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT,
            AudioManager.AUDIOFOCUS_LOSS_TRANSIENT_CAN_DUCK -> {
                val wasPlaying = latest?.optBoolean("playing", false) == true
                if (wasPlaying) {
                    resumeAfterTransientLoss = true
                    send("pause")
                }
            }
            AudioManager.AUDIOFOCUS_GAIN -> {
                if (resumeAfterTransientLoss) {
                    resumeAfterTransientLoss = false
                    send("resume")
                }
            }
            AudioManager.AUDIOFOCUS_LOSS -> {
                resumeAfterTransientLoss = false
                if (latest?.optBoolean("playing", false) == true) {
                    send("pause")
                }
            }
        }
    }

    private external fun playerCommand(message: String)

    private fun requestAudioFocus() {
        val am = audioManager ?: return
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                val req = focusRequest ?: AudioFocusRequest.Builder(AudioManager.AUDIOFOCUS_GAIN)
                    .setAudioAttributes(
                        AudioAttributes.Builder()
                            .setUsage(AudioAttributes.USAGE_MEDIA)
                            .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                            .build()
                    )
                    .setAcceptsDelayedFocusGain(false)
                    .setOnAudioFocusChangeListener(audioFocusListener, mainHandler)
                    .build().also { focusRequest = it }
                am.requestAudioFocus(req)
            } else {
                @Suppress("DEPRECATION")
                am.requestAudioFocus(
                    audioFocusListener,
                    AudioManager.STREAM_MUSIC,
                    AudioManager.AUDIOFOCUS_GAIN
                )
            }
        } catch (error: Throwable) {
            Log.w("RuzTune", "Audio focus request failed", error)
        }
    }

    private fun abandonAudioFocus() {
        val am = audioManager ?: return
        try {
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
                focusRequest?.let { am.abandonAudioFocusRequest(it) }
            } else {
                @Suppress("DEPRECATION")
                am.abandonAudioFocus(audioFocusListener)
            }
        } catch (_: Throwable) {
        }
    }

    private fun handleMediaKeyIntent(intent: Intent?): Boolean {
        if (intent == null) return false
        val event: KeyEvent? = if (Build.VERSION.SDK_INT >= 33) {
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT)
        }
        if (event == null) return false
        if (event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0) return true
        return when (event.keyCode) {
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
            KeyEvent.KEYCODE_HEADSETHOOK -> {
                // Use real WebView audio state toggle so double-tap on earbuds always pauses AND resumes!
                send("play")
                true
            }
            KeyEvent.KEYCODE_MEDIA_PLAY -> {
                send("resume")
                true
            }
            KeyEvent.KEYCODE_MEDIA_PAUSE,
            KeyEvent.KEYCODE_MEDIA_STOP -> {
                send("pause")
                true
            }
            KeyEvent.KEYCODE_MEDIA_NEXT -> {
                send("next")
                true
            }
            KeyEvent.KEYCODE_MEDIA_PREVIOUS -> {
                send("prev")
                true
            }
            else -> false
        }
    }

    private fun send(cmd: String, position: Long? = null) {
        if (cmd == "play" || cmd == "resume" || cmd == "next" || cmd == "prev") {
            requestAudioFocus()
            if (!session.isActive) session.isActive = true
            // Hold a brief wake lock so locked-screen headphone unpause never stalls before WebView runs JS.
            if (!wake.isHeld) {
                try {
                    wake.acquire(6_000L)
                } catch (_: Throwable) {
                }
            }
        }
        val message = JSONObject().put("cmd", cmd)
        if (position != null) message.put("position", position / 1000.0)
        val payload = message.toString()
        // Deliver directly to the WebView on the main thread so background pause/play/skip
        // never stalls waiting for a throttled HTTP long-poll; fall back to JNI queue otherwise.
        if (!MainActivity.dispatchCommand(payload)) {
            playerCommand(payload)
        }
    }

    override fun onCreate() {
        super.onCreate()
        audioManager = getSystemService(AudioManager::class.java)
        if (Build.VERSION.SDK_INT >= 26) {
            requireNotNull(getSystemService(NotificationManager::class.java)).createNotificationChannel(
                NotificationChannel(CHANNEL, "RuzTune", NotificationManager.IMPORTANCE_LOW)
            )
        }
        wake = requireNotNull(getSystemService(PowerManager::class.java))
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "RuzTune:Playback")
        wake.setReferenceCounted(false)

        session = MediaSession(this, "RuzTune")
        @Suppress("DEPRECATION")
        session.setFlags(
            MediaSession.FLAG_HANDLES_MEDIA_BUTTONS or
                MediaSession.FLAG_HANDLES_TRANSPORT_CONTROLS
        )
        try {
            val mbIntent = Intent(Intent.ACTION_MEDIA_BUTTON)
                .setClass(this, MediaPlaybackService::class.java)
            val mbFlags = PendingIntent.FLAG_UPDATE_CURRENT or
                if (Build.VERSION.SDK_INT >= 31) PendingIntent.FLAG_MUTABLE else 0
            @Suppress("DEPRECATION")
            session.setMediaButtonReceiver(PendingIntent.getService(this, 10, mbIntent, mbFlags))
        } catch (error: Throwable) {
            Log.w("RuzTune", "Media button receiver registration skipped", error)
        }

        session.setCallback(object : MediaSession.Callback() {
            override fun onMediaButtonEvent(mediaButtonIntent: Intent): Boolean {
                return if (handleMediaKeyIntent(mediaButtonIntent)) true
                else super.onMediaButtonEvent(mediaButtonIntent)
            }
            override fun onPlay() = send("resume")
            override fun onPause() = send("pause")
            override fun onStop() = send("pause")
            override fun onSkipToNext() = send("next")
            override fun onSkipToPrevious() = send("prev")
            override fun onSeekTo(pos: Long) = send("seek", pos)
        })
        session.isActive = true

        try {
            val filter = IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY)
            if (Build.VERSION.SDK_INT >= 33) {
                registerReceiver(becomingNoisyReceiver, filter, Context.RECEIVER_NOT_EXPORTED)
            } else {
                @Suppress("DEPRECATION")
                registerReceiver(becomingNoisyReceiver, filter)
            }
            noisyRegistered = true
        } catch (error: Exception) {
            Log.w("RuzTune", "Becoming-noisy receiver failed", error)
        }
        current = this
    }

    override fun onBind(intent: Intent) = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val state = latest
        if (intent?.action == Intent.ACTION_MEDIA_BUTTON) {
            handleMediaKeyIntent(intent)
            return START_NOT_STICKY
        }
        if (state == null) {
            stopSelf()
        } else {
            if (previous == null) update(state)
            when (val action = intent?.action) {
                "prev", "resume", "pause", "next", "play" -> send(action)
            }
        }
        return START_NOT_STICKY
    }

    private fun update(state: JSONObject) {
        val playing = state.optBoolean("playing", false)
        val duration = (state.optDouble("duration", 0.0) * 1000).toLong()
        val seekable = !state.optBoolean("radio", false) && duration > 0
        val actions = PlaybackState.ACTION_PLAY or PlaybackState.ACTION_PAUSE or
            PlaybackState.ACTION_PLAY_PAUSE or PlaybackState.ACTION_STOP or
            PlaybackState.ACTION_SKIP_TO_PREVIOUS or PlaybackState.ACTION_SKIP_TO_NEXT

        // Keep session active even while paused so Bluetooth headphone play/pause toggles always reach RuzTune!
        if (!session.isActive) session.isActive = true
        if (playing) requestAudioFocus()

        session.setPlaybackState(PlaybackState.Builder()
            .setActions(if (seekable) actions or PlaybackState.ACTION_SEEK_TO else actions)
            .setState(
                if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
                (state.optDouble("position", 0.0) * 1000).toLong(),
                if (playing) 1f else 0f
            ).build())

        val old = previous
        previous = state
        if (old != null && listOf("title", "artist", "album", "cover", "playing", "duration", "radio")
                .all { old.opt(it) == state.opt(it) }) return

        val coverUrl = state.optString("cover", "").trim()
        if (coverUrl != currentCoverUrl) {
            currentCoverUrl = coverUrl
            if (coverUrl.isEmpty()) {
                loadedCoverUrl = ""
                loadedArtwork = null
            } else if (coverUrl != loadedCoverUrl) {
                loadedCoverUrl = ""
                loadedArtwork = null
                fetchArtworkAsync(coverUrl)
            }
        }

        val art = if (coverUrl.isNotEmpty() && loadedCoverUrl == coverUrl) loadedArtwork else null
        publishMetadataAndNotification(state, art)

        if (playing) {
            if (!wake.isHeld) wake.acquire()
        } else {
            if (wake.isHeld) wake.release()
        }
    }

    private fun publishMetadataAndNotification(state: JSONObject, artwork: Bitmap?) {
        val playing = state.optBoolean("playing", false)
        val duration = (state.optDouble("duration", 0.0) * 1000).toLong()
        val seekable = !state.optBoolean("radio", false) && duration > 0
        val title = state.optString("title", "RuzTune")
        val artist = state.optString("artist", "")
        val album = state.optString("album", "")

        val metaBuilder = MediaMetadata.Builder()
            .putString(MediaMetadata.METADATA_KEY_TITLE, title)
            .putString(MediaMetadata.METADATA_KEY_ARTIST, artist)
            .putString(MediaMetadata.METADATA_KEY_ALBUM, album)
            .putLong(MediaMetadata.METADATA_KEY_DURATION, if (seekable) duration else -1L)
        if (artwork != null) {
            metaBuilder
                .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, artwork)
                .putBitmap(MediaMetadata.METADATA_KEY_ART, artwork)
        }
        session.setMetadata(metaBuilder.build())

        val open = PendingIntent.getActivity(this, 0, Intent(this, MainActivity::class.java),
            PendingIntent.FLAG_IMMUTABLE)
        @Suppress("DEPRECATION")
        val builder = if (Build.VERSION.SDK_INT >= 26) Notification.Builder(this, CHANNEL)
            else Notification.Builder(this)
        builder.setSmallIcon(android.R.drawable.ic_media_play)
            .setContentTitle(title).setContentText(artist).setSubText(album)
            .setContentIntent(open).setOnlyAlertOnce(true).setShowWhen(false)
            .setVisibility(Notification.VISIBILITY_PUBLIC).setOngoing(playing)
            .setStyle(Notification.MediaStyle().setMediaSession(session.sessionToken)
                .setShowActionsInCompactView(0, 1, 2))
            .addAction(control("prev", android.R.drawable.ic_media_previous))
            .addAction(if (playing) control("pause", android.R.drawable.ic_media_pause)
                else control("resume", android.R.drawable.ic_media_play))
            .addAction(control("next", android.R.drawable.ic_media_next))
        if (artwork != null) {
            builder.setLargeIcon(artwork)
        }
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(ID, builder.build(), ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(ID, builder.build())
        }
    }

    private fun fetchArtworkAsync(urlStr: String) {
        if (!urlStr.startsWith("http://127.0.0.1:")) return
        artworkExecutor.execute {
            val bmp = downloadBitmap(urlStr) ?: return@execute
            mainHandler.post {
                if (current !== this || currentCoverUrl != urlStr) return@post
                loadedCoverUrl = urlStr
                loadedArtwork = bmp
                latest?.let { publishMetadataAndNotification(it, bmp) }
            }
        }
    }

    private fun downloadBitmap(urlStr: String): Bitmap? {
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
                connectTimeout = 3000
                readTimeout = 5000
                instanceFollowRedirects = false
            }
            if (conn.responseCode !in 200..299) return null
            val out = ByteArrayOutputStream()
            conn.inputStream.use { input ->
                val buf = ByteArray(8192)
                var total = 0
                while (true) {
                    val n = input.read(buf)
                    if (n <= 0) break
                    total += n
                    if (total > MAX_ARTWORK_BYTES) return null
                    out.write(buf, 0, n)
                }
            }
            val bytes = out.toByteArray()
            val decoded = BitmapFactory.decodeByteArray(bytes, 0, bytes.size) ?: return null
            val maxSide = maxOf(decoded.width, decoded.height)
            if (maxSide > MAX_ARTWORK_DIM) {
                val scale = MAX_ARTWORK_DIM.toFloat() / maxSide.toFloat()
                val w = maxOf(1, (decoded.width * scale).toInt())
                val h = maxOf(1, (decoded.height * scale).toInt())
                val scaled = Bitmap.createScaledBitmap(decoded, w, h, true)
                if (scaled !== decoded) decoded.recycle()
                scaled
            } else {
                decoded
            }
        } catch (error: Exception) {
            Log.w("RuzTune", "Artwork load failed", error)
            null
        } finally {
            conn?.disconnect()
        }
    }

    @Suppress("DEPRECATION")
    private fun control(action: String, icon: Int): Notification.Action {
        val code = when (action) {
            "prev" -> 1
            "pause" -> 2
            "resume" -> 3
            "next" -> 4
            else -> 5
        }
        val intent = Intent(this, MediaPlaybackService::class.java).setAction(action)
        return Notification.Action.Builder(
            icon,
            action,
            PendingIntent.getService(
                this,
                code,
                intent,
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
            )
        ).build()
    }

    override fun onDestroy() {
        current = null
        latest = null
        loadedArtwork = null
        abandonAudioFocus()
        if (noisyRegistered) {
            try {
                unregisterReceiver(becomingNoisyReceiver)
            } catch (_: Exception) {
            }
            noisyRegistered = false
        }
        artworkExecutor.shutdownNow()
        session.isActive = false
        session.release()
        if (wake.isHeld) wake.release()
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }
}
