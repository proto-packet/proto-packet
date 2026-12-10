package io.github.protopacket.jetbrains;

import com.intellij.openapi.application.ApplicationManager;
import com.intellij.openapi.components.PersistentStateComponent;
import com.intellij.openapi.components.Service;
import com.intellij.openapi.components.State;
import com.intellij.openapi.components.Storage;
import org.jetbrains.annotations.NotNull;

/** The settings of the plugin, which are those of the IDE and not of a project. */
@Service(Service.Level.APP)
@State(name = "ProtoPacketSettings", storages = @Storage("protopacket.xml"))
public final class SchemaSettings implements PersistentStateComponent<SchemaSettings.Values> {

    /** The values of the settings, as the IDE stores them. */
    public static final class Values {

        /** The path of the {@code packet} compiler, or empty to find it. */
        public String compilerPath = "";
    }

    private Values values = new Values();

    /** Gets the settings. */
    static @NotNull SchemaSettings getInstance() {
        return ApplicationManager.getApplication().getService(SchemaSettings.class);
    }

    @Override
    public @NotNull Values getState() {
        return values;
    }

    @Override
    public void loadState(@NotNull Values state) {
        values = state;
    }

    /** Gets the path of the compiler, or empty to find it. */
    @NotNull String compilerPath() {
        return values.compilerPath == null ? "" : values.compilerPath;
    }

    /** Sets the path of the compiler to the {@code path}, or to empty to find it. */
    void setCompilerPath(@NotNull String path) {
        values.compilerPath = path;
    }
}
