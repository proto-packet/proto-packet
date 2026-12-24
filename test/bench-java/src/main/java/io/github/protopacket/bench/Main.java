package io.github.protopacket.bench;

import io.github.protopacket.bench.cases.Case;
import io.github.protopacket.bench.cases.CaseName;

import java.io.IOException;
import java.util.Arrays;
import java.util.Locale;

/** Measures the speed and the size of the generated Java code. (see the {@code README.md}) */
public final class Main {

    private Main() {}

    /**
     * Runs the benchmarks with the arguments of JMH, or checks every case with {@code --check}.
     *
     * @param args the arguments
     * @throws IOException if JMH can't write its report
     */
    public static void main(String[] args) throws IOException {
        if (Arrays.equals(args, new String[] {"--check"})) {
            check();
        } else {
            org.openjdk.jmh.Main.main(args);
        }
    }

    /** Checks every case, and prints the size of each. */
    private static void check() {
        System.out.println("| case | bytes | JSON bytes |");
        System.out.println("|---|---:|---:|");
        for (CaseName name : CaseName.values()) {
            Case<?, ?, ?> checked = name.create();
            System.out.println(
                    String.format(
                            Locale.ROOT,
                            "| %s | %,d | %,d |",
                            name,
                            checked.size(),
                            checked.jsonSize()));
        }
    }
}
