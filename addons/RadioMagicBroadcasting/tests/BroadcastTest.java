import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.file.Files;
import java.nio.file.Path;
import se.krka.kahlua.j2se.J2SEPlatform;
import se.krka.kahlua.luaj.compiler.LuaCompiler;
import se.krka.kahlua.vm.JavaFunction;
import se.krka.kahlua.vm.KahluaTable;
import se.krka.kahlua.vm.KahluaThread;
import zombie.core.network.ByteBufferReader;
import zombie.core.network.ByteBufferWriter;
import zombie.network.TableNetworkUtils;

// Run the same server and client Lua as the distribution, with real Kahlua and PZ packet tables.
final class BroadcastTest {
    private final J2SEPlatform platform = J2SEPlatform.getInstance();
    private final KahluaTable env = platform.newEnvironment();
    private final KahluaThread thread = new KahluaThread(System.out, platform, env);
    private final ByteBuffer buffer = ByteBuffer.allocate(65536);
    private int packets, maxPacket;

    private void run(Path path) {
        try (var stream = Files.newInputStream(path)) {
            var code = LuaCompiler.loadis(stream, path.getFileName().toString(), env);
            var result = thread.pcall(code, new Object[0]);
            if (!Boolean.TRUE.equals(result[0])) {
                throw new AssertionError(path + " " + result[1] + "\n" + result[2]);
            }
        } catch (IOException e) {
            throw new IllegalStateException(path.toString(), e);
        }
    }

    private KahluaTable roundTrip(KahluaTable args) {
        try {
            buffer.clear();
            TableNetworkUtils.save(args, new ByteBufferWriter(buffer));
            buffer.flip();
            maxPacket = Math.max(maxPacket, buffer.remaining());
            if (buffer.remaining() > 1200) throw new AssertionError("Large station packet table " + buffer.remaining());
            packets++;
            var result = platform.newTable();
            TableNetworkUtils.load(result, new ByteBufferReader(buffer));
            return result;
        } catch (Exception e) {
            throw new IllegalStateException("PZ packet table failed", e);
        }
    }

    private void test(Path addon) {
        env.rawset("reloadData", (JavaFunction) (frame, n) -> {
            try {
                buffer.clear();
                ((KahluaTable) frame.get(0)).save(buffer);
                buffer.flip();
                var restored = platform.newTable();
                restored.load(buffer, zombie.iso.IsoWorld.WorldVersion);
                return frame.push(restored);
            } catch (IOException e) {
                throw new IllegalStateException("GlobalModData serialization", e);
            }
        });
        env.rawset("loadMod", (JavaFunction) (frame, n) -> {
            run(addon.resolve("mods/RadioMagicBroadcasting/42/media/lua").resolve((String) frame.get(0)));
            return 0;
        });
        env.rawset("loadGame", (JavaFunction) (frame, n) -> {
            run(Path.of("media/lua/client/RadioCom/RadioWindowModules", (String) frame.get(0)));
            return 0;
        });
        env.rawset("wire", (JavaFunction) (frame, n) -> frame.push(roundTrip((KahluaTable) frame.get(0))));
        run(addon.resolve("tests/broadcast.lua"));
        System.out.printf("Kahlua OK / %d packet tables / largest %d bytes%n", packets, maxPacket);
    }

    public static void main(String[] args) {
        new BroadcastTest().test(Path.of(args[0]));
    }
}
