//@category KoH
import ghidra.app.script.GhidraScript;
import ghidra.app.decompiler.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.address.*;
import java.io.*;
import java.nio.file.*;

/** Как Decomp, но адреса берёт из файла и создаёт функцию, если автоанализ её не нашёл (виртуальные методы). */
public class DecompNew extends GhidraScript {
    @Override
    public void run() throws Exception {
        String[] args = getScriptArgs();
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(args[0]), "UTF-8"));
        DecompInterface di = new DecompInterface();
        di.openProgram(currentProgram);
        for (String s : Files.readAllLines(Paths.get(args[1]))) {
            if (s.trim().isEmpty()) continue;
            Address a = toAddr(Long.parseLong(s.trim(), 16));
            Function f = getFunctionAt(a);
            if (f == null) { disassemble(a); f = createFunction(a, "FUN_00" + s.trim()); }
            if (f == null) { pw.println("// no function at " + a); continue; }
            DecompileResults res = di.decompileFunction(f, 120, monitor);
            pw.println("// ===== " + f.getName() + " @ " + f.getEntryPoint());
            pw.println(res.getDecompiledFunction() == null ? "// failed: " + res.getErrorMessage() : res.getDecompiledFunction().getC());
        }
        pw.close();
    }
}
