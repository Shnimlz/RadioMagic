import java.nio.file.*;
import java.util.List;
import zombie.sandbox.CustomSandboxOptions;

class Sandbox {
    public static void main(String[] args) throws Exception {
        var options = new CustomSandboxOptions();
        var parse = options.getClass().getDeclaredMethod("parse", String.class);
        parse.setAccessible(true);
        for (String path : args) parse.invoke(options, Files.readString(Path.of(path)));
        var field = options.getClass().getDeclaredField("options");
        field.setAccessible(true);
        var entries = (List<?>) field.get(options);
        if (entries.size() != 5 || args.length == 0) throw new AssertionError(entries);
        for (var entry : entries) {
            var cls = entry.getClass();
            var id = (String) cls.getField("id").get(entry);
            var value = cls.getField("defaultValue").get(entry);
            boolean ok = switch (id) {
                case "RadioMagic.LowCPU" -> Boolean.TRUE.equals(value);
                case "RadioMagic.Preset" -> cls.getField("numValues").getInt(entry) == 6 && value.equals(4);
                case "RadioMagic.ZombieAttraction" -> Boolean.TRUE.equals(value);
                case "RadioMagic.ZombieDestroyVehicles" -> Boolean.FALSE.equals(value);
                case "RadioMagic.ZombieDestroyRadios" -> Boolean.FALSE.equals(value);
                default -> false;
            };
            if (!ok) throw new AssertionError(id);
            System.out.println(id + " = " + value);
        }
    }
}
