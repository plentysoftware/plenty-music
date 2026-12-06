package org.plentysoftware.music

import android.content.Intent
import androidx.media3.common.util.UnstableApi
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import org.fossify.commons.extensions.toast
import org.fossify.commons.helpers.ensureBackgroundThread
import org.plentysoftware.connect.Connect
import org.plentysoftware.music.connect.MusicConnect
import org.plentysoftware.music.connect.ServerFeatures
import org.plentysoftware.music.sources.JellyfinSource
import org.plentysoftware.music.sources.Source
import org.plentysoftware.ui.PlentyChoice
import org.plentysoftware.ui.PlentyDialogs
import org.plentysoftware.ui.choose

/**
 * Music servers set up once on Plenty Connect. An admin signs Plenty Connect in to the household's Jellyfin and says
 * which Jellyfin user each person is (or lets people pick themselves). Then on any phone or tablet:
 *
 * Jellyfin: Plenty Music starts Quick Connect, Plenty Connect approves it for that person's Jellyfin user, and the
 * phone is signed in with its own key. No password is typed and the admin key never leaves the server.
 * Emby (no Quick Connect): the address and user name are filled in and only the password is typed, once; after that
 * the source is in the phone's backups on Plenty Connect, so a new phone gets it back without asking.
 *
 * Needs Plenty Connect's /api/v1/music/accounts (0.20.0: "music-accounts" in its hello's features). With an older
 * server, Add a source is offered instead.
 */
@UnstableApi
object LinkedAccounts {
    data class ServerUser(val id: String, val name: String)

    data class Shared(
        val id: String,
        val kind: String,
        val name: String,
        val url: String,
        val awayUrl: String,
        /** The Jellyfin/Emby user this person is linked to, if an admin (or they) chose already. */
        val me: ServerUser?,
        /** People may pick which user they are (when the admin allows it), from these. */
        val users: List<ServerUser>,
        val selfPick: Boolean,
        val quickConnect: Boolean,
    )

    class NotOnServer : Exception()

    /**
     * The server said no to a sign-in. [password]: the form opens filled in for the password instead (Emby, or
     * Jellyfin wouldn't approve the code); otherwise [message] says why in plain words.
     */
    class Refused(message: String, val password: Boolean) : Exception(message)

    /** Plain words for what Plenty Connect's /accounts/link answered (0.20.0's error codes). */
    fun refusal(code: String, status: Int, serverMessage: String?): Refused? = when {
        status == 409 && code == "no-quick-connect" -> Refused(serverMessage ?: "This music server has no Quick Connect: type your password once.", true)
        status == 409 && code == "quick-connect-failed" -> Refused(serverMessage ?: "Jellyfin didn't approve the sign-in. Type your password once instead (the rest is filled in).", true)
        status == 403 && code == "not-linked" -> Refused("An admin hasn't said which user you are on this music server yet. Ask them to, on the Plenty Connect web page (Music tab › People).", false)
        status == 403 && code == "taken" -> Refused("Someone else in your household is already that user. Ask an admin if that's wrong.", false)
        status == 403 && code == "quick-connect-off" -> Refused("Quick Connect is off on Jellyfin, so you can't sign in without a password. An admin can turn it on (Jellyfin › Dashboard › General), or type your password once.", true)
        status == 429 -> Refused("Too many tries. Wait a minute and try again.", false)
        else -> null
    }

    fun fetch(c: android.content.Context): List<Shared> {
        if (!ServerFeatures.has(c, ServerFeatures.MUSIC_ACCOUNTS, fresh = true)) throw NotOnServer()
        val r = try {
            Connect.client(c).call("GET", "/api/v1/music/accounts").obj()
        } catch (e: org.plentysoftware.connect.ConnectClient.ConnectException) {
            if (e.status == 404 || e.status == 405) { ServerFeatures.missing(c); throw NotOnServer() } else throw e
        }
        return r.a("accounts").mapNotNull { it.obj() }.map { o ->
            Shared(
                o.str("id"), o.str("kind").ifEmpty { "jellyfin" }, o.str("name").ifEmpty { "Jellyfin" }, o.str("url"), o.str("awayUrl"),
                o.o("me")?.let { m -> ServerUser(m.str("id"), m.str("name")) }?.takeIf { it.id.isNotEmpty() },
                o.a("users").mapNotNull { it.obj() }.map { u -> ServerUser(u.str("id"), u.str("name")) },
                o.bool("selfPick"), o.bool("quickConnect"),
            )
        }
    }

    /** From Settings › Music sources › Add from Plenty Connect. */
    fun start(a: MusicBase, done: () -> Unit) {
        if (!MusicConnect.joined(a)) { a.toast("Join a Plenty Connect server first (Settings › Plenty Connect)"); return }
        a.toast("Asking Plenty Connect…")
        ensureBackgroundThread {
            val list = try {
                fetch(a)
            } catch (_: NotOnServer) {
                a.runOnUiThread {
                    PlentyDialogs.show(a, "Not on your server yet", "Your Plenty Connect server can't share music servers yet (it needs an update). You can add your source on this phone instead.",
                        "Add a source", { a.startActivity(Intent(a, SourceActivity::class.java)) }, "Not now")
                }
                return@ensureBackgroundThread
            } catch (e: Exception) {
                a.runOnUiThread { a.toast(e.message ?: "Plenty Connect couldn't be reached") }
                return@ensureBackgroundThread
            }
            a.runOnUiThread {
                when {
                    list.isEmpty() -> PlentyDialogs.show(a, "No music server on Plenty Connect", "An admin can add the household's Jellyfin or Emby on the Plenty Connect web page (the Music tab). Until then, add your source on this phone.",
                        "Add a source", { a.startActivity(Intent(a, SourceActivity::class.java)) }, "Not now")
                    list.size == 1 -> pickUser(a, list[0], done)
                    else -> PlentyDialogs.choose(a, "Which music server?", null, list.map { s -> PlentyChoice(s.name, Source.kindName(s.kind)) { pickUser(a, s, done) } })
                }
            }
        }
    }

    private fun pickUser(a: MusicBase, s: Shared, done: () -> Unit) {
        val me = s.me
        when {
            me != null -> connect(a, s, null, me.name, done)
            s.selfPick && s.users.isNotEmpty() -> PlentyDialogs.choose(a, "Which one are you?", "Your likes, playlists and plays are kept under this ${Source.kindName(s.kind)} user.",
                s.users.map { u -> PlentyChoice(u.name) { connect(a, s, u.id, u.name, done) } })
            else -> PlentyDialogs.show(a, "Waiting for an admin", "An admin needs to say which ${Source.kindName(s.kind)} user you are, on the Plenty Connect web page (Music tab › People). Or sign in yourself on this phone.",
                "Sign in myself", { manual(a, s, null, "") }, "Not now")
        }
    }

    /** Emby, or a Jellyfin without Quick Connect: the form, filled in, with only the password to type. */
    private fun manual(a: MusicBase, s: Shared, userId: String?, userName: String, why: String? = null) {
        a.startActivity(Intent(a, SourceActivity::class.java)
            .putExtra("prefill_kind", s.kind).putExtra("prefill_name", s.name).putExtra("prefill_url", s.url).putExtra("prefill_away", s.awayUrl)
            .putExtra("prefill_user", userName.ifEmpty { s.me?.name ?: "" })
            .putExtra("prefill_message", listOfNotNull(why, "From your Plenty Connect server: type your password once. After that, your Plenty Connect backups bring it back on a new phone.").joinToString("\n\n")))
    }

    private fun connect(a: MusicBase, s: Shared, userId: String?, userName: String, done: () -> Unit) {
        if (s.kind != "jellyfin" || !s.quickConnect) { manual(a, s, userId, userName); return }
        val lib = Library.get(a)
        if (lib.accounts.any { it.kind == s.kind && (it.url.trimEnd('/').equals(s.url.trimEnd('/'), true) || it.awayUrl.trimEnd('/').equals(s.url.trimEnd('/'), true)) }) {
            a.toast("${s.name} is already one of your sources"); return
        }
        a.toast("Signing in as $userName…")
        ensureBackgroundThread {
            val result = runCatching {
                // whichever address works from here (at home or away)
                val urls = listOf(s.url, s.awayUrl).filter { it.isNotBlank() }
                var lastError: Exception? = null
                for (url in urls) {
                    try {
                        val (secret, code) = JellyfinSource.quickConnectStart(a, url)
                        try {
                            Connect.client(a).call("POST", "/api/v1/music/accounts/link", buildJsonObject {
                                put("account", s.id); put("code", code); if (userId != null) put("userId", userId)
                            })
                        } catch (e: org.plentysoftware.connect.ConnectClient.ConnectException) {
                            throw refusal(e.code, e.status, e.message?.takeIf { it.isNotBlank() }) ?: e
                        }
                        // Jellyfin takes a moment to mark the code approved
                        repeat(15) {
                            JellyfinSource.quickConnectFinish(a, url, secret, s.name)?.let { acc ->
                                return@runCatching acc.copy(awayUrl = urls.firstOrNull { it != url } ?: "", user = userName)
                            }
                            Thread.sleep(1000)
                        }
                        throw java.io.IOException("Jellyfin didn't approve the sign-in in time. Check Quick Connect is turned on in Jellyfin (Dashboard › General).")
                    } catch (e: org.plentysoftware.connect.ConnectClient.ConnectException) {
                        throw e
                    } catch (e: Refused) {
                        throw e
                    } catch (e: Exception) {
                        lastError = e
                    }
                }
                throw lastError ?: java.io.IOException("Jellyfin couldn't be reached")
            }
            a.runOnUiThread {
                result.onSuccess { acc ->
                    lib.addOrUpdate(acc)
                    lib.refresh(acc.id)
                    org.plentysoftware.connect.ConnectSync.soon(a)
                    a.toast("Signed in to ${s.name} as $userName")
                    done()
                }.onFailure { e ->
                    when {
                        // Emby, Quick Connect off or not approved: the form, filled in, needing only the password
                        e is Refused && e.password -> manual(a, s, userId, userName, e.message)
                        e is Refused -> PlentyDialogs.show(a, "Couldn't sign in", e.message ?: "", "Sign in myself", { manual(a, s, userId, userName) }, "Not now")
                        else -> PlentyDialogs.show(a, "Couldn't sign in", (e.message ?: "Something went wrong") + "\n\nYou can sign in yourself instead.", "Sign in myself", { manual(a, s, userId, userName) }, "Not now")
                    }
                }
            }
        }
    }
}
