package io.github.protopacket.jetbrains;

import com.intellij.openapi.extensions.PluginAware;
import com.intellij.openapi.extensions.PluginDescriptor;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.plugins.textmate.api.TextMateBundleProvider;

import java.nio.file.Files;
import java.nio.file.Path;
import java.util.List;

/**
 * Provides the TextMate bundle of schema files, with their comments and their brackets.
 *
 * <p>The bundle is the {@code textmate} folder of the installed plugin, since the IDE reads a
 * bundle from a folder and not from a jar. The IDE gives the provider the plugin's descriptor,
 * which has the plugin's folder.
 */
public final class SchemaBundleProvider implements TextMateBundleProvider, PluginAware {

    /** The name of the bundle in the settings of the IDE. */
    private static final String BUNDLE_NAME = "ProtoPacket";

    /** The folder of the bundle in the folder of the plugin. */
    private static final String BUNDLE_FOLDER = "textmate";

    /** The descriptor of this plugin, which the IDE sets. */
    private PluginDescriptor plugin;

    @Override
    public void setPluginDescriptor(@NotNull PluginDescriptor pluginDescriptor) {
        plugin = pluginDescriptor;
    }

    @Override
    public @NotNull List<PluginBundle> getBundles() {
        if (plugin == null) {
            return List.of();
        }
        Path bundle = plugin.getPluginPath().resolve(BUNDLE_FOLDER);
        if (!Files.isDirectory(bundle)) {
            return List.of();
        }
        return List.of(new PluginBundle(BUNDLE_NAME, bundle));
    }
}
