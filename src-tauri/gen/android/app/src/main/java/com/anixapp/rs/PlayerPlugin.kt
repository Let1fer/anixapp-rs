package com.anixapp.rs

import android.app.Activity
import android.view.WindowManager
import app.tauri.annotation.Command
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin

/**
 * Что плеер просит у хозяина вебвью (`player_presentation`, правка ADR-015,
 * замер A8): не гасить экран, иммерсивный режим театра и картинка в
 * картинке (этап 4b).
 *
 * Фронт сюда не ходит: он зовёт команду моста, а ядро (`src-tauri/src/
 * presentation.rs`) — этот мобильный плагин. Так договор фронта с хозяином
 * остаётся одним — мостом (ADR-002).
 */
@TauriPlugin
class PlayerPlugin(private val activity: Activity) : Plugin(activity) {
    @Command
    fun presentation(invoke: Invoke) {
        val args = invoke.getArgs()
        val host = activity as? MainActivity
        activity.runOnUiThread {
            if (args.has("keepAwake")) {
                if (args.getBoolean("keepAwake", false)) {
                    activity.window.addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                } else {
                    activity.window.clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON)
                }
            }
            if (args.has("immersive") && host != null) {
                if (args.getBoolean("immersive", false)) {
                    host.enterImmersive(null)
                } else {
                    host.leaveImmersive()
                }
            }
            if (args.has("media") && host != null) {
                val media = args.getJSObject("media")
                if (media != null) {
                    host.media(
                        media.getString("title"),
                        media.getString("artist"),
                        media.getBoolean("playing", false),
                        media.optDouble("position", 0.0),
                        media.optDouble("duration", 0.0),
                        media.optDouble("rate", 1.0),
                    )
                }
            }
            if (args.has("orientationLock") && host != null) {
                host.lockOrientation(args.getBoolean("orientationLock", false))
            }
            if (args.getBoolean("mediaRelease", false)) {
                host?.releaseMedia()
            }
            var pip = false
            if (args.getBoolean("pip", false) && host != null) {
                pip = host.enterPip(
                    args.getInteger("pipWidth", 16),
                    args.getInteger("pipHeight", 9),
                )
            }
            val held = activity.window.attributes.flags and
                WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON != 0
            invoke.resolve(JSObject().put("keepAwake", held).put("pip", pip))
        }
    }
}
