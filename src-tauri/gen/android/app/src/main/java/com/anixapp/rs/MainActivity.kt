package com.anixapp.rs

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.app.PictureInPictureParams
import android.content.pm.ActivityInfo
import android.content.pm.PackageManager
import android.media.AudioManager
import android.content.res.Configuration
import android.os.Build
import android.os.Bundle
import android.util.Rational
import android.view.KeyEvent
import android.view.OrientationEventListener
import android.view.View
import android.webkit.JavascriptInterface
import android.webkit.WebView
import androidx.activity.OnBackPressedCallback
import androidx.activity.enableEdgeToEdge
import androidx.core.content.ContextCompat
import androidx.core.view.ViewCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.Lifecycle
import androidx.webkit.WebViewCompat
import androidx.webkit.WebViewFeature
import java.util.Locale

/**
 * Хозяин вебвью: безопасные области и цвет значков системных полос.
 *
 * Начиная с Android 15 окно всегда во весь экран (edge-to-edge), и строка
 * состояния с полосой жеста лежат поверх содержимого. Веб знает про это
 * через `env(safe-area-inset-*)`, но в Android WebView эти значения
 * появились только в M136 (и то лишь у полноэкранных вебвью), а до того
 * отдавались нулями или мимо. Поэтому отступы считает система, а сюда
 * приходят готовыми: мы кладём их в CSS-переменные `--safe-*`, которыми
 * фронт и пользуется. Разметка о хозяине при этом ничего не знает — она
 * лишь читает переменные и, как и раньше, выставляет `data-theme`.
 *
 * Второе: тема приложения своя, а не системная, поэтому значки строки
 * состояния приходится переключать вслед за ней — иначе тёмные значки
 * лягут на тёмную шапку и пропадут.
 */
class MainActivity : TauriActivity() {
    /** Последние отступы в css-пикселях. Забираются при старте документа. */
    @Volatile
    private var safeInsets = ZERO

    private var webView: WebView? = null

    /** Обёртка полного экрана элемента — ставится после клиента wry. */
    private var chrome: PlayerChromeClient? = null

    /** Медиасессия плеера (№35) — создаётся по первому заказу ядра. */
    val session: PlayerSession by lazy { PlayerSession(this) { webView } }
    private var sessionCreated = false

    /**
     * Наушники выдернули — пауза (№41). Вебвью сам этого не делает: звук
     * просто переезжает в динамик.
     */
    private val noisy = object : BroadcastReceiver() {
        override fun onReceive(context: Context, intent: Intent) {
            if (intent.action == AudioManager.ACTION_AUDIO_BECOMING_NOISY) {
                Log.info("наушники отключены — пауза")
                webView?.evaluateJavascript(
                    "document.dispatchEvent(new CustomEvent('anix:player', { detail: { pause: true } }))",
                    null,
                )
            }
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        enableEdgeToEdge()
        super.onCreate(savedInstanceState)
        ContextCompat.registerReceiver(
            this,
            noisy,
            IntentFilter(AudioManager.ACTION_AUDIO_BECOMING_NOISY),
            ContextCompat.RECEIVER_NOT_EXPORTED,
        )
    }

    override fun onDestroy() {
        unregisterReceiver(noisy)
        if (sessionCreated) session.destroy()
        super.onDestroy()
    }

    /** Состояние плеера для медиасессии и автовхода в PiP. */
    fun media(title: String, artist: String, playing: Boolean, position: Double, duration: Double, rate: Double) {
        sessionCreated = true
        session.update(title, artist, playing, position, duration, rate)
        // Домой во время игры — сразу в PiP (API 31+), на паузе — нет.
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
            packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)
        ) {
            setPictureInPictureParams(
                PictureInPictureParams.Builder().setAutoEnterEnabled(playing).build(),
            )
        }
    }

    fun releaseMedia() {
        if (sessionCreated) session.release()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S &&
            packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)
        ) {
            setPictureInPictureParams(
                PictureInPictureParams.Builder().setAutoEnterEnabled(false).build(),
            )
        }
    }

    override fun onWebViewCreate(webView: WebView) {
        this.webView = webView
        webView.addJavascriptInterface(Host(), "__anixHost")
        installChromeClient(webView)
        installSystemBack(webView)
        // Сценарий обязан выполниться на каждом документе и до разметки:
        // иначе первый кадр рисуется без отступов и шапка прыгает.
        if (WebViewFeature.isFeatureSupported(WebViewFeature.DOCUMENT_START_SCRIPT)) {
            WebViewCompat.addDocumentStartJavaScript(webView, BOOTSTRAP, setOf("*"))
        }

        ViewCompat.setOnApplyWindowInsetsListener(webView) { view, windowInsets ->
            val bars = windowInsets.getInsets(
                WindowInsetsCompat.Type.systemBars() or WindowInsetsCompat.Type.displayCutout(),
            )
            val density = view.resources.displayMetrics.density
            fun css(px: Int) = String.format(Locale.US, "%.2f", px / density)
            safeInsets = """{"top":${css(bars.top)},"right":${css(bars.right)},""" +
                """"bottom":${css(bars.bottom)},"left":${css(bars.left)}}"""
            // Поворот, шторка, клавиатура: пересчитанные отступы надо
            // донести до уже открытого документа.
            webView.evaluateJavascript("window.__anixInsets && window.__anixInsets()", null)
            // Не `CONSUMED`: тогда вебвью перестанет получать обновления
            // и останется с отступами первого кадра.
            windowInsets
        }
    }

    /**
     * Своя обёртка над клиентом wry — ради полного экрана элемента.
     *
     * wry ставит `RustWebChromeClient` после `onWebViewCreate`, поэтому
     * обёртка ставится следующим кадром и проверяет, что клиент на месте.
     * Геттер `webChromeClient` есть с API 26 — отсюда `minSdk = 26`.
     */
    private fun installChromeClient(webView: WebView) {
        webView.post {
            val current = webView.webChromeClient
            when {
                current == null -> Log.info("клиента wry нет — полный экран элемента не включён")
                current is PlayerChromeClient -> chrome = current
                else -> {
                    val wrapper = PlayerChromeClient(current, this)
                    webView.webChromeClient = wrapper
                    chrome = wrapper
                    Log.info("клиент полного экрана поставлен поверх ${current.javaClass.simpleName}")
                }
            }
        }
    }

    /**
     * Иммерсивный режим: системные полосы спрятаны (появляются свайпом),
     * ориентация — по датчику в альбомной. `fullscreen` — полноэкранный
     * View вебвью, если это полный экран элемента: отступы выреза слушает и
     * он. Страница узнаёт об этом по `data-immersive` на `<html>`.
     */
    fun enterImmersive(fullscreen: View?) {
        immersive = true
        upright?.disable()
        upright = null
        WindowCompat.getInsetsController(window, window.decorView).apply {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            hide(WindowInsetsCompat.Type.systemBars())
        }
        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
        fullscreen?.let { view ->
            ViewCompat.setOnApplyWindowInsetsListener(view) { _, insets -> insets }
        }
        webView?.evaluateJavascript(
            "document.documentElement.setAttribute('data-immersive', '')",
            null,
        )
    }

    /** Сейчас иммерсивный режим (полный экран плеера). */
    private var immersive = false

    /**
     * Блокировка 🔒 плеера (№31): ориентация закреплена как есть. Снятие
     * возвращает ту, что нужна режиму: в полном экране — альбомную по
     * датчику, иначе — системную.
     */
    fun lockOrientation(on: Boolean) {
        upright?.disable()
        upright = null
        requestedOrientation = when {
            on -> ActivityInfo.SCREEN_ORIENTATION_LOCKED
            immersive -> ActivityInfo.SCREEN_ORIENTATION_SENSOR_LANDSCAPE
            else -> ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        }
        Log.info("ориентация ${if (on) "закреплена" else "свободна"}")
    }

    /** Ждёт, когда телефон и правда встанет вертикально, — см. `leaveImmersive`. */
    private var upright: OrientationEventListener? = null

    fun leaveImmersive() {
        immersive = false
        WindowCompat.getInsetsController(window, window.decorView)
            .show(WindowInsetsCompat.Type.systemBars())
        upright?.disable()
        upright = null
        if (resources.configuration.smallestScreenWidthDp >= 600) {
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
        } else {
            // Телефон: сразу в портрет, а датчику ориентация отдаётся, только
            // когда телефон повернули вертикально. Отдать сразу — значит, при
            // телефоне, всё ещё лежащем горизонтально, экран остался бы
            // альбомным, и поворот снова включил бы полный экран (№32).
            requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_PORTRAIT
            val listener = object : OrientationEventListener(this) {
                override fun onOrientationChanged(degrees: Int) {
                    if (degrees == ORIENTATION_UNKNOWN) return
                    if (degrees <= 30 || degrees >= 330) {
                        requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
                        disable()
                        upright = null
                    }
                }
            }
            if (listener.canDetectOrientation()) {
                upright = listener
                listener.enable()
            } else {
                requestedOrientation = ActivityInfo.SCREEN_ORIENTATION_UNSPECIFIED
            }
        }
        webView?.evaluateJavascript(
            "document.documentElement.removeAttribute('data-immersive')",
            null,
        )
    }

    /**
     * Картинка в картинке (№34, этап 4b). Окно активити сжимается до
     * плавающего, вебвью остаётся тем же — плеер растягивает видео на всё
     * окно по `data-pip` на `<html>`. `false` — система PiP не умеет или
     * запретила его приложению.
     */
    fun enterPip(width: Int, height: Int): Boolean {
        if (!packageManager.hasSystemFeature(PackageManager.FEATURE_PICTURE_IN_PICTURE)) {
            Log.info("PiP: у системы его нет")
            return false
        }
        // Окно PiP допускает соотношение от 1:2,39 до 2,39:1.
        val ratio = Rational(width.coerceAtLeast(1), height.coerceAtLeast(1))
        val clamped = when {
            ratio.toFloat() > 2.39f -> Rational(239, 100)
            ratio.toFloat() < 1 / 2.39f -> Rational(100, 239)
            else -> ratio
        }
        return try {
            enterPictureInPictureMode(
                PictureInPictureParams.Builder().setAspectRatio(clamped).build(),
            )
        } catch (error: IllegalStateException) {
            Log.info("PiP отклонён: $error")
            false
        }
    }

    /**
     * Сгенерированная `WryActivity.onPause` ставит вебвью на паузу
     * (`WebView.onPause`), а в PiP активити как раз на паузе — и видео
     * встало бы. Возвращаем вебвью в работу сразу же: `Rust.pause()` при
     * этом зовёт наблюдатель процесса, он не тронут (замер A5).
     */
    override fun onPause() {
        super.onPause()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && isInPictureInPictureMode) {
            webView?.onResume()
        }
    }

    override fun onPictureInPictureModeChanged(inPip: Boolean, newConfig: Configuration) {
        super.onPictureInPictureModeChanged(inPip, newConfig)
        // Окно PiP закрыли крестиком: активити уходит в фон, не вернувшись.
        // Видео тогда — на паузу, иначе звук играл бы из ниоткуда.
        val dismissed = !inPip && !lifecycle.currentState.isAtLeast(Lifecycle.State.STARTED)
        Log.info("PiP: ${if (inPip) "вошли" else if (dismissed) "закрыли" else "вышли"}")
        val attribute = if (inPip) {
            "document.documentElement.setAttribute('data-pip', '')"
        } else {
            "document.documentElement.removeAttribute('data-pip')"
        }
        webView?.evaluateJavascript(
            "$attribute; document.dispatchEvent(new CustomEvent('anix:player', " +
                "{ detail: { pip: $inPip${if (dismissed) ", pause: true" else ""} } }))",
            null,
        )
    }

    /**
     * Поворот: плеер сам решает, входить ли в полный экран (№32). Активити
     * не пересоздаётся — `configChanges` в манифесте.
     */
    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        // Окно PiP вытянуто по кадру — альбомная там не поворот телефона,
        // и плеер не должен уходить в полный экран (этап 4b).
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.N && isInPictureInPictureMode) return
        val orientation = if (newConfig.orientation == Configuration.ORIENTATION_LANDSCAPE) {
            "landscape"
        } else {
            "portrait"
        }
        webView?.evaluateJavascript(
            "document.dispatchEvent(new CustomEvent('anix:player', " +
                "{ detail: { orientation: '$orientation' } }))",
            null,
        )
    }

    /**
     * «Назад» в полном экране элемента. Фокус там у полноэкранного View
     * вебвью, и клавиша до диспетчера «назад» не доходит (замер на
     * эмуляторе) — поэтому ловим её раньше всех, на уровне активити.
     */
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.keyCode == KeyEvent.KEYCODE_BACK && chrome?.showing == true) {
            if (event.action == KeyEvent.ACTION_UP) {
                Log.info("«назад» в полном экране элемента — выход")
                chrome?.hide()
            }
            return true
        }
        return super.dispatchKeyEvent(event)
    }

    /**
     * Системная «назад».
     *
     * Стек экранов живёт в состоянии фронта, а истории у вебвью нет:
     * `canGoBack()` всегда false, и без перехвата первая же «назад»
     * закрывала бы приложение вместо возврата. Спрашиваем страницу
     * событием, ответ — отменённое событие. Не дождались ответа или
     * возвращаться некуда — выходим, как и положено с корня.
     */
    private fun installSystemBack(webView: WebView) {
        onBackPressedDispatcher.addCallback(
            this,
            object : OnBackPressedCallback(true) {
                override fun handleOnBackPressed() {
                    // В полном экране элемента «назад» выводит из него и
                    // во фронт не уходит — иначе вышли бы ещё и с экрана.
                    if (chrome?.hide() == true) return
                    webView.evaluateJavascript(ASK_BACK) { handled ->
                        if (handled != "true") {
                            isEnabled = false
                            onBackPressedDispatcher.onBackPressed()
                            isEnabled = true
                        }
                    }
                }
            },
        )
    }

    private inner class Host {
        /** Отступы системных полос в css-пикселях, json. */
        @JavascriptInterface
        fun insets(): String = safeInsets

        /** Значение `data-theme` документа: по нему красятся значки полос. */
        @JavascriptInterface
        fun theme(name: String) {
            val light = name == "light"
            runOnUiThread {
                WindowCompat.getInsetsController(window, window.decorView).apply {
                    isAppearanceLightStatusBars = light
                    isAppearanceLightNavigationBars = light
                }
            }
        }
    }

    private companion object {
        /**
         * Вопрос странице: «назад» обработана?
         *
         * `dispatchEvent` отдаёт false, если кто-то вызвал
         * `preventDefault` — это и есть «да, ушли назад сами».
         */
        const val ASK_BACK =
            "!document.dispatchEvent(new CustomEvent('anix:back', { cancelable: true }))"

        const val ZERO = """{"top":0,"right":0,"bottom":0,"left":0}"""

        /**
         * Мост со стороны страницы.
         *
         * Живёт здесь, а не во фронте: это часть хозяина вебвью, и фронт
         * остаётся заменяемым (ADR-002). Договор между ними — две вещи,
         * которые фронт и так делает: переменные `--safe-*` и `data-theme`
         * на корне документа.
         */
        const val BOOTSTRAP = """
(function () {
  var host = window.__anixHost;
  if (!host) return;

  function start() {
    var root = document.documentElement;
    if (!root) return false;

    window.__anixInsets = function () {
      try {
        var value = JSON.parse(host.insets());
        root.style.setProperty('--safe-top', value.top + 'px');
        root.style.setProperty('--safe-right', value.right + 'px');
        root.style.setProperty('--safe-bottom', value.bottom + 'px');
        root.style.setProperty('--safe-left', value.left + 'px');
      } catch (error) {}
    };
    window.__anixInsets();

    var sent = null;
    function theme() {
      var name = root.getAttribute('data-theme') || '';
      if (name === sent) return;
      sent = name;
      try { host.theme(name); } catch (error) {}
    }
    theme();
    new MutationObserver(theme).observe(root, {
      attributes: true,
      attributeFilter: ['data-theme']
    });
    return true;
  }

  if (!start()) {
    document.addEventListener('DOMContentLoaded', start, { once: true });
  }
})();
"""
    }
}
