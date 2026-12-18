package app.ruztune.player

import android.app.Dialog
import android.content.ContentValues
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.Environment
import android.os.Handler
import android.os.Looper
import android.provider.MediaStore
import android.util.Log
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowManager
import android.webkit.CookieManager
import android.webkit.URLUtil
import android.webkit.WebResourceRequest
import android.webkit.WebStorage
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.core.view.ViewCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import org.json.JSONObject
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.util.concurrent.Executors

class MainActivity : TauriActivity() {
    companion object {
        @Volatile
        private var activeWebView: WebView? = null
        private val mainLooperHandler = Handler(Looper.getMainLooper())

        fun dispatchCommand(json: String): Boolean {
            val wv = activeWebView ?: return false
            mainLooperHandler.post {
                try {
                    wv.onResume()
                    wv.resumeTimers()
                    wv.evaluateJavascript(
                        "window.dispatchEvent(new CustomEvent('ruztune-media-cmd',{detail:$json}));",
                        null
                    )
                } catch (_: Throwable) {
                }
            }
            return true
        }
    }

    private var player: WebView? = null
    private var login: Dialog? = null
    private val mainHandler = Handler(Looper.getMainLooper())
    private val downloadExecutor = Executors.newSingleThreadExecutor()
    private var safeTopCss = 0f
    private var safeBottomCss = 0f
    private var safeLeftCss = 0f
    private var safeRightCss = 0f
    private var currentTheme = "dark"

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        applySystemBars(currentTheme)
        ViewCompat.setOnApplyWindowInsetsListener(window.decorView) { _, insets ->
            val bars = insets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout()
            )
            val density = resources.displayMetrics.density.coerceAtLeast(1f)
            safeTopCss = bars.top / density
            safeBottomCss = bars.bottom / density
            safeLeftCss = bars.left / density
            safeRightCss = bars.right / density
            injectSafeAreaInsets()
            insets
        }
        ViewCompat.requestApplyInsets(window.decorView)
    }

    private fun applySystemBars(theme: String) {
        currentTheme = theme
        val isLight = theme == "light"
        val bgHex = when (theme) {
            "light" -> "#EDF0F5"
            "amoled" -> "#000000"
            else -> "#0A0B0D"
        }
        val bgColor = Color.parseColor(bgHex)
        try {
            window.decorView.setBackgroundColor(bgColor)
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
                window.attributes = window.attributes.apply {
                    layoutInDisplayCutoutMode =
                        WindowManager.LayoutParams.LAYOUT_IN_DISPLAY_CUTOUT_MODE_SHORT_EDGES
                }
            }
            @Suppress("DEPRECATION")
            window.statusBarColor = Color.TRANSPARENT
            @Suppress("DEPRECATION")
            window.navigationBarColor = Color.TRANSPARENT
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                window.isStatusBarContrastEnforced = false
                window.isNavigationBarContrastEnforced = false
            }
            WindowCompat.setDecorFitsSystemWindows(window, false)
            val controller = WindowCompat.getInsetsController(window, window.decorView)
            controller.isAppearanceLightStatusBars = isLight
            controller.isAppearanceLightNavigationBars = isLight
            player?.setBackgroundColor(bgColor)
        } catch (error: Throwable) {
            Log.w("RuzTune", "System bar styling failed", error)
        }
    }

    private fun injectSafeAreaInsets() {
        val wv = player ?: return
        val js = String.format(
            java.util.Locale.US,
            "(function(){var r=document.documentElement.style;" +
                "r.setProperty('--safe-top','%.1fpx');" +
                "r.setProperty('--safe-bottom','%.1fpx');" +
                "r.setProperty('--safe-left','%.1fpx');" +
                "r.setProperty('--safe-right','%.1fpx');})();",
            safeTopCss, safeBottomCss, safeLeftCss, safeRightCss
        )
        wv.post {
            try {
                wv.evaluateJavascript(js, null)
            } catch (_: Throwable) {
            }
        }
    }

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        player = webView
        activeWebView = webView
        webView.setBackgroundColor(Color.parseColor("#0A0B0D"))
        webView.overScrollMode = View.OVER_SCROLL_NEVER
        webView.settings.apply {
            mediaPlaybackRequiresUserGesture = false
            domStorageEnabled = true
            setSupportZoom(false)
            builtInZoomControls = false
            displayZoomControls = false
            textZoom = 100
        }
        webView.setDownloadListener { url, _, contentDisposition, mimeType, _ ->
            if (!url.isNullOrBlank() && url.startsWith("http://127.0.0.1:")) {
                val guessed = URLUtil.guessFileName(url, contentDisposition, mimeType)
                handleNativeDownload(url, guessed)
            }
        }
        // Re-inject exact status bar & cutout insets once initial DOM paints
        ViewCompat.requestApplyInsets(window.decorView)
        mainHandler.postDelayed({ injectSafeAreaInsets() }, 220)
        mainHandler.postDelayed({ injectSafeAreaInsets() }, 900)
    }

    override fun onResume() {
        super.onResume()
        applySystemBars(currentTheme)
        ViewCompat.requestApplyInsets(window.decorView)
        mainHandler.postDelayed({ injectSafeAreaInsets() }, 120)
    }

    override fun onPause() {
        super.onPause()
        // Wry pauses the WebView. Keep the player and command listener running
        // even between tracks and while waiting for lock-screen / headphone resume.
        player?.onResume()
        player?.resumeTimers()
    }

    override fun onStop() {
        super.onStop()
        player?.onResume()
        player?.resumeTimers()
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        val cmd = when (event.keyCode) {
            KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE,
            KeyEvent.KEYCODE_HEADSETHOOK -> "play"
            KeyEvent.KEYCODE_MEDIA_PLAY -> "resume"
            KeyEvent.KEYCODE_MEDIA_PAUSE,
            KeyEvent.KEYCODE_MEDIA_STOP -> "pause"
            KeyEvent.KEYCODE_MEDIA_NEXT -> "next"
            KeyEvent.KEYCODE_MEDIA_PREVIOUS -> "prev"
            else -> null
        }
        if (cmd != null) {
            if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                val payload = JSONObject().put("cmd", cmd).toString()
                dispatchCommand(payload)
            }
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    override fun onDestroy() {
        login?.dismiss()
        if (activeWebView === player) activeWebView = null
        player = null
        downloadExecutor.shutdownNow()
        stopService(android.content.Intent(this, MediaPlaybackService::class.java))
        super.onDestroy()
    }

    // Called through Wry's JNI handle on the activity thread.
    fun onPlayerMessage(message: String) {
        if (isFinishing || isDestroyed) return
        when (message) {
            "vk-login" -> {
                openLogin()
                return
            }
            "vk-logout" -> {
                clearVkSession()
                return
            }
        }
        try {
            val obj = JSONObject(message)
            when (obj.optString("type", "")) {
                "download" -> {
                    val url = obj.optString("url", "")
                    val filename = obj.optString("filename", "RuzTune_Track.mp3")
                    if (url.isNotBlank()) handleNativeDownload(url, filename)
                }
                "theme" -> {
                    val theme = obj.optString("theme", "dark")
                    applySystemBars(theme)
                    injectSafeAreaInsets()
                }
                "open-url" -> {
                    val url = obj.optString("url", "")
                    openExternalVkUrl(url)
                }
                "provider-login" -> {
                    val provider = obj.optString("provider", "")
                    val url = obj.optString("url", "")
                    if (provider.isNotBlank() && url.isNotBlank()) {
                        openProviderLogin(provider, url)
                    }
                }
                "provider-logout" -> {
                    clearVkSession()
                }
                else -> MediaPlaybackService.sync(this, obj)
            }
        } catch (error: Throwable) {
            Log.w("RuzTune", "Malformed player message", error)
        }
    }

    private fun openExternalVkUrl(urlStr: String) {
        try {
            val uri = Uri.parse(urlStr)
            val host = uri.host?.lowercase() ?: return
            if (uri.scheme != "https") return
            if (host !in setOf(
                    "qr.vk.ru", "id.vk.ru", "vk.ru",
                    "qr.vk.com", "id.vk.com", "vk.com",
                    "ya.ru", "oauth.yandex.ru", "passport.yandex.ru", "id.yandex.ru", "music.yandex.ru",
                    "accounts.spotify.com",
                    "soundcloud.com", "secure.soundcloud.com",
                    "ruzzik-off.github.io", "github.com"
                )
            ) return
            val intent = Intent(Intent.ACTION_VIEW, uri).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            startActivity(intent)
        } catch (error: Throwable) {
            Log.w("RuzTune", "Failed to open external auth URL", error)
        }
    }

    private fun clearVkSession() {
        try {
            val cm = CookieManager.getInstance()
            cm.removeAllCookies(null)
            cm.flush()
            WebStorage.getInstance().deleteAllData()
        } catch (error: Throwable) {
            Log.w("RuzTune", "Failed to clear VK cookies", error)
        }
    }

    private fun sanitizeFilename(raw: String): String {
        val cleaned = raw.replace(Regex("[/\\\\:*?\"<>|\\r\\n\\u0000]"), "_").trim(' ', '.')
        return when {
            cleaned.isEmpty() -> "RuzTune_Track.mp3"
            cleaned.lowercase().endsWith(".mp3") -> cleaned
            else -> "$cleaned.mp3"
        }
    }

    private fun dispatchDownloadEvent(ok: Boolean, filename: String, location: String = "", error: String = "") {
        val wv = player ?: return
        val detail = JSONObject()
            .put("ok", ok)
            .put("filename", filename)
            .put("location", location)
            .put("error", error)
        mainHandler.post {
            try {
                wv.evaluateJavascript(
                    "window.dispatchEvent(new CustomEvent('ruztune-download-done',{detail:$detail}));",
                    null
                )
            } catch (_: Throwable) {
            }
        }
    }

    private fun handleNativeDownload(urlStr: String, rawFilename: String) {
        if (!urlStr.startsWith("http://127.0.0.1:")) {
            dispatchDownloadEvent(false, rawFilename, error = "Некорректный адрес загрузки")
            return
        }
        val cleanName = sanitizeFilename(rawFilename)
        downloadExecutor.execute {
            var conn: HttpURLConnection? = null
            try {
                conn = (URL(urlStr).openConnection() as HttpURLConnection).apply {
                    connectTimeout = 12000
                    readTimeout = 45000
                    instanceFollowRedirects = false
                }
                val code = conn.responseCode
                if (code !in 200..299) {
                    throw IllegalStateException("HTTP $code")
                }
                if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
                    val values = ContentValues().apply {
                        put(MediaStore.Downloads.DISPLAY_NAME, cleanName)
                        put(MediaStore.Downloads.MIME_TYPE, "audio/mpeg")
                        put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/RuzTune")
                        put(MediaStore.Downloads.IS_PENDING, 1)
                    }
                    val resolver = contentResolver
                    val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                        ?: throw IllegalStateException("Нет доступа к папке Загрузки")
                    try {
                        val out = resolver.openOutputStream(uri)
                            ?: throw IllegalStateException("Не удалось записать файл")
                        out.use { output ->
                            conn.inputStream.use { input -> input.copyTo(output, 16384) }
                        }
                        val done = ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }
                        resolver.update(uri, done, null, null)
                    } catch (err: Throwable) {
                        resolver.delete(uri, null, null)
                        throw err
                    }
                    dispatchDownloadEvent(true, cleanName, location = "Загрузки/RuzTune")
                } else {
                    val dir = getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS) ?: filesDir
                    val targetDir = File(dir, "RuzTune").apply { mkdirs() }
                    var target = File(targetDir, cleanName)
                    if (target.exists()) {
                        target = File(targetDir, "${System.currentTimeMillis()}_$cleanName")
                    }
                    FileOutputStream(target).use { output ->
                        conn.inputStream.use { input -> input.copyTo(output, 16384) }
                    }
                    dispatchDownloadEvent(true, target.name, location = "Загрузки/RuzTune")
                }
            } catch (error: Throwable) {
                Log.w("RuzTune", "Download failed", error)
                dispatchDownloadEvent(false, cleanName, error = error.message ?: "Ошибка скачивания")
            } finally {
                conn?.disconnect()
            }
        }
    }

    private fun openLogin() {
        if (login != null) return
        val main = player ?: return
        val origin = Uri.parse(main.url ?: return)
        if (origin.scheme != "http" || origin.host != "127.0.0.1") return
        val dialog = Dialog(this, android.R.style.Theme_Material_Light_NoActionBar)
        login = dialog
        val browser = WebView(this)
        browser.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
        }
        browser.webViewClient = object : WebViewClient() {
            private fun intercept(uri: Uri): Boolean {
                if (uri.scheme != "https") return true
                if (uri.encodedAuthority != "oauth.vk.com" || uri.encodedPath != "/blank.html") return false
                if (login !== dialog) return true
                val token = Uri.Builder().scheme("https").authority("oauth.vk.com")
                    .encodedQuery(uri.encodedFragment).build().getQueryParameter("access_token")
                dialog.dismiss()
                if (!token.isNullOrBlank()) {
                    val detail = JSONObject().put("token", token)
                    main.evaluateJavascript(
                        "if(location.origin === 'http://127.0.0.1:${origin.port}') " +
                            "window.dispatchEvent(new CustomEvent('ruztune-vk-token',{detail:$detail}));",
                        null
                    )
                }
                return true
            }

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
                request.isForMainFrame && intercept(request.url)

            override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
                if (intercept(Uri.parse(url))) view.stopLoading()
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
                intercept(Uri.parse(url))
            }
        }
        dialog.setContentView(browser)
        dialog.setOnDismissListener {
            login = null
            (browser.parent as? ViewGroup)?.removeView(browser)
            browser.destroy()
        }
        dialog.show()
        browser.loadUrl("https://oauth.vk.com/authorize?client_id=6463690&display=page&redirect_uri=https://oauth.vk.com/blank.html&scope=audio,offline&response_type=token&revoke=1&v=5.131")
    }

    private fun extractCookie(cookieStr: String?, name: String): String? {
        if (cookieStr.isNullOrBlank()) return null
        for (part in cookieStr.split(";")) {
            val idx = part.indexOf('=')
            if (idx > 0) {
                val k = part.substring(0, idx).trim()
                if (k == name) {
                    val v = part.substring(idx + 1).trim()
                    if (v.isNotEmpty()) return v
                }
            }
        }
        return null
    }

    private fun openProviderLogin(provider: String, urlStr: String) {
        if (provider == "spotify") {
            openExternalVkUrl(urlStr)
            return
        }
        if (login != null) return
        val main = player ?: return
        val origin = Uri.parse(main.url ?: return)
        if (origin.scheme != "http" || origin.host != "127.0.0.1") return

        val dialog = Dialog(this, android.R.style.Theme_Material_Light_NoActionBar)
        login = dialog
        val browser = WebView(this)
        browser.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            allowFileAccess = false
            allowContentAccess = false
        }
        val cm = CookieManager.getInstance()
        cm.setAcceptCookie(true)
        cm.setAcceptThirdPartyCookies(browser, true)
        if (provider == "soundcloud") {
            cm.removeAllCookies(null)
            cm.flush()
        }

        var finished = false
        fun deliverToken(token: String) {
            if (finished || login !== dialog) return
            finished = true
            dialog.dismiss()
            val detail = JSONObject()
                .put("provider", provider)
                .put("token", token)
            main.evaluateJavascript(
                "if(location.origin === 'http://127.0.0.1:${origin.port}') " +
                    "window.dispatchEvent(new CustomEvent('ruztune-provider-auth',{detail:$detail}));",
                null
            )
        }

        fun checkSoundCloudCookie(): Boolean {
            if (provider != "soundcloud" || finished) return false
            val tok = extractCookie(cm.getCookie("https://soundcloud.com"), "oauth_token")
                ?: extractCookie(cm.getCookie("https://m.soundcloud.com"), "oauth_token")
            if (!tok.isNullOrBlank()) {
                deliverToken(tok)
                return true
            }
            return false
        }

        val pollTask = object : Runnable {
            override fun run() {
                if (finished || login !== dialog) return
                if (!checkSoundCloudCookie()) {
                    mainHandler.postDelayed(this, 650)
                }
            }
        }

        browser.webViewClient = object : WebViewClient() {
            private fun intercept(uri: Uri): Boolean {
                if (uri.scheme != "https") return true
                if (provider == "yandex") {
                    val host = uri.host?.lowercase() ?: ""
                    if (host in setOf("music.yandex.ru", "oauth.yandex.ru", "music.yandex.com", "oauth.yandex.com")) {
                        val frag = uri.encodedFragment
                        if (!frag.isNullOrBlank() && frag.contains("access_token=")) {
                            val token = Uri.Builder().scheme("https").authority(host)
                                .encodedQuery(frag).build().getQueryParameter("access_token")
                            if (!token.isNullOrBlank()) {
                                deliverToken(token)
                                return true
                            }
                        }
                    }
                } else if (provider == "soundcloud") {
                    if (checkSoundCloudCookie()) return true
                }
                return false
            }

            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest) =
                request.isForMainFrame && intercept(request.url)

            override fun onPageStarted(view: WebView, url: String, favicon: Bitmap?) {
                if (intercept(Uri.parse(url))) view.stopLoading()
            }

            override fun onPageFinished(view: WebView, url: String) {
                if (provider == "soundcloud") checkSoundCloudCookie()
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String, isReload: Boolean) {
                intercept(Uri.parse(url))
            }
        }
        dialog.setContentView(browser)
        dialog.setOnDismissListener {
            finished = true
            mainHandler.removeCallbacks(pollTask)
            login = null
            (browser.parent as? ViewGroup)?.removeView(browser)
            browser.destroy()
        }
        dialog.show()
        browser.loadUrl(urlStr)
        if (provider == "soundcloud") {
            mainHandler.postDelayed(pollTask, 1200)
        }
    }
}
