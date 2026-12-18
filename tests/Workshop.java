import zombie.core.znet.SteamWorkshopItem;
import java.nio.file.Path;

class Workshop {
    public static void main(String[] args) throws Exception {
        for (String dir : args) {
            var folder = Path.of(dir).toAbsolutePath();
            zombie.ZomboidFileSystem.instance.setCacheDir(folder.getParent().getParent().toString());
            var item = new SteamWorkshopItem(folder.toString());
            if (!item.readWorkshopTxt() || !"private".equals(item.getVisibility()))
                throw new AssertionError("Expected private workshop.txt");
            var preview = item.validatePreviewImage(folder.resolve("preview.png"));
            var contents = item.validateContents();
            if (preview != null || contents != null) throw new AssertionError(preview + " / " + contents);
            System.out.println("OK " + item.getTitle());
        }
    }
}
