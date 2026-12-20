package com.anixapp.rs

import android.graphics.Bitmap
import android.net.Uri
import android.os.Message
import android.view.View
import android.view.ViewGroup
import android.webkit.ConsoleMessage
import android.webkit.GeolocationPermissions
import android.webkit.JsPromptResult
import android.webkit.JsResult
import android.webkit.PermissionRequest
import android.webkit.ValueCallback
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.widget.FrameLayout

/**
 * Полный экран элемента для плеера (ADR-017, `docs/PLAYER.md` §5, замеры
 * A1 и A2).
 *
 * Сгенерированный `RustWebChromeClient` в `onShowCustomView` сразу зовёт
 * `onCustomViewHidden()`: Fullscreen API в вебвью формально есть
 * (`document.fullscreenEnabled = true`), а полный экран закрывается тем же
 * кадром. Править его бесполезно — файл генерируется заново при сборке, —
 * а наследоваться нельзя: класс не `open`. Поэтому эта обёртка держит
 * ссылку на поставленный wry клиент и передаёт ему всё, кроме полного
 * экрана: разрешения, диалоги, выбор файла, консоль, заголовок.
 *
 * Ставится после wry (`webView.post` из `onWebViewCreate`): wry ставит свой
 * клиент позже, чем зовёт `onWebViewCreate`.
 */
class PlayerChromeClient(
    private val delegate: WebChromeClient,
    private val host: MainActivity,
) : WebChromeClient() {
    private var fullscreen: View? = null
    private var callback: CustomViewCallback? = null

    /** Открыт ли сейчас полный экран элемента. */
    val showing: Boolean
        get() = fullscreen != null

    override fun onShowCustomView(view: View, callback: CustomViewCallback) {
        if (fullscreen != null) {
            callback.onCustomViewHidden()
            return
        }
        val content = host.findViewById<FrameLayout>(android.R.id.content)
        content.addView(
            view,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT,
            ),
        )
        fullscreen = view
        this.callback = callback
        host.enterImmersive(view)
        Log.info("полный экран элемента: показан")
    }

    override fun onHideCustomView() {
        val view = fullscreen ?: return
        host.findViewById<FrameLayout>(android.R.id.content).removeView(view)
        fullscreen = null
        callback = null
        host.leaveImmersive()
        Log.info("полный экран элемента: скрыт")
    }

    /** «Назад» в полном экране: сначала выйти из него. */
    fun hide(): Boolean {
        val pending = callback ?: return false
        pending.onCustomViewHidden()
        onHideCustomView()
        return true
    }

    // ── всё остальное — как у клиента wry ──

    override fun onPermissionRequest(request: PermissionRequest) =
        delegate.onPermissionRequest(request)

    override fun onJsAlert(view: WebView, url: String, message: String, result: JsResult) =
        delegate.onJsAlert(view, url, message, result)

    override fun onJsConfirm(view: WebView, url: String, message: String, result: JsResult) =
        delegate.onJsConfirm(view, url, message, result)

    override fun onJsPrompt(
        view: WebView,
        url: String,
        message: String,
        defaultValue: String?,
        result: JsPromptResult,
    ) = delegate.onJsPrompt(view, url, message, defaultValue, result)

    override fun onGeolocationPermissionsShowPrompt(
        origin: String,
        callback: GeolocationPermissions.Callback,
    ) = delegate.onGeolocationPermissionsShowPrompt(origin, callback)

    override fun onShowFileChooser(
        webView: WebView,
        filePathCallback: ValueCallback<Array<Uri>>,
        fileChooserParams: FileChooserParams,
    ) = delegate.onShowFileChooser(webView, filePathCallback, fileChooserParams)

    override fun onConsoleMessage(consoleMessage: ConsoleMessage) =
        delegate.onConsoleMessage(consoleMessage)

    override fun onReceivedTitle(view: WebView, title: String?) =
        delegate.onReceivedTitle(view, title)

    override fun onProgressChanged(view: WebView, newProgress: Int) =
        delegate.onProgressChanged(view, newProgress)

    override fun onReceivedIcon(view: WebView, icon: Bitmap?) =
        delegate.onReceivedIcon(view, icon)

    override fun onCreateWindow(
        view: WebView,
        isDialog: Boolean,
        isUserGesture: Boolean,
        resultMsg: Message,
    ) = delegate.onCreateWindow(view, isDialog, isUserGesture, resultMsg)

    override fun onCloseWindow(window: WebView) = delegate.onCloseWindow(window)

    override fun getDefaultVideoPoster(): Bitmap? = delegate.defaultVideoPoster
}

/** Лог хозяина — в logcat с тем же тегом, что и строки фронта. */
object Log {
    fun info(message: String) {
        android.util.Log.i("anixapp", "[host] $message")
    }
}
