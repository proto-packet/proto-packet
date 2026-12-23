# proto-packet-lsp

This library provides the ProtoPacket language server.

It reports the errors of each open schema file and of its project as the file is edited, formats an
open schema file, and outlines its types. It goes to the declaration of the type a name names, shows
the declaration when the name is hovered, finds the names that name a type, renames a type in each
schema file of its project, and completes the names of types and imports, also in a file with
errors. It renames a field, a case, a call or a sub-service, fixes a typo of a built-in type,
imports an unknown type that the project declares, removes an unused import, adds the next tag
number to a message field or a case without one, organizes the imports of a file (removes the unused
ones and sorts the rest), and finds the types of the projects of the open files and their members by
name. It reports the warnings of each open schema file: an unused import is faded, and a use of a
deprecated type is struck through, as is each other name of a deprecated type. The warnings are
those of `packet check`, so a project with an error has none. The hover of a struct has its layout:
the offset and the size of each field, and its size.

It shows the docs of a built-in type, a keyword or a config name on hover, and completes the
keywords where a statement starts and the config names after `config`. It highlights the names of
the type at the cursor in its file, and folds the bodies in braces, the runs of comments and the
imports. It asks the client to watch the schema files on disk, so a file that changes outside the
editor (ex: by a `git checkout`) checks the open files again.

It colors each name by what it names, with the standard kinds of semantic tokens: a struct, a
message (a class), an enum or a variant (an enum), a service (an interface), a mod path (a
namespace), a built-in type (a type of the default library), a field or a sub-service (a property),
a case (an enum member), a call (a method), and a config name (a decorator). A declaration and a
deprecated name have their modifiers. It also colors the keywords, the comments, the strings and the
numbers, so an editor needs no grammar of the language, and a new keyword needs no change of an
editor.

The root folder of a project is the nearest folder above a file with a `packet.yml` file. The types
of the dependencies it lists are found and completed like those of the project, but not renamed. A
dependency from git is an error until `packet check` fetches it.

Without one, the root folder is found from the schema files a file names: it is the folder above
the file where the most of them are found. A file that names no other schema file, or whose names
are found in no folder, is checked alone. To find and rename names, and to complete them, such a
file is in the project of the open file whose root holds it.

A rename keeps the alias of an import, and the names that use the alias.
