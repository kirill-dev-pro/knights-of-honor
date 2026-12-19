//@category KoH
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import java.io.*;

public class Decomp extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        String out = args[0];
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(out), "UTF-8"));
        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        for (int i = 1; i < args.length; i++) {
            Address a = toAddr(Long.parseLong(args[i].replace("0x",""), 16));
            Function f = getFunctionContaining(a);
            if (f == null) { pw.println("// no function at " + a); continue; }
            DecompileResults res = di.decompileFunction(f, 120, monitor);
            pw.println("// ===== " + f.getName() + " @ " + f.getEntryPoint());
            pw.println(res.getDecompiledFunction() == null ? "// failed: " + res.getErrorMessage() : res.getDecompiledFunction().getC());
        }
        pw.close();
    }
}
