import java.util.ArrayList;
import java.util.List;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.regex.Pattern;
import zombie.ZomboidFileSystem;
import zombie.core.Core;
import zombie.core.Languages;
import zombie.core.Translator;

class TranslationTest {
    public static void main(String[] args) throws Exception {
        var fs = ZomboidFileSystem.instance;
        fs.setCacheDir(args[0]);
        fs.init();
        fs.loadMods(new ArrayList<>(List.of("RadioMagicBroadcasting")));
        Languages.instance.init();
        var base = Path.of(args[0], "mods/RadioMagicBroadcasting/42/media/lua/shared/Translate");
        var keys = new ArrayList<String>();
        for (var locale : List.of("EN", "ES")) {
            Core.getInstance().setOptionLanguageName(locale);
            Translator.loadFiles();
            var rows = Pattern.compile("\"(UI_RMBroadcast_\\w+)\"\\s*:\\s*\"([^\"]+)\"")
                .matcher(Files.readString(base.resolve(locale).resolve("UI.json")));
            var found = new ArrayList<String>();
            while (rows.find()) {
                var key = rows.group(1);
                if (!Translator.getText(key).equals(rows.group(2))) throw new AssertionError(key + " " + locale);
                found.add(key);
            }
            if (keys.isEmpty()) keys.addAll(found);
            if (found.size() < 25 || !keys.equals(found)) throw new AssertionError("inconsistent EN and ES");
            var free = Translator.getText("UI_RMBroadcast_Free");
            System.out.println(locale + " " + found.size() + " strings / " + free);
            if (!free.equals(locale.equals("EN") ? "Free frequency" : "Frecuencia libre")) {
                throw new AssertionError("missing translation for " + locale);
            }
        }
    }
}
