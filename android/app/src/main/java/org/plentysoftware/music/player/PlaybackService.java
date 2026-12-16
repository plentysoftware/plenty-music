package org.plentysoftware.music.player;

/** What's playing: 0.20.4's service name, kept so Android Auto, Bluetooth and the lock screen find the same app;
 *  plenty-shell's PlentyPlaying does the work (Android's own media session, answered by Rust). */
public class PlaybackService extends org.plentysoftware.shell.PlentyPlaying {}
