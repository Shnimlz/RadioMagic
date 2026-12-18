package radio.magic.broadcasting;

import java.io.IOException;
import java.util.Arrays;

/** Offline test only. Feed a short, 24 kHz mono s16le file via standard input. */
public final class VoicePreview {
    public static void main(String[] args) throws IOException {
        byte[] clip = System.in.readAllBytes();
        if (clip.length == 0 || clip.length % 2 != 0) throw new IOException("Expected PCM16");
        System.out.write(clip);
        System.out.write(new byte[28800]);
        var radio = new RadioVoice(24000);
        for (int i = 0; i < clip.length; i += 192) {
            var block = Arrays.copyOfRange(clip, i, Math.min(i + 192, clip.length));
            radio.process(block, i * 1_000_000_000L / 48000);
            System.out.write(block);
        }
        System.out.flush();
    }
}
