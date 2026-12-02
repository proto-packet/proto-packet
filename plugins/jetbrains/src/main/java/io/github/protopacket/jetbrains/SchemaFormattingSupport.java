package io.github.protopacket.jetbrains;

import com.intellij.openapi.vfs.VirtualFile;
import com.intellij.platform.lsp.api.customization.LspFormattingSupport;
import org.jetbrains.annotations.NotNull;

/**
 * Formats the schema files with the language server.
 *
 * <p>The IDE formats a file with its own formatter by default when it has one, which a file of a
 * TextMate bundle has. That formatter doesn't know the syntax of schema files.
 */
final class SchemaFormattingSupport extends LspFormattingSupport {

    @Override
    public boolean shouldFormatThisFileExclusivelyByServer(
            @NotNull VirtualFile file,
            boolean ideCanFormatThisFileItself,
            boolean serverExplicitlyWantsToFormatThisFile
    ) {
        return SchemaFiles.isSchemaFile(file);
    }
}
