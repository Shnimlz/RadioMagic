package radio.magic.broadcasting;

import java.lang.invoke.MethodHandles;
import java.util.Arrays;
import zombie.core.raknet.VoiceManager;
import zombie.core.raknet.VoiceManagerData;
import zombie.core.raknet.VoiceManagerData.RadioData;
import zombie.radio.devices.DeviceData;

public final class ReceiverTest {
    private static void check(boolean condition, String name) {
        if (!condition) throw new AssertionError(name);
    }

    private static byte[] signal(int rate, double hz, int length) {
        byte[] pcm = new byte[length];
        for (int i = 0; i < length / 2; i++) {
            int sample = (int) Math.round(5500 * Math.sin(2 * Math.PI * i * hz / rate));
            pcm[i * 2] = (byte) sample;
            pcm[i * 2 + 1] = (byte) (sample >> 8);
        }
        return pcm;
    }

    private static double level(double hz) {
        byte[] pcm = signal(24000, hz, 48000);
        new RadioVoice(24000).process(pcm, 1L);
        double sum = 0;
        for (int i = pcm.length / 2; i < pcm.length; i += 2) {
            double x = (pcm[i] & 255) | (pcm[i+1] << 8);
            sum += x * x;
        }
        return 10 * Math.log10(sum / (pcm.length / 4));
    }

    private static void dsp() {
        double mid = level(1000);
        double low = level(50) - mid;
        double high = level(9000) - mid;
        check(low < -15 && high < -14, "radio band");
        var filter = new RadioVoice(24000);
        var silence = new byte[192];
        filter.process(silence, 0L);
        check(Arrays.equals(silence, new byte[192]), "no generated static");
        var test = signal(24000, 1000, 192);
        filter.process(test, 10_000L);
        filter.process(silence, 500_000_000L);
        check(Arrays.equals(silence, new byte[192]), "no tail after a break");
        for (int rate : new int[] {8000, 16000, 24000, 48000}) {
            var whole = signal(rate, 900, 384);
            var first = Arrays.copyOfRange(whole, 0, 192);
            var second = Arrays.copyOfRange(whole, 192, 384);
            var stream = new RadioVoice(rate);
            stream.process(first, 0L);
            stream.process(second, 4_000_000L);
            new RadioVoice(rate).process(whole, 0L);
            check(Arrays.equals(first, Arrays.copyOfRange(whole, 0, 192)), "first chunk");
            check(Arrays.equals(second, Arrays.copyOfRange(whole, 192, 384)), "continuous EQ");
        }
        System.out.printf("EQ relative to 1 kHz / 50 Hz %.1f dB / 9 kHz %.1f dB%n", low, high);
    }

    public static void main(String[] args) throws Exception {
        dsp();
        var peer = new VoiceManagerData((short) 7);
        peer.online = true;
        var proximity = new RadioData(20f, 10f, 20f);
        var ham = new RadioData(95200, 6000f, 15f, 10f);
        var walkie = new RadioData(96400, 500f, 10f, 20f);
        peer.radioData.add(proximity);
        peer.radioData.add(ham);
        peer.radioData.add(walkie);
        check(Receiver.eligible(peer) == peer, "idle");
        Receiver.station(95200, 8);
        var filtered = Receiver.eligible(peer);
        check(filtered != peer && filtered.radioData.size() == 2, "foreign host");
        check(filtered.radioData.getFirst() == proximity && filtered.radioData.getLast() == walkie, "other routes");
        check(peer.radioData.size() == 3 && peer.radioData.get(1) == ham, "no game mutation");
        Receiver.station(95200, -1);
        check(Receiver.eligible(peer).radioData.size() == 2, "reserved silence");
        Receiver.station(95200, 7);
        check(Receiver.eligible(peer) == peer, "authorized host");
        Receiver.station(96400, -1);
        check(Receiver.eligible(peer).radioData.getLast() == ham, "multiple devices");
        Receiver.station(96400, -2);
        var tune = new DeviceData();
        tune.setChannelRaw(95200);
        tune.setDeviceVolumeRaw(1f);
        tune.setTurnedOnRaw(true);
        var match = new RadioData(tune, 14f, 20f);
        var manager = VoiceManager.getInstance();
        var buf = MethodHandles.privateLookupIn(VoiceManager.class, MethodHandles.lookup())
            .findVarHandle(VoiceManager.class, "buf", byte[].class);
        byte[] pcm = (byte[]) buf.get(manager);
        var clean = signal(24000, 1000, pcm.length);
        System.arraycopy(clean, 0, pcm, 0, pcm.length);
        for (String reason : new String[]{"proximity", "muted", "volume", "offline", "other", "released", "no match"}) {
            peer.userplaymute = reason.equals("muted");
            peer.online = !reason.equals("offline");
            tune.setDeviceVolumeRaw(reason.equals("volume") ? 0f : 1f);
            Receiver.selected(peer, switch (reason) {
                case "proximity" -> proximity;
                case "no match" -> null;
                default -> match;
            });
            if (reason.equals("released")) Receiver.station(95200, -2);
            Receiver.playback(manager, (short) (reason.equals("other") ? 6 : 7), () -> 24000);
            check(Arrays.equals(clean, pcm), "unmodified " + reason);
            Receiver.station(95200, 7);
        }
        Receiver.selected(peer, match);
        Receiver.playback(manager, (short) 7, () -> 24000);
        check(!Arrays.equals(clean, pcm), "EQ on authorized HAM");
        var after = pcm.clone();
        Receiver.playback(manager, (short) 7, () -> 24000);
        check(Arrays.equals(after, pcm), "one selection per frame");
        Receiver.reset();
        check(Receiver.eligible(peer) == peer, "reset removes filters");
        System.out.println("VoiceManagerData / radio selection / receive-only EQ OK");
    }
}
