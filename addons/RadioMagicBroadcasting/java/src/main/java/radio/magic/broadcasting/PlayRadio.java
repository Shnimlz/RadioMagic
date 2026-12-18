package radio.magic.broadcasting;

import me.zed_0xff.zombie_buddy.Patch;
import zombie.core.raknet.VoiceManager;

@Patch(className = "zombie.core.raknet.VoiceManager", methodName = "getUserPlaySound", warmUp = true)
public final class PlayRadio {
    @Patch.OnEnter
    public static void enter(@Patch.This VoiceManager manager, @Patch.Argument(0) short speaker) {
        Receiver.playback(manager, speaker);
    }
}
