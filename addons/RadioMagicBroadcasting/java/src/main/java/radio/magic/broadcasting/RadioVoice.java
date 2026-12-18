package radio.magic.broadcasting;

/** Mono, signed 16-bit little-endian receiver EQ. Only the filter history survives a frame. */
final class RadioVoice {
    private final Biquad highPass;
    private final Biquad lowPass;
    private final double attack;
    private final double release;
    private double envelope;
    private long previous;

    RadioVoice(int rate) {
        if (rate < 8000 || rate > 96000) throw new IllegalArgumentException("Unsupported voice rate");
        highPass = new Biquad(rate, 185, true);
        lowPass = new Biquad(rate, Math.min(4100, rate * 0.41), false);
        attack = 1 - Math.exp(-1 / (rate * 0.004));
        release = 1 - Math.exp(-1 / (rate * 0.105));
    }

    void process(byte[] data, long nowNanos) {
        if (nowNanos - previous > 300_000_000L) {
            highPass.reset();
            lowPass.reset();
            envelope = 0;
        }
        previous = nowNanos;
        for (int i = 0; i + 1 < data.length; i += 2) {
            int sample = (data[i] & 255) | (data[i + 1] << 8);
            double voice = lowPass.apply(highPass.apply(sample / 32768.0));
            double magnitude = Math.abs(voice);
            envelope += (magnitude > envelope ? attack : release) * (magnitude - envelope);
            // Moderate compression and a soft ceiling for transients. Silence stays silent.
            double x = voice * 1.65 / (1 + 1.9 * envelope);
            double limited = x / Math.sqrt(1 + x * x);
            int pcm = (int) Math.round(31500 * limited);
            data[i] = (byte) pcm;
            data[i + 1] = (byte) (pcm >> 8);
        }
    }

    private static final class Biquad {
        private final double b0, b1, a1, a2;
        private double z1, z2;

        Biquad(int rate, double frequency, boolean high) {
            double w = 2 * Math.PI * frequency / rate;
            double cos = Math.cos(w);
            double alpha = Math.sin(w) / Math.sqrt(2);
            b0 = (1 + (high ? cos : -cos)) / (2 * (1 + alpha));
            b1 = (high ? -2 : 2) * b0;
            a1 = -2 * cos / (1 + alpha);
            a2 = (1 - alpha) / (1 + alpha);
        }

        double apply(double x) {
            double y = b0 * x + z1;
            z1 = b1 * x - a1 * y + z2;
            z2 = b0 * x - a2 * y;
            return y;
        }

        void reset() { z1 = z2 = 0; }
    }
}
