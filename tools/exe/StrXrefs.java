//@category KoH
import ghidra.app.script.GhidraScript;
import ghidra.program.model.address.*;
import ghidra.program.model.listing.*;
import ghidra.program.model.symbol.*;
import java.io.*;
import java.util.*;

public class StrXrefs extends GhidraScript {
    @Override
    public void run() throws Exception {
        String in = getScriptArgs()[0];
        String out = getScriptArgs()[1];
        BufferedReader br = new BufferedReader(new InputStreamReader(new FileInputStream(in), "UTF-8"));
        PrintWriter pw = new PrintWriter(new OutputStreamWriter(new FileOutputStream(out), "UTF-8"));
        String line;
        ReferenceManager rm = currentProgram.getReferenceManager();
        FunctionManager fm = currentProgram.getFunctionManager();
        while ((line = br.readLine()) != null) {
            String[] parts = line.split("\t", 2);
            if (parts.length < 2) continue;
            Address a = toAddr(Long.parseLong(parts[0].replace("0x",""), 16));
            StringBuilder sb = new StringBuilder();
            for (Reference r : rm.getReferencesTo(a)) {
                Address from = r.getFromAddress();
                Function f = fm.getFunctionContaining(from);
                sb.append(" ").append(from).append("@").append(f == null ? "?" : f.getName() + "/" + f.getEntryPoint());
            }
            pw.println(parts[0] + "\t" + parts[1] + "\t" + sb.toString());
        }
        pw.close();
        println("done");
    }
}
