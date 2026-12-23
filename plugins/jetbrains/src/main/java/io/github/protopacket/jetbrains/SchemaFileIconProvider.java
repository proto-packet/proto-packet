package io.github.protopacket.jetbrains;

import com.intellij.ide.FileIconProvider;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.vfs.VirtualFile;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import javax.swing.Icon;

/**
 * Gives the schema files their icon.
 *
 * <p>A schema file is a file of the TextMate bundle, which gives it its comments and its brackets,
 * so the icon is given here and not by a file type of its own.
 */
public final class SchemaFileIconProvider implements FileIconProvider {

    @Override
    public @Nullable Icon getIcon(@NotNull VirtualFile file, int flags, @Nullable Project project) {
        return SchemaFiles.isSchemaFile(file) ? SchemaIcons.FILE : null;
    }
}
