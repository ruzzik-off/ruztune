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
import java.util.Collections
import java.util.LinkedHashMap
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
    private var wakeIndefinite = false
    private var pauseReleaseRunnable: Runnable? = null
    private var lastPlaybackState: PlaybackState? = null
    private val artworkExecutor = Executors.newSingleThreadExecutor()
    private val mainHandler = Handler(Looper.getMainLooper())
    private var previous: JSONObject? = null
    private var currentCoverUrl: String = ""
    private var loadedCoverUrl: String = ""
    private var loadedArtwork: Bitmap? = null
    private val artworkLoadingUrls = Collections.synchronizedSet(HashSet<String>())
    private val artworkCache = object : LinkedHashMap<String, Bitmap>(20, 0.75f, true) {
        override fun removeEldestEntry(eldest: MutableMap.MutableEntry<String, Bitmap>?): Boolean {
            return size > 16
        }
    }
    private var noisyRegistered = false
    private val becomingNoisyReceiver = object : BroadcastReceiver() {
        override fun onReceive(context: Context?, intent: Intent?) {
            if (intent?.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                send("pause")
            }
        }
    }

    private external fun playerCommand(message: String)

    // Note: Do NOT request Android AudioFocus here! Chromium WebView owns AudioFocus
    // for HTML <audio> playback; requesting AudioFocus from MediaPlaybackService revokes
    // focus from WebView (AUDIOFOCUS_LOSS) ~1ms after play starts and immediately pauses audio.

    private fun handleMediaKeyIntent(intent: Intent?): Boolean {
        if (intent == null) return false
        val event: KeyEvent? = if (Build.VERSION.SDK_INT >= 33) {
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT, KeyEvent::class.java)
        } else {
            @Suppress("DEPRECATION")
            intent.getParcelableExtra(Intent.EXTRA_KEY_EVENT)
        }
        if (event == null) return false
        val handledKey = when (event.keyCode) {
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
            KeyEvent.KEYCODE_HEADSETHOOK,
            KeyEvent.KEYCODE_MEDIA_PLAY,
            KeyEvent.KEYCODE_MEDIA_PAUSE,
            KeyEvent.KEYCODE_MEDIA_STOP,
            KeyEvent.KEYCODE_MEDIA_NEXT,
            KeyEvent.KEYCODE_MEDIA_PREVIOUS -> true
            else -> false
        }
        if (!handledKey) return false
        if (event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0) return true
        return when (event.keyCode) {
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
            KeyEvent.KEYCODE_HEADSETHOOK -> {
                // Use real WebView audio state toggle so earbud taps reliably pause AND resume.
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
            pauseReleaseRunnable?.let { mainHandler.removeCallbacks(it) }
            pauseReleaseRunnable = null
            if (!session.isActive) session.isActive = true
            // Hold a wake lock so locked-screen headphone unpause never stalls before WebView runs JS.
            if (!wakeIndefinite) {
                try {
                    wake.acquire(10_000L)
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
        if (Build.VERSION.SDK_INT >= 26) {
            requireNotNull(getSystemService(NotificationManager::class.java)).createNotificationChannel(
                NotificationChannel(CHANNEL, "RuzTune", NotificationManager.IMPORTANCE_LOW)
            )
        }
        wake = requireNotNull(getSystemService(PowerManager::class.java))
            .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "RuzTune:Playback")
        wake.setReferenceCounted(false)

        session = MediaSession(this, "RuzTune")
        session.setPlaybackToLocal(
            AudioAttributes.Builder()
                .setUsage(AudioAttributes.USAGE_MEDIA)
                .setContentType(AudioAttributes.CONTENT_TYPE_MUSIC)
                .build()
        )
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
            if (!wakeIndefinite) {
                try {
                    wake.acquire(10_000L)
                } catch (_: Throwable) {
                }
            }
            handleMediaKeyIntent(intent)
            return if (state != null) START_STICKY else START_NOT_STICKY
        }
        if (state == null) {
            stopSelf()
            return START_NOT_STICKY
        }
        if (previous == null) update(state)
        when (val action = intent?.action) {
            "prev", "resume", "pause", "next", "play" -> send(action)
        }
        return START_STICKY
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

        val pbState = PlaybackState.Builder()
            .setActions(if (seekable) actions or PlaybackState.ACTION_SEEK_TO else actions)
            .setState(
                if (playing) PlaybackState.STATE_PLAYING else PlaybackState.STATE_PAUSED,
                (state.optDouble("position", 0.0) * 1000).toLong(),
                if (playing) 1f else 0f
            ).build()
        lastPlaybackState = pbState
        session.setPlaybackState(pbState)

        val coverUrl = state.optString("cover", "").trim()
        val needsCoverRetry = coverUrl.isNotEmpty() &&
            loadedCoverUrl != coverUrl &&
            !artworkLoadingUrls.contains(coverUrl)

        val old = previous
        previous = state
        if (!needsCoverRetry && old != null && listOf("title", "artist", "album", "cover", "playing", "duration", "radio")
                .all { old.opt(it) == state.opt(it) }) return

        if (coverUrl != currentCoverUrl) {
            currentCoverUrl = coverUrl
            if (coverUrl.isEmpty()) {
                loadedCoverUrl = ""
                loadedArtwork = null
            } else {
                val cached = synchronized(artworkCache) { artworkCache[coverUrl] }
                if (cached != null && !cached.isRecycled) {
                    loadedCoverUrl = coverUrl
                    loadedArtwork = cached
                } else if (coverUrl != loadedCoverUrl) {
                    loadedCoverUrl = ""
                    loadedArtwork = null
                    fetchArtworkAsync(coverUrl)
                }
            }
        } else if (needsCoverRetry) {
            val cached = synchronized(artworkCache) { artworkCache[coverUrl] }
            if (cached != null && !cached.isRecycled) {
                loadedCoverUrl = coverUrl
                loadedArtwork = cached
            } else {
                fetchArtworkAsync(coverUrl)
            }
        }

        val art = if (coverUrl.isNotEmpty() && loadedCoverUrl == coverUrl) loadedArtwork else null
        publishMetadataAndNotification(state, art, forceRefresh = false)

        if (playing) {
            pauseReleaseRunnable?.let { mainHandler.removeCallbacks(it) }
            pauseReleaseRunnable = null
            if (!wakeIndefinite) {
                wake.acquire()
                wakeIndefinite = true
            }
        } else if (wakeIndefinite || pauseReleaseRunnable == null) {
            // Keep a 45-second post-pause grace WakeLock so brief screen-off earbud pauses
            // resume immediately without waiting for Android Doze wakeup.
            wakeIndefinite = false
            pauseReleaseRunnable?.let { mainHandler.removeCallbacks(it) }
            try {
                wake.acquire(45_000L)
            } catch (_: Throwable) {
            }
            val releaseTask = Runnable {
                pauseReleaseRunnable = null
                if (!wakeIndefinite && wake.isHeld) {
                    try {
                        wake.release()
                    } catch (_: Throwable) {
                    }
                }
            }
            pauseReleaseRunnable = releaseTask
            mainHandler.postDelayed(releaseTask, 45_000L)
        }
    }

    private fun publishMetadataAndNotification(
        state: JSONObject,
        artwork: Bitmap?,
        forceRefresh: Boolean = false
    ) {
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
        if (artwork != null && !artwork.isRecycled) {
            metaBuilder
                .putBitmap(MediaMetadata.METADATA_KEY_ALBUM_ART, artwork)
                .putBitmap(MediaMetadata.METADATA_KEY_ART, artwork)
                .putBitmap(MediaMetadata.METADATA_KEY_DISPLAY_ICON, artwork)
        }
        session.setMetadata(metaBuilder.build())
        if (forceRefresh) {
            lastPlaybackState?.let { session.setPlaybackState(it) }
        }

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
        if (artwork != null && !artwork.isRecycled) {
            builder.setLargeIcon(artwork)
        }
        val notification = builder.build()
        if (Build.VERSION.SDK_INT >= 29) {
            startForeground(ID, notification, ServiceInfo.FOREGROUND_SERVICE_TYPE_MEDIA_PLAYBACK)
        } else {
            startForeground(ID, notification)
        }
        if (forceRefresh) {
            try {
                getSystemService(NotificationManager::class.java)?.notify(ID, notification)
            } catch (_: Throwable) {
            }
        }
    }

    private fun fetchArtworkAsync(urlStr: String) {
        if (!urlStr.startsWith("http://127.0.0.1:")) return
        if (!artworkLoadingUrls.add(urlStr)) return
        if (!wakeIndefinite) {
            try {
                wake.acquire(8_000L)
            } catch (_: Throwable) {
            }
        }
        artworkExecutor.execute {
            try {
                var bmp: Bitmap? = null
                val delays = longArrayOf(0L, 450L, 1100L)
                for (delayMs in delays) {
                    if (current !== this || currentCoverUrl != urlStr) return@execute
                    if (delayMs > 0L) {
                        try {
                            Thread.sleep(delayMs)
                        } catch (_: InterruptedException) {
                            return@execute
                        }
                    }
                    bmp = downloadBitmap(urlStr)
                    if (bmp != null) break
                }
                val loaded = bmp ?: return@execute
                synchronized(artworkCache) {
                    artworkCache[urlStr] = loaded
                }
                mainHandler.post {
                    if (current !== this || currentCoverUrl != urlStr) return@post
                    loadedCoverUrl = urlStr
                    loadedArtwork = loaded
                    latest?.let { publishMetadataAndNotification(it, loaded, forceRefresh = true) }
                }
            } finally {
                artworkLoadingUrls.remove(urlStr)
            }
        }
    }

    private fun downloadBitmap(urlStr: String): Bitmap? {
        var conn: HttpURLConnection? = null
        return try {
            conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
                connectTimeout = 6000
                readTimeout = 8000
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
        pauseReleaseRunnable?.let { mainHandler.removeCallbacks(it) }
        pauseReleaseRunnable = null
        artworkLoadingUrls.clear()
        synchronized(artworkCache) { artworkCache.clear() }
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
        wakeIndefinite = false
        if (wake.isHeld) wake.release()
        stopForeground(STOP_FOREGROUND_REMOVE)
        super.onDestroy()
    }
}
