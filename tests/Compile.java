import java.io.FileInputStream;
import se.krka.kahlua.luaj.compiler.LuaCompiler;

class Compile {
    public static void main(String[] args) throws Exception {
        for (String file : args) {
            try (var stream = new FileInputStream(file)) {
                LuaCompiler.loadis(stream, file, null);
                System.out.println("OK " + file);
            }
        }
    }
}
