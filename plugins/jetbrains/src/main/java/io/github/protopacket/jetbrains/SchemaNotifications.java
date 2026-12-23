package io.github.protopacket.jetbrains;

import com.intellij.notification.NotificationAction;
import com.intellij.notification.NotificationGroupManager;
import com.intellij.notification.NotificationType;
import com.intellij.openapi.options.ShowSettingsUtil;
import com.intellij.openapi.project.Project;
import com.intellij.openapi.util.Key;
import org.jetbrains.annotations.NotNull;

/** The notifications of the plugin. */
final class SchemaNotifications {

    /** The ID of the notification group, in {@code plugin.xml}. */
    private static final String GROUP = "ProtoPacket";

    /** Marks a project that was told the compiler isn't found. */
    private static final Key<Boolean> IS_TOLD = Key.create("protopacket.compiler.not.found");

    private SchemaNotifications() {
    }

    /**
     * Tells the {@code project} that the compiler isn't found, and how to install it.
     *
     * <p>A project is told once, until the settings change. (see {@link #forget})
     */
    static void compilerNotFound(@NotNull Project project) {
        if (Boolean.TRUE.equals(project.getUserData(IS_TOLD))) {
            return;
        }
        project.putUserData(IS_TOLD, true);
        String content = "Install the <code>packet</code> compiler with <code>"
                + SchemaCompiler.INSTALL_COMMAND
                + "</code>, or set its path, to check & format the schema files.";
        NotificationGroupManager.getInstance()
                .getNotificationGroup(GROUP)
                .createNotification("ProtoPacket compiler not found", content, NotificationType.WARNING)
                .addAction(NotificationAction.createSimpleExpiring("Set path", () -> ShowSettingsUtil
                        .getInstance()
                        .showSettingsDialog(project, SchemaConfigurable.class)))
                .notify(project);
    }

    /** Forgets that the {@code project} was told the compiler isn't found. */
    static void forget(@NotNull Project project) {
        project.putUserData(IS_TOLD, null);
    }
}
