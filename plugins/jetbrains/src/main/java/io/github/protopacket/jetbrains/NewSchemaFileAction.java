package io.github.protopacket.jetbrains;

import com.intellij.ide.actions.CreateFileFromTemplateAction;
import com.intellij.ide.actions.CreateFileFromTemplateDialog;
import com.intellij.openapi.project.DumbAware;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.ui.InputValidatorEx;
import com.intellij.psi.PsiDirectory;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import java.util.regex.Pattern;

/**
 * Creates a schema file, in {@code File | New}.
 *
 * <p>The name of a schema file is a mod name, and a name with a {@code /} creates its folders.
 * (ex: {@code shapes/lines})
 */
public final class NewSchemaFileAction extends CreateFileFromTemplateAction implements DumbAware {

    /** The name of the file template, in {@code fileTemplates/internal}. */
    private static final String TEMPLATE = "ProtoPacket Schema File";

    /** A mod name: letters and digits, from a lowercase letter, with single inner underscores. */
    private static final Pattern MOD_NAME = Pattern.compile("[a-z][a-zA-Z0-9]*(_[a-zA-Z0-9]+)*");

    @Override
    protected void buildDialog(
            @NotNull Project project,
            @NotNull PsiDirectory directory,
            @NotNull CreateFileFromTemplateDialog.Builder builder
    ) {
        builder.setTitle("New ProtoPacket Schema File")
                .addKind("Schema file", SchemaIcons.FILE, TEMPLATE)
                .setValidator(new ModPathValidator());
    }

    @Override
    protected @NotNull String getActionName(
            @Nullable PsiDirectory directory,
            @NotNull String newName,
            @Nullable String templateName
    ) {
        return "Create ProtoPacket schema file " + newName;
    }

    /** Checks that a name is a path of mod names, with or without the extension. */
    private static final class ModPathValidator implements InputValidatorEx {

        @Override
        public boolean checkInput(@NotNull String inputString) {
            return getErrorText(inputString) == null;
        }

        @Override
        public boolean canClose(@NotNull String inputString) {
            return checkInput(inputString);
        }

        @Override
        public @Nullable String getErrorText(@NotNull String inputString) {
            String path = inputString.endsWith(".pps")
                    ? inputString.substring(0, inputString.length() - ".pps".length())
                    : inputString;
            for (String name : path.split("/", -1)) {
                if (!MOD_NAME.matcher(name).matches()) {
                    return "A mod name has letters & digits, starts with a lowercase letter, "
                            + "& has no leading, trailing or double _";
                }
            }
            return null;
        }
    }
}
