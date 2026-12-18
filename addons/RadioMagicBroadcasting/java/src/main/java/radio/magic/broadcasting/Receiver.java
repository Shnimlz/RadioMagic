package radio.magic.broadcasting;

import java.lang.invoke.MethodHandles;
import java.lang.invoke.VarHandle;
import java.util.concurrent.atomic.AtomicReferenceArray;
import java.util.function.IntSupplier;
import se.krka.kahlua.integration.annotations.LuaMethod;
import zombie.core.raknet.RakVoice;
import zombie.core.raknet.VoiceManager;
import zombie.core.raknet.VoiceManagerData;
import zombie.core.raknet.VoiceManagerData.RadioData;

/**
 * Lua publishes the server's roster. The game still chooses the receiver, distance,
 * volume, proximity fallback and user mutes. Never opens a microphone or a socket.
 */
public final class Receiver {
    private static final int STEP = 200;
    private static final int SLOTS = 500000 / STEP + 1;
    private static volatile AtomicReferenceArray<Station> stations = new AtomicReferenceArray<>(SLOTS);
    private static volatile int count;
    private static final ThreadLocal<Frame> frames = ThreadLocal.withInitial(Frame::new);

    private Receiver() {}

    // Only the voice thread initializes and uses an active station's DSP.
    private static final class Station {
        final int channel;
        final int owner;
        RadioVoice voice;

        Station(int channel, int owner) {
            this.channel = channel;
            this.owner = owner;
        }
    }

    private static final class Frame {
        final VoiceManagerData view = new VoiceManagerData((short) -1);
        Station selected;
    }

    @LuaMethod(name = "RMBroadcastReset", global = true)
    public static synchronized void reset() {
        stations = new AtomicReferenceArray<>(SLOTS);
        count = 0;
    }

    @LuaMethod(name = "RMBroadcastStation", global = true)
    public static synchronized void station(double frequency, double owner) {
        int channel = (int) frequency;
        if (channel != frequency || !valid(channel) || owner != (int) owner || owner < -2 || owner > 32767) return;
        var next = owner == -2 ? null : new Station(channel, (int) owner);
        var old = stations.getAndSet(channel / STEP, next);
        if (old == null && next != null) count++;
        if (old != null && next == null) count--;
    }

    private static boolean valid(int frequency) {
        return frequency >= 10000 && frequency <= 500000 && frequency != 99400 && frequency % STEP == 0;
    }

    private static Station find(int frequency) {
        return valid(frequency) ? stations.get(frequency / STEP) : null;
    }

    // Hide only conflicting transmitters from this one local radio selection.
    // Entry zero is native proximity. Never mutate the game's shared radio list.
    public static VoiceManagerData eligible(VoiceManagerData sender) {
        if (count == 0 || sender == null) return sender;
        var frame = frames.get();
        frame.selected = null;
        var radios = sender.radioData;
        synchronized (radios) {
            var filtered = frame.view;
            boolean changed = false;
            for (int i = 1; i < radios.size(); i++) {
                var radio = radios.get(i);
                var station = find(radio.freq);
                if (station != null && (station.owner < 0 || station.owner != sender.index)) {
                    if (!changed) {
                        changed = true;
                        filtered.index = sender.index;
                        filtered.online = sender.online;
                        filtered.userplaymute = sender.userplaymute;
                        filtered.radioData.clear();
                        for (int j = 0; j < i; j++) filtered.radioData.add(radios.get(j));
                    }
                } else if (changed) {
                    filtered.radioData.add(radio);
                }
            }
            return changed ? filtered : sender;
        }
    }

    public static void selected(VoiceManagerData sender, RadioData match) {
        if (count == 0) return;
        var frame = frames.get();
        frame.selected = null;
        // Ignore the initial online-presence scan and the proximity/can-hear-all path.
        if (sender == null || !sender.online || sender.userplaymute || match == null) return;
        var station = find(match.freq);
        if (station != null && station.owner >= 0 && station.owner == sender.index
                && match.isReceivingAvailable(match.freq)) {
            frame.selected = station;
        }
    }

    private static Station consume(short speaker) {
        var frame = frames.get();
        var selection = frame.selected;
        frame.selected = null;
        if (selection == null || selection.owner != speaker || selection != find(selection.channel)) return null;
        return selection;
    }

    // In 42.23 UpdateVMClient calls getUserPlaySound just before submitting buf
    // to FMOD. The recording path uses a different field and is never accessed.
    private static final class Playback {
        static final VarHandle PCM = buffer();

        static VarHandle buffer() {
            try {
                return MethodHandles.privateLookupIn(VoiceManager.class, MethodHandles.lookup())
                    .findVarHandle(VoiceManager.class, "buf", byte[].class);
            } catch (ReflectiveOperationException | SecurityException e) {
                System.err.println("[RadioMagicBroadcasting] Incompatible voice buffer, EQ disabled");
                return null;
            }
        }
    }

    public static void playback(VoiceManager manager, short speaker) {
        playback(manager, speaker, RakVoice::GetSampleRate);
    }

    static void playback(VoiceManager manager, short speaker, IntSupplier sampleRate) {
        if (count == 0) return;
        var station = consume(speaker);
        if (station == null || Playback.PCM == null) return;
        var pcm = (byte[]) Playback.PCM.get(manager);
        if (pcm == null || pcm.length == 0 || (pcm.length & 1) != 0) return;
        if (station.voice == null) {
            int rate = sampleRate.getAsInt();
            if (rate < 8000 || rate > 96000) return;
            station.voice = new RadioVoice(rate);
        }
        station.voice.process(pcm, System.nanoTime());
    }
}
