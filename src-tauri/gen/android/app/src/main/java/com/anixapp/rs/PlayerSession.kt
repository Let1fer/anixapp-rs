package com.anixapp.rs

import android.app.Activity
import android.support.v4.media.MediaMetadataCompat
import android.support.v4.media.session.MediaSessionCompat
import android.support.v4.media.session.PlaybackStateCompat
import android.webkit.WebView

/**
 * Медиасессия плеера (№35, этап 4d). В Android WebView Media Session нет
 * (замер S0), поэтому сессию держит хозяин: система видит, что играет, а
 * кнопки гарнитуры, шторки и окна PiP приходят странице событием
 * `anix:player { media }`. Без foreground service (правка ADR-003):
 * сессия живёт, пока жива активити.
 *
 * Состояние присылает ядро командой `player_presentation { media }` —
 * договор фронта с хозяином остаётся одним мостом (ADR-002).
 */
class PlayerSession(activity: Activity, private val webView: () -> WebView?) {
    private val session = MediaSessionCompat(activity, "AnixApp").apply {
        setCallback(object : MediaSessionCompat.Callback() {
            override fun onPlay() = send("play")
            override fun onPause() = send("pause")
            override fun onSkipToNext() = send("nexttrack")
            override fun onSkipToPrevious() = send("previoustrack")
            override fun onFastForward() = send("seekforward")
            override fun onRewind() = send("seekbackward")
            override fun onSeekTo(position: Long) = send("seekto", position / 1000.0)
        })
    }

    private fun send(action: String, seekTime: Double? = null) {
        Log.info("медиасессия: $action")
        val extra = if (seekTime != null) ", seekTime: $seekTime" else ""
        webView()?.evaluateJavascript(
            "document.dispatchEvent(new CustomEvent('anix:player', " +
                "{ detail: { media: '$action'$extra } }))",
            null,
        )
    }

    /** Что играет: название, релиз, играет ли, позиция и длительность в секундах. */
    fun update(title: String, artist: String, playing: Boolean, position: Double, duration: Double, rate: Double) {
        session.setMetadata(
            MediaMetadataCompat.Builder()
                .putString(MediaMetadataCompat.METADATA_KEY_TITLE, title)
                .putString(MediaMetadataCompat.METADATA_KEY_ARTIST, artist)
                .putLong(MediaMetadataCompat.METADATA_KEY_DURATION, (duration * 1000).toLong())
                .build(),
        )
        session.setPlaybackState(
            PlaybackStateCompat.Builder()
                .setActions(
                    PlaybackStateCompat.ACTION_PLAY or
                        PlaybackStateCompat.ACTION_PAUSE or
                        PlaybackStateCompat.ACTION_PLAY_PAUSE or
                        PlaybackStateCompat.ACTION_SEEK_TO or
                        PlaybackStateCompat.ACTION_SKIP_TO_NEXT or
                        PlaybackStateCompat.ACTION_SKIP_TO_PREVIOUS or
                        PlaybackStateCompat.ACTION_FAST_FORWARD or
                        PlaybackStateCompat.ACTION_REWIND,
                )
                .setState(
                    if (playing) PlaybackStateCompat.STATE_PLAYING else PlaybackStateCompat.STATE_PAUSED,
                    (position * 1000).toLong(),
                    rate.toFloat(),
                )
                .build(),
        )
        if (!session.isActive) {
            session.isActive = true
            Log.info("медиасессия: активна")
        }
    }

    /** Плеер ушёл с экрана или закрыт — кнопки больше не наши. */
    fun release() {
        if (session.isActive) {
            session.isActive = false
            Log.info("медиасессия: отпущена")
        }
    }

    fun destroy() = session.release()
}
