package io.github.protopacket.jetbrains;

import com.intellij.util.EnvironmentUtil;
import org.jetbrains.annotations.NotNull;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.InvalidPathException;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.Optional;

/**
 * Finds the {@code packet} compiler, which runs the language server.
 *
 * <p>The compiler is at the path of the settings, or else on the {@code PATH}, or in the folder
 * that {@code cargo install} puts it in.
 */
final class SchemaCompiler {

    /** The names of the compiler's executable, on Unix and on Windows. */
    private static final List<String> NAMES = List.of("packet", "packet.exe");

    /** The command that installs the compiler. */
    static final String INSTALL_COMMAND = "cargo install proto-packet-cli";

    private SchemaCompiler() {
    }

    /** Finds the path of the compiler, which is empty if it isn't installed. */
    static @NotNull Optional<Path> find() {
        String configured = SchemaSettings.getInstance().compilerPath().trim();
        if (!configured.isEmpty()) {
            return executable(configured);
        }
        for (Path folder : folders()) {
            for (String name : NAMES) {
                Path candidate = folder.resolve(name);
                if (Files.isExecutable(candidate)) {
                    return Optional.of(candidate);
                }
            }
        }
        return Optional.empty();
    }

    /** Gets the file at the {@code path} if it can be run. */
    private static @NotNull Optional<Path> executable(@NotNull String path) {
        try {
            Path file = Path.of(path);
            return Files.isRegularFile(file) && Files.isExecutable(file)
                    ? Optional.of(file)
                    : Optional.empty();
        } catch (InvalidPathException e) {
            return Optional.empty();
        }
    }

    /** Gets the folders of the {@code PATH}, then the folder of {@code cargo install}. */
    private static @NotNull List<Path> folders() {
        List<Path> folders = new ArrayList<>();
        String path = EnvironmentUtil.getValue("PATH");
        if (path != null) {
            for (String folder : path.split(File.pathSeparator)) {
                if (!folder.isEmpty()) {
                    try {
                        folders.add(Path.of(folder));
                    } catch (InvalidPathException ignored) {
                        // a folder that isn't a path has no compiler
                    }
                }
            }
        }
        folders.add(Path.of(System.getProperty("user.home"), ".cargo", "bin"));
        return folders;
    }
}
