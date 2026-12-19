//@category KoH
import ghidra.app.script.GhidraScript;
import ghidra.app.util.exporter.CppExporter;
import java.io.File;

public class ExportAll extends GhidraScript {
    @Override
    public void run() throws Exception {
        String out = getScriptArgs()[0];
        CppExporter exp = new CppExporter();
        exp.export(new File(out), currentProgram, null, monitor);
        println("exported to " + out);
    }
}
