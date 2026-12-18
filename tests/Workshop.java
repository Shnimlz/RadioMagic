import zombie.core.znet.SteamWorkshopItem;
import java.nio.file.Path;

class Workshop {
    public static void main(String[] args) throws Exception {
        for (String dir : args) {
            var folder = Path.of(dir).toAbsolutePath();
            zombie.ZomboidFileSystem.instance.setCacheDir(folder.getParent().getParent().toString());
            var item = new SteamWorkshopItem(folder.toString());
            if (!item.readWorkshopTxt() || !System.getProperty("expectedVisibility", "private").equals(item.getVisibility()))
                throw new AssertionError("Unexpected Workshop visibility");
            var preview = item.validatePreviewImage(folder.resolve("preview.png"));
            var contents = item.validateContents();
            if (preview != null || contents != null) throw new AssertionError(preview + " / " + contents);
            System.out.println("OK " + item.getTitle());
        }
    }
}
