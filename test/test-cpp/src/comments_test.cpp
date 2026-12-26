#include "app/model/comments/folder.hpp"
#include "test.hpp"

using app::model::comments::Folder;

/// A comment that ends in a backslash doesn't take the field after it.
TEST(comments_that_end_in_a_backslash) {
    Folder folder;
    folder.path = R"(C:\Users\)";
    folder.network_path = R"(\\host\Users\)";
    folder.files = 3;
    CHECK(*proto_packet::decode<Folder>(*proto_packet::encode(folder)) == folder);
}
