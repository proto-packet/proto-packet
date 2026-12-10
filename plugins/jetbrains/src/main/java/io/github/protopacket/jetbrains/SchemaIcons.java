package io.github.protopacket.jetbrains;

import com.intellij.openapi.util.IconLoader;

import javax.swing.Icon;

/** The icons of the plugin. */
public final class SchemaIcons {

    /** The icon of a schema file, which is the mark of ProtoPacket. */
    public static final Icon FILE = IconLoader.getIcon("/icons/schemaFile.svg", SchemaIcons.class);

    private SchemaIcons() {
    }
}
