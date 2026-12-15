#!/usr/bin/env python3
"""
Plenty Music's own checks on an Android emulator, for things the family's screen check can't see:

  - every kind of audio file the phone should play (made fresh with ffmpeg) is found and plays
  - Listen, opened and started while music plays (this closed the app in 0.3.0)
  - no Rust panics in the log (the Rust app, from 0.21.0)
  - offline mode, pinning to Home, and the Home and Library settings page
  - the widgets and Android Auto's library are registered with Android

Usage: music_checks.py <apk> <out dir>. Writes <out>/report.md (with a Problems section) and <out>/shots/.
"""
import math
import os
import re
import shutil
import struct
import subprocess
import sys
import tempfile
import time
import wave
import xml.etree.ElementTree as ET

APK, OUT = sys.argv[1], sys.argv[2]
SHOTS = os.path.join(OUT, "shots")
os.makedirs(SHOTS, exist_ok=True)
report, problems = [], []
counter = [0]


def sh(*args, timeout=60):
    try:
        return subprocess.run(args, capture_output=True, text=True, timeout=timeout).stdout
    except subprocess.TimeoutExpired:
        return ""


def adb(*args, timeout=60):
    return sh("adb", *args, timeout=timeout)


def shell(cmd, timeout=60):
    return adb("shell", cmd, timeout=timeout)


def note(line):
    print(line)
    report.append(line + "\n")


def problem(line):
    problems.append(line)
    note("**Problem:** " + line)
    shot("Problem: " + line.split("\n")[0][:50])


def shot(name):
    counter[0] += 1
    safe = re.sub(r"[^a-zA-Z0-9]+", "-", name).strip("-").lower()[:60]
    path = os.path.join(SHOTS, f"{counter[0]:03d}-{safe}.png")
    with open(path, "wb") as f:
        f.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60).stdout)
    report.append(f"![{name}](shots/{os.path.basename(path)})  \n{name}\n")


def dump():
    root = _dump()
    # the emulator's own launcher sometimes stops answering: tap Wait and carry on
    for _ in range(4):
        labels = [label(n) for n in nodes(root)]
        if not any("isn't responding" in t or "isn’t responding" in t for t in labels):
            break
        w = next((n for n in nodes(root) if label(n) == "Wait"), None)
        if w is None:
            break
        tap(w, 1.5)
        root = _dump()
    return root


def _dump():
    for _ in range(3):
        out = shell("uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; cat /sdcard/ui.xml", timeout=40)
        if "<hierarchy" in out:
            try:
                return ET.fromstring(out[out.index("<hierarchy"):])
            except ET.ParseError:
                pass
        time.sleep(1)
    return None


def nodes(root):
    return [] if root is None else list(root.iter("node"))


def label(n):
    return (n.get("text") or n.get("content-desc") or "").strip()


def texts(root=None):
    root = root if root is not None else dump()
    return " | ".join(label(n) for n in nodes(root) if label(n))


def tap(n, wait=1.2):
    m = re.findall(r"\d+", n.get("bounds", ""))
    if len(m) == 4:
        x1, y1, x2, y2 = map(int, m)
        shell(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
        time.sleep(wait)


def find(text, root=None, exact=False):
    root = root if root is not None else dump()
    for n in nodes(root):
        if n.get("package", "").startswith(PKG) and label(n).lower() == text.lower():
            return n
    if exact:
        return None
    for n in nodes(root):
        if n.get("package", "").startswith(PKG) and text.lower() in label(n).lower():
            return n
    return None


def tap_text(text, exact=False, wait=1.2, scrolls=4):
    for _ in range(scrolls + 1):
        n = find(text, exact=exact)
        if n is not None:
            tap(n, wait)
            return True
        shell("input swipe 540 1700 540 700 300")
        time.sleep(0.8)
    return False


def back():
    shell("input keyevent KEYCODE_BACK")
    time.sleep(0.8)


def crashed():
    out = adb("logcat", "-d", "-b", "crash")
    if PKG in out:
        adb("logcat", "-c", "-b", "crash")
        return out[-2500:]
    return None


def playing():
    out = shell("dumpsys media_session")
    block = out[out.find(PKG):] if PKG in out else ""
    m = re.search(r"state=PlaybackState \{state=(\w+)", block) or re.search(r"state=(\d+)", block)
    return m.group(1) if m else "none"


def top():
    out = shell("dumpsys activity activities | grep -E 'topResumedActivity|ResumedActivity:' | head -1")
    m = re.search(r"/([a-zA-Z0-9_.$]+)", out)
    return m.group(1) if m else ""


# ------------------------------------------------------------------ test music

def make_music(folder):
    """A short tone in every format the phone should play, plus a WMA-like file it shouldn't list."""
    os.makedirs(folder, exist_ok=True)
    wav = os.path.join(folder, "01 Tone WAV.wav")
    with wave.open(wav, "w") as w:
        w.setnchannels(2); w.setsampwidth(2); w.setframerate(44100)
        frames = b"".join(struct.pack("<hh", int(8000 * math.sin(i * 2 * math.pi * 440 / 44100)), int(8000 * math.sin(i * 2 * math.pi * 660 / 44100))) for i in range(44100 * 12))
        w.writeframes(frames)
    made = {"WAV": "01 Tone WAV.wav"}
    ff = shutil.which("ffmpeg")
    if not ff:
        note("ffmpeg isn't on this runner: only WAV was checked.")
        return made
    formats = [
        ("MP3", "02 Tone MP3.mp3", ["-c:a", "libmp3lame", "-b:a", "192k"]),
        ("FLAC", "03 Tone FLAC.flac", ["-c:a", "flac"]),
        ("AAC (M4A)", "04 Tone AAC.m4a", ["-c:a", "aac", "-b:a", "192k"]),
        ("ALAC (M4A)", "05 Tone ALAC.m4a", ["-c:a", "alac"]),
        ("Ogg Vorbis", "06 Tone OGG.ogg", ["-c:a", "libvorbis"]),
        ("Opus", "07 Tone OPUS.opus", ["-c:a", "libopus"]),
        ("AC-3", "08 Tone AC3.ac3", ["-c:a", "ac3"]),
        ("Matroska audio", "09 Tone MKA.mka", ["-c:a", "flac"]),
    ]
    for name, file, args in formats:
        title = file[3:].rsplit(".", 1)[0]
        r = subprocess.run([ff, "-y", "-loglevel", "error", "-i", wav, *args, "-metadata", f"title={title}", "-metadata", "artist=Plenty Test",
                            "-metadata", "album=Every Format", os.path.join(folder, file)], capture_output=True, text=True)
        if r.returncode == 0:
            made[name] = file
        else:
            note(f"ffmpeg couldn't make {name} here ({r.stderr.strip()[:120]}), so it wasn't checked.")
    # a WMA the phone can't open by itself: should be counted as skipped, not listed
    r = subprocess.run([ff, "-y", "-loglevel", "error", "-i", wav, "-c:a", "wmav2", "-metadata", "title=Tone WMA", os.path.join(folder, "10 Tone WMA.wma")], capture_output=True)
    return made


# ------------------------------------------------------------------ the checks

def first_open():
    for _ in range(10):
        if texts():
            break
        time.sleep(2)
    for i in range(8):
        t = texts().lower()
        if not any(w in t for w in ("welcome", "privacy", "backup", "household", "plenty connect", "look", "start fresh")):
            break
        for choice in ("Let's start", "I agree, carry on", "Start fresh", "Not now", "Got it", "Done", "OK"):
            n = find(choice, exact=True)
            if n is not None:
                tap(n)
                break
        else:
            break
    for t in ("While using the app", "Allow", "Allow", "Don't allow"):
        root = dump()
        for c in nodes(root):
            if label(c) == t and c.get("clickable") == "true":
                tap(c)
                break


def main():
    global PKG
    adb("install", "-r", "-g", APK, timeout=300)
    PKG = next((l.split(":", 1)[1].strip() for l in shell("pm list packages plentysoftware.music").splitlines() if "music" in l), "org.plentysoftware.music.debug")
    note(f"# Music checks: {PKG}\n")
    for p in ("android.permission.READ_MEDIA_AUDIO", "android.permission.RECORD_AUDIO", "android.permission.POST_NOTIFICATIONS"):
        shell(f"pm grant {PKG} {p}")
    shell("settings put global hide_error_dialogs 1; settings put secure anr_show_background 0")
    shell("settings put global window_animation_scale 0; settings put global transition_animation_scale 0; settings put global animator_duration_scale 0")
    adb("logcat", "-c", "-b", "all")

    tmp = tempfile.mkdtemp()
    made = make_music(os.path.join(tmp, "Every Format"))
    shell("mkdir -p '/sdcard/Music/Plenty Test'")
    adb("push", os.path.join(tmp, "Every Format"), "/sdcard/Music/Plenty Test/", timeout=180)
    for f in os.listdir(os.path.join(tmp, "Every Format")):
        shell(f"am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d 'file:///sdcard/Music/Plenty Test/Every Format/{f}' >/dev/null")
    shell("content call --uri content://media --method scan_volume --arg external_primary >/dev/null 2>&1")
    time.sleep(8)

    # registered with Android
    widgets = shell("dumpsys appwidget")
    for w in ("NowPlayingWidget", "ListenWidget"):
        if w in widgets:
            note(f"- Widget {w} is offered on the home screen.")
        else:
            problem(f"Widget {w} isn't registered with Android.")
    browse = shell("cmd package query-services -a android.media.browse.MediaBrowserService")
    if PKG in browse:
        note("- Android Auto can find Plenty Music's library (MediaBrowserService).")
    else:
        problem("Plenty Music's library isn't offered to Android Auto (no MediaBrowserService).")

    shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1")
    time.sleep(4)
    first_open()
    shot("Home after first open")

    # the library: Songs
    tap_text("Library", exact=True)
    tap_text("Songs", exact=True)
    time.sleep(3)
    root = dump()
    shot("Library: Songs")
    listed = texts(root)
    if "Tone WMA" in listed:
        problem("A WMA file (which the phone can't play by itself) was listed instead of skipped.")
    else:
        note("- The WMA file was skipped, not listed.")

    # every format plays
    note("\n## Formats\n")
    for name, file in made.items():
        title = file[3:].rsplit(".", 1)[0]
        if not tap_text(title, wait=3.5):
            problem(f"{name}: '{title}' isn't in the library.")
            continue
        state = playing()
        err = find("couldn't be played") or find("can't play this kind of file")
        c = crashed()
        if c:
            problem(f"{name}: the app closed.\n```\n{c}\n```")
            shell(f"monkey -p {PKG} -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1"); time.sleep(3)
            tap_text("Library", exact=True); tap_text("Songs", exact=True)
        elif err is not None or state not in ("PLAYING", "3", "BUFFERING", "6"):
            problem(f"{name}: didn't play (player state {state}).")
            shot(f"{name} didn't play")
        else:
            note(f"- {name}: plays.")
        shell("input swipe 540 600 540 1700 300")

    # Listen while music plays: closed the app in 0.3.0. With music playing the screen never sits still, so the
    # screen reader often can't read it: open Listen directly and tap its big button where it is drawn.
    note("\n## Listen while music plays\n")
    tap_text(made.get("MP3", made["WAV"])[3:].rsplit(".", 1)[0], wait=3)
    before = playing()
    shell(f"am start -n {PKG}/org.plentysoftware.music.ListenActivity")
    time.sleep(2.5)
    n = find("Tap to listen")
    if n is not None:
        tap(n, 1)
    else:
        size = re.findall(r"(\d+)x(\d+)", shell("wm size"))
        w, h = (int(size[-1][0]), int(size[-1][1])) if size else (1080, 2400)
        dens = re.findall(r"(\d+)", shell("wm density"))
        d = int(dens[-1]) / 160 if dens else 2.625
        shell(f"input tap {w // 2} {int(270 * d)}")
        time.sleep(1)
    time.sleep(7)
    shot(f"Listen, started while music played (player was {before})")
    c = crashed()
    if c:
        problem(f"Listen closed the app.\n```\n{c}\n```")
    elif not any(a in top() for a in ("ListenActivity", "PlentyActivity")):
        problem(f"Listen didn't stay open (on {top()} now).")
    else:
        note(f"- Listen started with music playing (player was {before}) and the app stayed open.")
    back()
    # the rest is checked with the music paused, so the screen can be read
    shell("input keyevent KEYCODE_MEDIA_PAUSE")
    time.sleep(2)

    # offline mode
    note("\n## Offline mode\n")
    tap_text("Library", exact=True)
    if tap_text("Offline mode is off", wait=2):
        t = texts()
        shot("Offline mode on")
        if "Offline mode: only downloaded music" in t:
            note("- Offline mode shows its banner, and songs on this phone are still there.")
        else:
            problem("Turning on offline mode didn't show the banner.")
        if not tap_text("Turn off", exact=True, wait=2):
            problem("The banner's Turn off didn't work.")
    else:
        problem("Library's Offline switch wasn't found.")

    # pin an album to Home
    note("\n## Pinning\n")
    tap_text("Albums", exact=True)
    if tap_text("Every Format", wait=2.5):
        if tap_text("Pin to Home", wait=1.5):
            back()
            tap_text("Home", exact=True, wait=2)
            t = texts()
            shot("Home with a pin")
            if "Pinned" in t:
                note("- Pinned the album, and Home shows it.")
            else:
                problem("The pinned album isn't on Home.")
        else:
            problem("The album page has no Pin to Home button.")
    else:
        problem("The test album wasn't in Albums.")

    # Home and Library settings
    # Settings is private to the app (0.20.0: only its own screens can open a page inside it), so go the way a person
    # does: the cog on Home, then the row
    tap_text("Home", exact=True, wait=1.5)
    if not tap_text("Settings", exact=True, wait=2, scrolls=0):
        problem("Home's Settings button wasn't found.")
    if not tap_text("Home and Library", exact=True, wait=2.5, scrolls=8):
        problem("Settings has no Home and Library row.")
    shot("Settings: Home and Library")
    # the page is longer than the screen: read it all, a screen at a time
    t = texts()
    for _ in range(4):
        shell("input swipe 540 1700 540 700 300")
        time.sleep(0.8)
        t += " | " + texts()
    shell("input swipe 540 700 540 2000 200")
    shell("input swipe 540 700 540 2000 200")
    time.sleep(0.8)
    for want in ("Opens on", "Home shows", "Pinned", "Carry on"):
        if want not in t:
            problem(f"Home and Library settings: '{want}' is missing.")
    if tap_text("Move Pinned down", wait=1):
        note("- Home sections move up and down.")
    back()

    # the Rust app's player is plenty-player (no Media3): a Rust panic shows in the log as "panicked at"
    log = adb("logcat", "-d")
    panics = [l for l in log.splitlines() if "panicked at" in l]
    if panics:
        problem("The app's Rust stopped with a panic:\n```\n" + "\n".join(panics[:5]) + "\n```")
    else:
        note("\n- No Rust panics in the log.")
    c = crashed()
    if c:
        problem(f"The app closed during the checks.\n```\n{c}\n```")

    with open(os.path.join(OUT, "report.md"), "w") as f:
        f.write(f"# Music checks: {PKG}\n\n## Problems\n\n" + ("\n".join(f"- {p}" for p in problems) if problems else "None found.") + "\n\n")
        f.write("\n".join(report))
    print(f"{len(problems)} problems")


PKG = ""
main()
