package io.github.protopacket.jetbrains;

import com.intellij.execution.configurations.GeneralCommandLine;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.platform.lsp.api.ProjectWideLspClientDescriptor;
import com.intellij.platform.lsp.api.customization.LspCustomization;
import org.jetbrains.annotations.NotNull;

import java.nio.file.Path;

/**
 * Describes the language server of the {@code packet} compiler for the schema files of a project.
 *
 * <p>The plugin only starts the compiler, so a new version of the compiler needs no new plugin.
 */
final class SchemaLspDescriptor extends ProjectWideLspClientDescriptor {

    /** The name of the language server in the IDE. */
    private static final String NAME = "ProtoPacket";

    /** The command of the compiler that runs the language server. */
    private static final String COMMAND = "lsp";

    /** The path of the compiler. */
    private final Path compiler;

    SchemaLspDescriptor(@NotNull Project project, @NotNull Path compiler) {
        super(project, NAME);
        this.compiler = compiler;
    }

    @Override
    public boolean isSupportedFile(@NotNull VirtualFile file) {
        return SchemaFiles.isSchemaFile(file);
    }

    @Override
    public @NotNull GeneralCommandLine createCommandLine() {
        return new GeneralCommandLine(compiler.toString(), COMMAND);
    }

    @Override
    public @NotNull LspCustomization getLspCustomization() {
        return new SchemaLspCustomization();
    }
}
