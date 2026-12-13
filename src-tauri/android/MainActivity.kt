package app.ruztune.player

import android.app.Dialog
import android.graphics.Bitmap
import android.net.Uri
import android.view.ViewGroup
import android.webkit.WebResourceRequest
import android.webkit.WebView
import android.webkit.WebViewClient
import org.json.JSONObject

class MainActivity : TauriActivity() {
    companion object {
        @Volatile
        private var activeWebView: WebView? = null

        fun dispatchCommand(json: String): Boolean {
            val wv = activeWebView ?: return false
            wv.post {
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

    override fun onWebViewCreate(webView: WebView) {
        super.onWebViewCreate(webView)
        player = webView
        activeWebView = webView
        webView.settings.apply {
            mediaPlaybackRequiresUserGesture = false
            domStorageEnabled = true
        }
    }

    override fun onPause() {
        super.onPause()
        // Wry pauses the WebView. Keep the player and command listener running
        // even between tracks and while waiting for lock-screen resume.
        player?.onResume()
        player?.resumeTimers()
    }

    override fun onStop() {
        super.onStop()
        player?.onResume()
        player?.resumeTimers()
    }

    override fun onDestroy() {
        login?.dismiss()
        if (activeWebView === player) activeWebView = null
        player = null
        stopService(android.content.Intent(this, MediaPlaybackService::class.java))
        super.onDestroy()
    }

    // Called through Wry's JNI handle on the activity thread.
    fun onPlayerMessage(message: String) {
        if (isFinishing || isDestroyed) return
        if (message == "vk-login") openLogin() else MediaPlaybackService.sync(this, JSONObject(message))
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
        browser.loadUrl("https://oauth.vk.com/authorize?client_id=6463690&display=page&redirect_uri=https://oauth.vk.com/blank.html&scope=audio,offline&response_type=token&v=5.131")
    }
}
