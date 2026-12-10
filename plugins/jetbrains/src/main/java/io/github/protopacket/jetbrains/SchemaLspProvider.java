package io.github.protopacket.jetbrains;

import com.intellij.openapi.project.Project;
import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.platform.lsp.api.LspIntegrationProvider;
import org.jetbrains.annotations.NotNull;

import java.nio.file.Path;
import java.util.Optional;

/**
 * Starts the language server of the {@code packet} compiler when a schema file is opened.
 *
 * <p>Without the compiler, the project is told how to install it, once. (see {@link
 * SchemaNotifications})
 */
public final class SchemaLspProvider implements LspIntegrationProvider {

    @Override
    public void fileOpened(
            @NotNull Project project,
            @NotNull VirtualFile file,
            @NotNull LspClientStarter clientStarter
    ) {
        if (!SchemaFiles.isSchemaFile(file)) {
            return;
        }
        Optional<Path> compiler = SchemaCompiler.find();
        if (compiler.isPresent()) {
            clientStarter.ensureClientStarted(new SchemaLspDescriptor(project, compiler.get()));
        } else {
            SchemaNotifications.compilerNotFound(project);
        }
    }
}
