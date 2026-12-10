package io.github.protopacket.jetbrains;

import com.intellij.openapi.fileChooser.FileChooserDescriptorFactory;
import com.intellij.openapi.options.Configurable;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.project.ProjectManager;
import com.intellij.openapi.ui.TextFieldWithBrowseButton;
import com.intellij.platform.lsp.api.LspClientManager;
import com.intellij.util.ui.FormBuilder;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import javax.swing.JComponent;
import javax.swing.JPanel;

/**
 * The settings page of the plugin, in {@code Settings | Languages & Frameworks | ProtoPacket}.
 *
 * <p>A new path restarts the language server of each open project.
 */
public final class SchemaConfigurable implements Configurable {

    /** The field of the path of the compiler, while the page is shown. */
    private @Nullable TextFieldWithBrowseButton compilerPath;

    @Override
    public String getDisplayName() {
        return "ProtoPacket";
    }

    @Override
    public @NotNull JComponent createComponent() {
        TextFieldWithBrowseButton field = new TextFieldWithBrowseButton();
        field.addBrowseFolderListener(
                null,
                FileChooserDescriptorFactory.singleFile().withTitle("ProtoPacket Compiler"));
        compilerPath = field;
        return FormBuilder.createFormBuilder()
                .addLabeledComponent("Compiler:", field)
                .addTooltip("The packet executable. Empty finds it on the PATH or in ~/.cargo/bin.")
                .addComponentFillVertically(new JPanel(), 0)
                .getPanel();
    }

    @Override
    public boolean isModified() {
        return compilerPath != null
                && !compilerPath.getText().trim().equals(SchemaSettings.getInstance().compilerPath());
    }

    @Override
    public void apply() {
        if (compilerPath == null) {
            return;
        }
        SchemaSettings.getInstance().setCompilerPath(compilerPath.getText().trim());
        for (Project project : ProjectManager.getInstance().getOpenProjects()) {
            SchemaNotifications.forget(project);
            LspClientManager.getInstance(project).stopAndRestartClientsIfNeeded(SchemaLspProvider.class);
        }
    }

    @Override
    public void reset() {
        if (compilerPath != null) {
            compilerPath.setText(SchemaSettings.getInstance().compilerPath());
        }
    }

    @Override
    public void disposeUIResources() {
        compilerPath = null;
    }
}
