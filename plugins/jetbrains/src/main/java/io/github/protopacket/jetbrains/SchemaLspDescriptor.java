package io.github.protopacket.jetbrains;

import com.intellij.execution.configurations.GeneralCommandLine;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.platform.lsp.api.ProjectWideLspClientDescriptor;
import com.intellij.platform.lsp.api.customization.LspCustomization;
import com.intellij.util.EnvironmentUtil;
import org.jetbrains.annotations.NotNull;

import java.io.File;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;

/**
 * Describes the language server of the {@code packet} compiler for the schema files of a project.
 *
 * <p>The compiler is found on the {@code PATH}, or in the folder that {@code cargo install} puts
 * it in. The IDE reports the server as failed if the compiler isn't installed.
 *
 * <p>The plugin only starts the compiler, so a new version of the compiler needs no new plugin.
 */
final class SchemaLspDescriptor extends ProjectWideLspClientDescriptor {

    /** The name of the language server in the IDE. */
    private static final String NAME = "ProtoPacket";

    /** The names of the compiler's executable, on Unix & on Windows. */
    private static final List<String> COMPILERS = List.of("packet", "packet.exe");

    /** The command of the compiler that runs the language server. */
    private static final String COMMAND = "lsp";

    SchemaLspDescriptor(@NotNull Project project) {
        super(project, NAME);
    }

    @Override
    public boolean isSupportedFile(@NotNull VirtualFile file) {
        return SchemaFiles.isSchemaFile(file);
    }

    @Override
    public @NotNull GeneralCommandLine createCommandLine() {
        return new GeneralCommandLine(compilerPath(), COMMAND);
    }

    @Override
    public @NotNull LspCustomization getLspCustomization() {
        return new SchemaLspCustomization();
    }

    /** Gets the path of the compiler, or its name if it isn't found. */
    private static @NotNull String compilerPath() {
        List<Path> folders = new ArrayList<>();
        String path = EnvironmentUtil.getValue("PATH");
        if (path != null) {
            for (String folder : path.split(File.pathSeparator)) {
                if (!folder.isEmpty()) {
                    folders.add(Path.of(folder));
                }
            }
        }
        folders.add(Path.of(System.getProperty("user.home"), ".cargo", "bin"));
        for (Path folder : folders) {
            for (String compiler : COMPILERS) {
                Path candidate = folder.resolve(compiler);
                if (Files.isExecutable(candidate)) {
                    return candidate.toString();
                }
            }
        }
        return COMPILERS.getFirst();
    }
}
