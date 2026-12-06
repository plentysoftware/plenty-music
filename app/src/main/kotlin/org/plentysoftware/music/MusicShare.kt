package org.plentysoftware.music

import org.plentysoftware.music.listen.Links

/**
 * Share with someone: a song, an album or a playlist as a link. Once, as a QR code their phone's camera reads, or
 * through Android's share sheet (a message, Quick Share, Bluetooth). Never the music itself: the link opens it on your
 * music server (for people in your household who use it too), and for a song or an album a search on the music service
 * you use, so anyone can find it.
 */
object MusicShare {
    /** The page for [id] on the server's own website, or null where the server has no page for it. */
    fun serverLink(a: Account?, kind: String, id: String): String? {
        if (a == null || id.isBlank()) return null
        // the address that works away from home, when there is one (the person you send it to may not be at your place)
        val base = a.awayUrl.ifBlank { a.url }.trim().trimEnd('/').takeIf { it.startsWith("https://") || it.startsWith("http://") } ?: return null
        val enc = Http.enc(id)
        return when (a.kind) {
            "jellyfin" -> "$base/web/#/details?id=$enc"
            "emby" -> "$base/web/index.html#!/item?id=$enc"
            // Navidrome's web player; other Subsonic servers have no common page
            "subsonic" -> when (kind) {
                "album" -> "$base/app/#/album/$enc/show"
                "playlist" -> "$base/app/#/playlist/$enc/show"
                else -> null
            }
            else -> null
        }
    }

    /** A search on the first music service the person shows links to (Settings › Listen), for a song or an album. */
    fun serviceLink(on: Set<String>, query: String): Pair<String, String>? {
        if (query.isBlank()) return null
        val s = Links.SERVICES.firstOrNull { it.id in on } ?: return null
        return s.name to s.search(query)
    }

    /** The words that go: the name, who it's by, and the links. */
    fun message(title: String, by: String, server: Pair<String, String>?, service: Pair<String, String>?): String =
        listOfNotNull(
            if (by.isBlank()) title else "$title · $by",
            server?.let { (name, url) -> "On $name: $url" },
            service?.let { (name, url) -> "Find it on $name: $url" },
        ).joinToString("\n")

    fun song(a: MusicBase, t: Track) {
        val acc = Library.get(a).account(t.sourceId)
        // a song's own page, or its album's where the server only has album pages
        val link = serverLink(acc, "song", t.id) ?: serverLink(acc, "album", t.albumId)
        send(a, t.title, t.artist, acc, link, "${t.title} ${t.artist}")
    }

    fun album(a: MusicBase, sourceId: String, id: String, title: String, artist: String) {
        val acc = Library.get(a).account(sourceId)
        send(a, title, artist, acc, serverLink(acc, "album", id), "$title $artist")
    }

    fun playlist(a: MusicBase, p: Playlist) {
        val acc = Library.get(a).account(p.sourceId)
        send(a, p.name, "a playlist", acc, serverLink(acc, "playlist", p.id), null)
    }

    private fun send(a: MusicBase, title: String, by: String, acc: Account?, link: String?, search: String?) {
        val server = link?.let { (acc?.name?.ifBlank { null } ?: "my music server") to it }
        val service = search?.let { serviceLink(MusicPrefs(a).linkServices, it) }
        val text = message(title, by, server, service)
        // the QR code holds the first link (a camera opens it straight away); the share sheet sends every word
        val qr = server?.second ?: service?.second ?: text
        org.plentysoftware.share.SendOnce(a, title, qr, shareText = text)
    }
}
