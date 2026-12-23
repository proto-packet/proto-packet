package io.github.protopacket.jetbrains;

import com.intellij.openapi.editor.DefaultLanguageHighlighterColors;
import com.intellij.openapi.editor.colors.TextAttributesKey;
import com.intellij.platform.lsp.api.customization.LspSemanticTokensSupport;
import org.jetbrains.annotations.NotNull;
import org.jetbrains.annotations.Nullable;

import java.util.List;

/**
 * Colors the schema files from the semantic tokens of the language server.
 *
 * <p>The language server colors the keywords, the comments, the strings, the numbers and the names,
 * so the plugin has no grammar of the language. Each standard kind of token has a color, so a
 * new kind the language server sends needs no change of the plugin.
 *
 * <p>A deprecated name is struck through by its diagnostic, not by its color.
 */
final class SchemaSemanticTokensSupport extends LspSemanticTokensSupport {

    /** The modifier of the token of a declaration. */
    private static final String DECLARATION = "declaration";

    /** The modifier of the token of a built-in type. */
    private static final String DEFAULT_LIBRARY = "defaultLibrary";

    @Override
    public @Nullable TextAttributesKey getTextAttributesKey(
            @NotNull String tokenType,
            @NotNull List<String> modifiers
    ) {
        boolean isDeclaration = modifiers.contains(DECLARATION);
        return switch (tokenType) {
            case "keyword", "modifier" -> DefaultLanguageHighlighterColors.KEYWORD;
            case "comment" -> DefaultLanguageHighlighterColors.LINE_COMMENT;
            case "string", "regexp" -> DefaultLanguageHighlighterColors.STRING;
            case "number" -> DefaultLanguageHighlighterColors.NUMBER;
            case "operator" -> DefaultLanguageHighlighterColors.OPERATION_SIGN;
            case "namespace" -> DefaultLanguageHighlighterColors.IDENTIFIER;
            case "type" -> modifiers.contains(DEFAULT_LIBRARY)
                    ? DefaultLanguageHighlighterColors.KEYWORD
                    : DefaultLanguageHighlighterColors.CLASS_REFERENCE;
            case "class", "enum", "struct" -> isDeclaration
                    ? DefaultLanguageHighlighterColors.CLASS_NAME
                    : DefaultLanguageHighlighterColors.CLASS_REFERENCE;
            case "interface" -> DefaultLanguageHighlighterColors.INTERFACE_NAME;
            case "typeParameter" -> DefaultLanguageHighlighterColors.CLASS_REFERENCE;
            case "property", "event" -> DefaultLanguageHighlighterColors.INSTANCE_FIELD;
            case "enumMember" -> DefaultLanguageHighlighterColors.STATIC_FIELD;
            case "parameter" -> DefaultLanguageHighlighterColors.PARAMETER;
            case "variable" -> DefaultLanguageHighlighterColors.LOCAL_VARIABLE;
            case "method", "function" -> isDeclaration
                    ? DefaultLanguageHighlighterColors.FUNCTION_DECLARATION
                    : DefaultLanguageHighlighterColors.FUNCTION_CALL;
            case "decorator", "macro" -> DefaultLanguageHighlighterColors.METADATA;
            case "label" -> DefaultLanguageHighlighterColors.LABEL;
            default -> null;
        };
    }
}
