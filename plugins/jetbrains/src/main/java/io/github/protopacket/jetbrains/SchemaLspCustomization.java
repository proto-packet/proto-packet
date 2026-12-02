package io.github.protopacket.jetbrains;

import com.intellij.platform.lsp.api.customization.LspCustomization;
import com.intellij.platform.lsp.api.customization.LspFormattingCustomizer;
import com.intellij.platform.lsp.api.customization.LspSemanticTokensCustomizer;
import org.jetbrains.annotations.NotNull;

/** Customizes the language server of the {@code packet} compiler for the schema files. */
final class SchemaLspCustomization extends LspCustomization {

    @Override
    public @NotNull LspFormattingCustomizer getFormattingCustomizer() {
        return new SchemaFormattingSupport();
    }

    @Override
    public @NotNull LspSemanticTokensCustomizer getSemanticTokensCustomizer() {
        return new SchemaSemanticTokensSupport();
    }
}
