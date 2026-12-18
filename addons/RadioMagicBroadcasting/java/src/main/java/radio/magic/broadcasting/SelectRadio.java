package radio.magic.broadcasting;

import me.zed_0xff.zombie_buddy.Patch;
import zombie.core.raknet.VoiceManagerData;

@Patch(className = "zombie.core.raknet.VoiceManager", methodName = "checkForNearbyRadios", warmUp = true)
public final class SelectRadio {
    @Patch.OnEnter
    public static void enter(@Patch.Argument(value = 0, readOnly = false) VoiceManagerData sender) {
        sender = Receiver.eligible(sender);
    }

    @Patch.OnExit
    public static void exit(@Patch.Argument(0) VoiceManagerData sender,
                            @Patch.Return VoiceManagerData.RadioData match) {
        Receiver.selected(sender, match);
    }
}
