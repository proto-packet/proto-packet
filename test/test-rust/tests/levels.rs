#[macro_use]
mod support;

use proto_packet::Error;
use proto_packet::build::{List, Map};
use proto_packet::io::ArrayRef;
use proto_packet::io::MAX_NESTED_LEVELS;
use proto_packet::io::{Element, ListRef, MapRef, SetRef, Source, encode_to_vec};
use proto_packet::message;
use proto_packet::support::optional_value_len_nested;
use proto_packet_test::boxing::{Chain, ChainRef, Fork, ForkRef, Link, LinkRef};
use proto_packet_test::boxing::{Expression as Expr, ExpressionRef as ExprRef};
use proto_packet_test::boxing::{Node, NodeBuf, NodeBuilder, NodeRef};
use proto_packet_test::levels::messages::{Vine, VineBuf, VineBuilder, VineRef, VineView};
use proto_packet_test::levels::structs::{
    Branch, BranchBuf, BranchBuilder, BranchRef, BranchView, Bud, BudBuf, BudRef, BudView, Leaf,
    Pot, PotBuf, PotBuilder, PotRef, PotView, Twig,
};
use proto_packet_test::levels::variants::{Fruit, FruitBuf, FruitBuilder, FruitRef, FruitView};
use proto_packet_test::messages::nested::{NamedFields, NamedFieldsBuf, NamedFieldsRef};
use proto_packet_test::structs::empty::Empty;
use proto_packet_test::structs::lists::{Tree, TreeBuf, TreeBuilder, TreeRef};
use proto_packet_test::structs::plain::{Triangle, Vector};
use std::collections::{BTreeMap, BTreeSet};
use support::{bits, join, le16, le32, tree_builder};

/// The encoding of the generated types of the tests, which they have as functions of their own.
trait Codec {
    /// Gets the encoded length.
    fn encoded_len(&self) -> Result<usize, Error>;

    /// Encodes the value to the `target`, without checking it. Returns the encoded length.
    unsafe fn encode_to_slice_unchecked(&self, target: &mut [u8]) -> usize;

    /// Encodes the value to a new vec.
    fn encode_to_vec(&self) -> Result<Vec<u8>, Error>;
}

/// The decoding of the generated native types of the tests.
trait Decode: Sized {
    /// Decodes the value from the `bytes`.
    fn decode_from_slice(bytes: &[u8]) -> Result<Self, Error>;
}

/// Implements [Codec] for each type with its own functions.
macro_rules! impl_codec {
    ($($type:ty),* $(,)?) => {
        $(
            impl Codec for $type {
                fn encoded_len(&self) -> Result<usize, Error> {
                    <$type>::encoded_len(self)
                }

                unsafe fn encode_to_slice_unchecked(&self, target: &mut [u8]) -> usize {
                    unsafe { <$type>::encode_to_slice_unchecked(self, target) }
                }

                fn encode_to_vec(&self) -> Result<Vec<u8>, Error> {
                    <$type>::encode_to_vec(self)
                }
            }
        )*
    };
}

/// Implements [Decode] for each type with its own function.
macro_rules! impl_decode {
    ($($type:ty),* $(,)?) => {
        $(
            impl Decode for $type {
                fn decode_from_slice(bytes: &[u8]) -> Result<Self, Error> {
                    <$type>::decode_from_slice(bytes)
                }
            }
        )*
    };
}

impl_codec!(
    Node,
    Fork,
    Tree,
    NamedFields,
    Expr,
    Chain,
    Link,
    Branch,
    Vine,
    Fruit,
    Bud,
);

impl_decode!(
    Node,
    Fork,
    Tree,
    NamedFields,
    Expr,
    Chain,
    Link,
    Branch,
    Vine,
    Fruit
);

/// Gets the bytes of a list of `count` nodes, each holding the next: [value][bits: next][next]
fn nodes(count: usize) -> Vec<u8> {
    (0..count)
        .flat_map(|index: usize| join(&[&le32(0), &[u8::from(index + 1 < count)]]))
        .collect()
}

/// Gets the bytes of `count` trees, each with the next as its one child: [value][children]
fn trees(count: usize) -> Vec<u8> {
    let mut bytes: Vec<u8> = le32(0).to_vec();
    for _ in 1..count {
        bytes = join(&[&le32(0), &le32(1), &bytes]);
    }
    bytes
}

/// Gets the bytes of `count` messages, each holding the next as its field 5: [header][next]
fn messages(count: usize) -> Vec<u8> {
    let mut bytes: Vec<u8> = Vec::default();
    for _ in 1..count {
        bytes = join(&[&le16(0), &bits(&[5]), &bytes]);
    }
    bytes
}

/// Gets the bytes of `count` variants, each negating the next, and the last a number.
fn exprs(count: usize) -> Vec<u8> {
    let mut bytes: Vec<u8> = join(&[&le16(1), &[0; 8]]);
    for _ in 1..count {
        bytes = join(&[&le16(2), &bytes]);
    }
    bytes
}

/// Creates a list of `count` nodes, each holding the next.
fn node(count: usize) -> Node {
    let mut node: Node = Node::new(0, None);
    for _ in 1..count {
        node = Node::new(0, Some(Box::new(node)));
    }
    node
}

/// Creates `count` forks, each with the next as the first of its two branches.
fn fork(count: usize) -> Fork {
    let mut fork: Fork = Fork::new(0, None);
    for _ in 1..count {
        fork = Fork::new(0, Some(Box::new([fork, Fork::new(0, None)])));
    }
    fork
}

/// Creates a chain of `count` links, each holding the rest of the chain.
///
/// # Note
/// - A link and the chain it holds are two levels, so the chain has a level more than twice the
///   `count`.
fn chain(count: usize) -> Chain {
    let mut chain: Chain = Chain::End;
    for _ in 0..count {
        chain = Chain::Next(Box::new(Link::new(0, chain)));
    }
    chain
}

/// Creates `count` trees, each with the next as its one child.
fn tree(count: usize) -> Tree {
    let mut tree: Tree = Tree::new(0, Vec::default());
    for _ in 1..count {
        tree = Tree::new(0, vec![tree]);
    }
    tree
}

/// Creates `count` messages, each holding the next.
fn named(count: usize) -> NamedFields {
    let mut named: NamedFields = NamedFields::default();
    for _ in 1..count {
        named = NamedFields::default().with_five(Some(Box::new(named)));
    }
    named
}

/// A function that creates the variant that holds a variant.
type Hold = fn(Expr) -> Expr;

/// Creates `count` variants, each holding the next with the `hold` function, and the last a number.
fn expr(count: usize, hold: Hold) -> Expr {
    let mut expr: Expr = Expr::Number(0);
    for _ in 1..count {
        expr = hold(expr);
    }
    expr
}

/// Checks that the `value` of the most levels is read through serde, and the `deeper` value isn't.
///
/// # Note
/// - A deeper value `is_written` in a binary format when it isn't its encoding there.
fn check_serde_levels<T>(value: &T, deeper: &T, is_written: bool, name: &str)
where
    T: proto_packet::serde::Serialize
        + proto_packet::serde::de::DeserializeOwned
        + PartialEq
        + std::fmt::Debug,
{
    let json: String = serde_json::to_string(value).unwrap();
    assert_eq!(&serde_json::from_str::<T>(&json).unwrap(), value, "{name}");
    let bytes: Vec<u8> = postcard::to_stdvec(value).unwrap();
    assert_eq!(&postcard::from_bytes::<T>(&bytes).unwrap(), value, "{name}");

    let json: String = serde_json::to_string(deeper).unwrap();
    let error: String = serde_json::from_str::<T>(&json).unwrap_err().to_string();
    assert!(
        error.contains(&Error::NestedTooDeep.to_string()),
        "{name}: {error}"
    );
    // a message is its encoding in a binary format, so a deeper one isn't even written
    let read: Result<Result<T, postcard::Error>, postcard::Error> =
        postcard::to_stdvec(deeper).map(|bytes: Vec<u8>| postcard::from_bytes::<T>(&bytes));
    if is_written {
        assert!(matches!(read, Ok(Err(_))), "{name}");
    } else {
        assert!(read.is_err(), "{name}");
    }
}

/// Encodes a list of `count` node builders, each holding the next.
fn encode_node_builders(count: usize, next: Option<&NodeBuilder<'_>>) -> Result<Vec<u8>, Error> {
    let node: NodeBuilder<'_> = NodeBuilder { value: 0, next };
    if count == 1 {
        node.encode_to_vec()
    } else {
        encode_node_builders(count - 1, Some(&node))
    }
}

/// Checks if the `error` is for a value of too many levels.
fn is_too_deep(error: &Error) -> bool {
    *error == Error::NestedTooDeep
}

/// Gets the bytes of the `value`, which are written without the check of its levels.
///
/// # Note
/// - The target has the length of the value with every level allowed.
fn unchecked_bytes<V>(value: &V) -> Vec<u8>
where
    V: Codec + Source,
{
    let mut bytes: Vec<u8> = vec![0; value.source_len_nested(usize::MAX).unwrap()];
    let len: usize = unsafe { value.encode_to_slice_unchecked(bytes.as_mut_slice()) };
    assert_eq!(len, bytes.len());
    bytes
}

/// Checks that a writer and a reader agree on the levels of the `value`: both take it if
/// `is_valid`, and both reject it for its levels if not. Gets its bytes.
fn check_nested_levels<V>(
    value: &V,
    validate: fn(&[u8]) -> Result<(), Error>,
    is_valid: bool,
    name: &str,
) -> Vec<u8>
where
    V: Codec + Decode + Source + PartialEq + std::fmt::Debug,
{
    let bytes: Vec<u8> = unchecked_bytes(value);
    let decoded: Result<V, Error> = V::decode_from_slice(&bytes);
    if is_valid {
        assert_eq!(value.encoded_len().unwrap(), bytes.len(), "{name}");
        assert_eq!(encode!(&value), bytes, "{name}");
        assert_eq!(validate(&bytes), Ok(()), "{name}");
        assert_eq!(decoded.as_ref(), Ok(value), "{name}");
    } else {
        assert!(is_too_deep(&value.encoded_len().unwrap_err()), "{name}");
        assert!(is_too_deep(&value.encode_to_vec().unwrap_err()), "{name}");
        assert_eq!(validate(&bytes), Err(Error::NestedTooDeep), "{name}");
        assert_eq!(decoded, Err(Error::NestedTooDeep), "{name}");
    }
    bytes
}

/// Gets the most levels of a value of the source type `S`, which are those of its native type.
fn source_levels<S>() -> Option<usize>
where
    S: Source + ?Sized,
{
    <S::Native as Element>::LEVELS
}

/// Creates the `Branch` without fields.
fn empty_branch() -> Branch {
    Branch::new(
        None,
        None,
        None,
        None,
        Vec::default(),
        BTreeMap::default(),
        None,
    )
}

/// Creates a list of `count` branches, each holding the next, where the last is the `last`.
fn branches(count: usize, last: &Branch) -> Branch {
    let mut branch: Branch = last.clone();
    for _ in 1..count {
        branch = empty_branch().with_next(Some(Box::new(branch)));
    }
    branch
}

/// Encodes a list of `count` branch builders, each holding the next.
///
/// The last one has the fields of the `last` branch.
fn encode_branch_builders(count: usize, last: &Branch) -> Result<Vec<u8>, Error> {
    /// Encodes the `count` of builders above the `next` one.
    fn encode(
        count: usize,
        next: &BranchBuilder<'_>,
        labels: &BTreeMap<u8, Bud>,
    ) -> Result<Vec<u8>, Error> {
        if count == 0 {
            return next.encode_to_vec();
        }
        let branch: BranchBuilder<'_> = BranchBuilder {
            leaf: None,
            twig: None,
            bud: None,
            pair: None,
            buds: List::default(),
            labels: Map::from(labels),
            next: Some(next),
        };
        encode(count - 1, &branch, labels)
    }

    let labels: BTreeMap<u8, Bud> = BTreeMap::default();
    let last: BranchBuilder<'_> = BranchBuilder {
        leaf: last.leaf().copied(),
        twig: last.twig().copied(),
        bud: last.bud().copied(),
        pair: last.pair(),
        buds: unsafe { List::mapped(last.buds(), |bud: &Bud| *bud) },
        labels: Map::from(last.labels()),
        next: None,
    };
    encode(count - 1, &last, &labels)
}

/// Creates a list of `count` vines, each holding the next, where the last is the `last`.
fn vines(count: usize, last: &Vine) -> Vine {
    let mut vine: Vine = last.clone();
    for _ in 1..count {
        vine = Vine::default().with_next(Some(Box::new(vine)));
    }
    vine
}

/// Encodes a list of `count` vine builders, each holding the next, where the last is the
/// `last`.
fn encode_vine_builders(count: usize, last: &VineBuilder<'_>) -> Result<Vec<u8>, Error> {
    if count == 1 {
        last.encode_to_vec()
    } else {
        encode_vine_builders(count - 1, &message!(VineBuilder { next: last }))
    }
}

/// Creates a list of `count` fruits, each holding the next, where the last is the `last`.
fn fruits(count: usize, last: &Fruit) -> Fruit {
    let mut fruit: Fruit = last.clone();
    for _ in 1..count {
        fruit = Fruit::Inner(Box::new(fruit));
    }
    fruit
}

/// Encodes a list of `count` fruit builders, each holding the next, where the last is the
/// `last`.
fn encode_fruit_builders(count: usize, last: &FruitBuilder<'_>) -> Result<Vec<u8>, Error> {
    if count == 1 {
        last.encode_to_vec()
    } else {
        encode_fruit_builders(count - 1, &FruitBuilder::Inner(last))
    }
}

#[test]
fn max_levels() {
    assert_eq!(MAX_NESTED_LEVELS, 64);
}

#[test]
fn levels_of_types() {
    // a value that isn't a struct, a message or a variant has no levels
    assert_eq!(<u32 as Element>::LEVELS, Some(0));
    assert_eq!(<String as Element>::LEVELS, Some(0));
    assert_eq!(<Vec<[u8; 4]> as Element>::LEVELS, Some(0));
    assert_eq!(source_levels::<&str>(), Some(0));

    // a type that can't hold itself has the most levels of its values
    assert_eq!(<Empty as Element>::LEVELS, Some(1));
    assert_eq!(<Leaf as Element>::LEVELS, Some(1));
    assert_eq!(<Twig as Element>::LEVELS, Some(2));
    assert_eq!(<Bud as Element>::LEVELS, Some(2));
    assert_eq!(<Pot as Element>::LEVELS, Some(3));
    assert_eq!(source_levels::<PotBuilder<'_>>(), Some(3));

    // a list, an array and a map aren't levels
    assert_eq!(<Vec<Twig> as Element>::LEVELS, Some(2));
    assert_eq!(<[Vec<Leaf>; 3] as Element>::LEVELS, Some(1));
    assert_eq!(<BTreeMap<Leaf, Twig> as Element>::LEVELS, Some(2));
    assert_eq!(<BTreeMap<Pot, u8> as Element>::LEVELS, Some(3));
    assert_eq!(source_levels::<List<'_, Twig>>(), Some(2));

    // a type that holds itself has no most levels, and neither does what holds it
    assert_eq!(<Node as Element>::LEVELS, None);
    assert_eq!(<Tree as Element>::LEVELS, None);
    assert_eq!(<NamedFields as Element>::LEVELS, None);
    assert_eq!(<Expr as Element>::LEVELS, None);
    assert_eq!(<Branch as Element>::LEVELS, None);
    assert_eq!(source_levels::<BranchBuilder<'_>>(), None);
    assert_eq!(<Vec<Vine> as Element>::LEVELS, None);
    assert_eq!(<BTreeMap<u8, Fruit> as Element>::LEVELS, None);
}

#[test]
fn serde_levels() {
    // a value read through serde has the levels a reader of its encoding allows
    let most: usize = MAX_NESTED_LEVELS;
    let negate = |expr: Expr| -> Expr { Expr::Negate(Box::new(expr)) };
    check_serde_levels(&node(most), &node(most + 1), true, "struct");
    check_serde_levels(&named(most), &named(most + 1), false, "message");
    check_serde_levels(
        &expr(most, negate),
        &expr(most + 1, negate),
        true,
        "variant",
    );
}

#[test]
fn boxed_structs() {
    // a struct is a level, and so is each struct it holds
    let bytes: Vec<u8> =
        check_nested_levels(&node(MAX_NESTED_LEVELS), NodeRef::validate, true, "nodes");
    assert_eq!(bytes, nodes(MAX_NESTED_LEVELS));
    let bytes: Vec<u8> = check_nested_levels(
        &node(MAX_NESTED_LEVELS + 1),
        NodeRef::validate,
        false,
        "nodes",
    );
    assert_eq!(bytes, nodes(MAX_NESTED_LEVELS + 1));

    // the levels that are left
    assert!(NodeRef::validate_nested(&nodes(3), 3).is_ok());
    assert_eq!(
        NodeRef::validate_nested(&nodes(3), 2),
        Err(Error::NestedTooDeep)
    );
    assert_eq!(
        NodeRef::validate_nested(&nodes(1), 0),
        Err(Error::NestedTooDeep)
    );
    assert_eq!(node(3).source_len_nested(3).unwrap(), nodes(3).len());
    assert!(is_too_deep(&node(3).source_len_nested(2).unwrap_err()));
    assert!(is_too_deep(&node(1).source_len_nested(0).unwrap_err()));
}

#[test]
fn lists_of_structs() {
    // a list isn't a level, so a child tree is one level below its parent
    let bytes: Vec<u8> =
        check_nested_levels(&tree(MAX_NESTED_LEVELS), TreeRef::validate, true, "trees");
    assert_eq!(bytes, trees(MAX_NESTED_LEVELS));
    let bytes: Vec<u8> = check_nested_levels(
        &tree(MAX_NESTED_LEVELS + 1),
        TreeRef::validate,
        false,
        "trees",
    );
    assert_eq!(bytes, trees(MAX_NESTED_LEVELS + 1));

    // a list that nothing holds has every level left for each element
    let list: Vec<Tree> = vec![tree(1), tree(MAX_NESTED_LEVELS)];
    let bytes: Vec<u8> = encode_to_vec(list.as_slice()).unwrap();
    assert!(ListRef::<Tree>::validate(&bytes).is_ok());
    assert_eq!(
        ListRef::<Tree>::validate_nested(&bytes, MAX_NESTED_LEVELS - 1),
        Err(Error::NestedTooDeep)
    );
    assert!(list.source_len_nested(MAX_NESTED_LEVELS).is_ok());
    assert!(is_too_deep(
        &list.source_len_nested(MAX_NESTED_LEVELS - 1).unwrap_err()
    ));
}

#[test]
fn arrays_of_structs() {
    // an array isn't a level, so a branch of a fork is one level below it
    check_nested_levels(&fork(MAX_NESTED_LEVELS), ForkRef::validate, true, "forks");
    check_nested_levels(
        &fork(MAX_NESTED_LEVELS + 1),
        ForkRef::validate,
        false,
        "forks",
    );
}

#[test]
fn loops_of_types() {
    // a variant and the struct it holds are a level each, so a chain of 31 links has 63 levels
    let links: usize = (MAX_NESTED_LEVELS - 1) / 2;
    check_nested_levels(&chain(links), ChainRef::validate, true, "chains");
    check_nested_levels(&chain(links + 1), ChainRef::validate, false, "chains");

    // the link that holds the chain is one more level
    let link: Link = Link::new(0, chain(links));
    check_nested_levels(&link, LinkRef::validate, true, "links");
    let link: Link = Link::new(0, chain(links + 1));
    check_nested_levels(&link, LinkRef::validate, false, "links");
}

#[test]
fn messages_and_variants() {
    let bytes: Vec<u8> = check_nested_levels(
        &named(MAX_NESTED_LEVELS),
        NamedFieldsRef::validate,
        true,
        "messages",
    );
    assert_eq!(bytes, messages(MAX_NESTED_LEVELS));
    let bytes: Vec<u8> = check_nested_levels(
        &named(MAX_NESTED_LEVELS + 1),
        NamedFieldsRef::validate,
        false,
        "messages",
    );
    assert_eq!(bytes, messages(MAX_NESTED_LEVELS + 1));

    let negate = |expr: Expr| -> Expr { Expr::Negate(Box::new(expr)) };
    let bytes: Vec<u8> = check_nested_levels(
        &expr(MAX_NESTED_LEVELS, negate),
        ExprRef::validate,
        true,
        "variants",
    );
    assert_eq!(bytes, exprs(MAX_NESTED_LEVELS));
    let bytes: Vec<u8> = check_nested_levels(
        &expr(MAX_NESTED_LEVELS + 1, negate),
        ExprRef::validate,
        false,
        "variants",
    );
    assert_eq!(bytes, exprs(MAX_NESTED_LEVELS + 1));

    // a case that is a list or an array of the variant
    let holds: &[(&str, Hold)] = &[
        ("list", |expr: Expr| Expr::All(vec![Expr::Number(1), expr])),
        ("array", |expr: Expr| {
            Expr::Pair(Box::new([expr, Expr::Number(1)]))
        }),
    ];
    for (name, hold) in holds {
        check_nested_levels(
            &expr(MAX_NESTED_LEVELS, *hold),
            ExprRef::validate,
            true,
            name,
        );
        check_nested_levels(
            &expr(MAX_NESTED_LEVELS + 1, *hold),
            ExprRef::validate,
            false,
            name,
        );
    }
}

#[test]
fn builders() {
    assert_eq!(
        encode_node_builders(MAX_NESTED_LEVELS, None).unwrap(),
        nodes(MAX_NESTED_LEVELS)
    );
    assert!(is_too_deep(
        &encode_node_builders(MAX_NESTED_LEVELS + 1, None).unwrap_err()
    ));

    // a list that maps its elements to their builders
    let valid: Tree = tree(MAX_NESTED_LEVELS);
    assert_eq!(encode!(&tree_builder(&valid)), trees(MAX_NESTED_LEVELS));
    let mut target: Vec<u8> = vec![0; 1 << 16];
    assert_eq!(
        tree_builder(&valid)
            .encode_to_slice(target.as_mut_slice())
            .unwrap(),
        trees(MAX_NESTED_LEVELS).len()
    );
    let invalid: Tree = tree(MAX_NESTED_LEVELS + 1);
    assert!(is_too_deep(
        &tree_builder(&invalid).encode_to_vec().unwrap_err()
    ));
    assert!(is_too_deep(
        &tree_builder(&invalid)
            .encode_to_slice(target.as_mut_slice())
            .unwrap_err()
    ));

    // a list of builders
    let children: [TreeBuilder<'_>; 2] = [tree_builder(&valid), tree_builder(&valid)];
    let parent: TreeBuilder<'_> = TreeBuilder {
        value: 0,
        children: List::from(&children),
    };
    assert!(is_too_deep(&parent.encode_to_vec().unwrap_err()));
    assert!(is_too_deep(
        &parent.source_len_nested(MAX_NESTED_LEVELS).unwrap_err()
    ));
    assert!(parent.source_len_nested(MAX_NESTED_LEVELS + 1).is_ok());
}

#[test]
fn setters() {
    // a value that is set in a buf is a level below the first
    let mut buf: NodeBuf = NodeBuf::try_from(&node(1)).unwrap();
    buf.set_next(&node(MAX_NESTED_LEVELS - 1)).unwrap();
    assert_eq!(buf.as_bytes(), nodes(MAX_NESTED_LEVELS));
    assert!(is_too_deep(
        &buf.set_next(&node(MAX_NESTED_LEVELS)).unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), nodes(MAX_NESTED_LEVELS));

    let mut buf: TreeBuf = TreeBuf::try_from(&tree(1)).unwrap();
    buf.set_children(&[tree(MAX_NESTED_LEVELS - 1)][..])
        .unwrap();
    assert_eq!(buf.as_bytes(), trees(MAX_NESTED_LEVELS));
    assert!(is_too_deep(
        &buf.set_children(&[tree(1), tree(MAX_NESTED_LEVELS)][..])
            .unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), trees(MAX_NESTED_LEVELS));

    // an element that is set in a list is a level below the first too
    buf.set_children_at(0, &tree(1)).unwrap();
    assert_eq!(buf.as_bytes(), trees(2));
    buf.set_children_at(0, &tree(MAX_NESTED_LEVELS - 1))
        .unwrap();
    assert_eq!(buf.as_bytes(), trees(MAX_NESTED_LEVELS));
    assert!(is_too_deep(
        &buf.set_children_at(0, &tree(MAX_NESTED_LEVELS))
            .unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), trees(MAX_NESTED_LEVELS));

    let mut buf: NamedFieldsBuf = NamedFieldsBuf::try_from(&named(1)).unwrap();
    buf.set_five(&named(MAX_NESTED_LEVELS - 1)).unwrap();
    assert_eq!(buf.as_bytes(), messages(MAX_NESTED_LEVELS));
    assert!(is_too_deep(
        &buf.set_five(&named(MAX_NESTED_LEVELS)).unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), messages(MAX_NESTED_LEVELS));

    let mut buf: BranchBuf = BranchBuf::try_from(&empty_branch()).unwrap();
    buf.set_next(&branches(MAX_NESTED_LEVELS - 1, &empty_branch()))
        .unwrap();
    let buds: Vec<Bud> = vec![Bud::new(Some(Leaf::new(1)))];
    let labels: BTreeMap<u8, Bud> = BTreeMap::from([(1, buds[0])]);
    buf.set_labels(&labels).unwrap();
    buf.set_buds(buds.as_slice()).unwrap();
    let expected: Branch = branches(MAX_NESTED_LEVELS, &empty_branch())
        .with_labels(labels)
        .with_buds(buds);
    assert_eq!(buf.as_bytes(), encode!(&expected));
    assert!(is_too_deep(
        &buf.set_next(&branches(MAX_NESTED_LEVELS, &empty_branch()))
            .unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), encode!(&expected));

    let mut buf: VineBuf = VineBuf::try_from(&Vine::default()).unwrap();
    let buds: Vec<Bud> = vec![Bud::new(Some(Leaf::new(1)))];
    buf.set_buds(buds.as_slice()).unwrap();
    buf.set_next(&vines(MAX_NESTED_LEVELS - 1, &Vine::default()))
        .unwrap();
    let expected: Vine = vines(MAX_NESTED_LEVELS, &Vine::default()).with_buds(Some(buds));
    assert_eq!(buf.as_bytes(), encode!(&expected));
    assert!(is_too_deep(
        &buf.set_next(&vines(MAX_NESTED_LEVELS, &Vine::default()))
            .unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), encode!(&expected));

    let seed: Fruit = Fruit::Seed(1);
    let mut buf: FruitBuf = FruitBuf::try_from(&seed).unwrap();
    let buds: Vec<Bud> = vec![Bud::new(Some(Leaf::new(1)))];
    buf.set_buds(buds.as_slice()).unwrap();
    assert_eq!(buf.as_bytes(), encode!(&Fruit::Buds(buds)));
    buf.set_inner(&fruits(MAX_NESTED_LEVELS - 1, &seed))
        .unwrap();
    let expected: Vec<u8> = encode!(&fruits(MAX_NESTED_LEVELS, &seed));
    assert_eq!(buf.as_bytes(), expected);
    assert!(is_too_deep(
        &buf.set_inner(&fruits(MAX_NESTED_LEVELS, &seed))
            .unwrap_err()
    ));
    assert_eq!(buf.as_bytes(), expected);
}

#[test]
fn elements_checked_together() {
    // a plain struct is checked as one run of numbers, and a `Triangle` of `Vector`s is 2 levels
    let bytes: Vec<u8> = vec![0; 48];
    assert!(ListRef::<Triangle>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        ListRef::<Triangle>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );
    assert!(ListRef::<Vector>::validate_nested(&bytes, 1).is_ok());
    assert_eq!(
        ListRef::<Vector>::validate_nested(&bytes, 0),
        Err(Error::NestedTooDeep)
    );

    // an element of no size is still a level
    assert!(ArrayRef::<Empty, 2>::validate_nested(&[], 1).is_ok());
    assert_eq!(
        ArrayRef::<Empty, 2>::validate_nested(&[], 0),
        Err(Error::NestedTooDeep)
    );
    assert_eq!(
        [Empty::new(), Empty::new()].source_len_nested(1).unwrap(),
        0
    );
    assert!(is_too_deep(
        &[Empty::new(), Empty::new()]
            .source_len_nested(0)
            .unwrap_err()
    ));
}

#[test]
fn types_that_do_not_count() {
    // every value of the type has the same levels, so the most levels of the type are checked
    let twigs: Vec<Twig> = vec![Twig::new(Leaf::new(1)), Twig::new(Leaf::new(2))];
    let bytes: Vec<u8> = encode_to_vec(twigs.as_slice()).unwrap();
    assert_eq!(bytes, join(&[&le32(1), &le32(2)]));
    assert!(ListRef::<Twig>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        ListRef::<Twig>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );
    assert_eq!(twigs.as_slice().source_len_nested(2).unwrap(), 8);
    assert!(is_too_deep(
        &twigs.as_slice().source_len_nested(1).unwrap_err()
    ));
    assert_eq!(optional_value_len_nested(Some(&twigs[0]), 2).unwrap(), 4);
    assert!(is_too_deep(
        &optional_value_len_nested(Some(&twigs[0]), 1).unwrap_err()
    ));
    assert_eq!(optional_value_len_nested::<Twig>(None, 0).unwrap(), 0);
    let map: BTreeMap<u8, Twig> = BTreeMap::from([(1, twigs[0])]);
    assert_eq!(map.source_len_nested(2).unwrap(), 9);
    assert!(is_too_deep(&map.source_len_nested(1).unwrap_err()));
    let bytes: Vec<u8> = encode_to_vec(&map).unwrap();
    assert!(MapRef::<u8, Twig>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        MapRef::<u8, Twig>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );
    let map: BTreeMap<Twig, u8> = BTreeMap::from([(twigs[0], 1)]);
    assert_eq!(map.source_len_nested(2).unwrap(), 9);
    assert!(is_too_deep(&map.source_len_nested(1).unwrap_err()));
    let bytes: Vec<u8> = encode_to_vec(&map).unwrap();
    assert!(MapRef::<Twig, u8>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        MapRef::<Twig, u8>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );

    // a set and an optional element aren't levels either
    let set: BTreeSet<Twig> = BTreeSet::from([twigs[0]]);
    assert_eq!(set.source_len_nested(2).unwrap(), 4);
    assert!(is_too_deep(&set.source_len_nested(1).unwrap_err()));
    let bytes: Vec<u8> = encode_to_vec(&set).unwrap();
    assert!(SetRef::<Twig>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        SetRef::<Twig>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );
    let list: Vec<Option<Twig>> = vec![Some(twigs[0]), None];
    assert_eq!(list.source_len_nested(2).unwrap(), 10);
    assert!(is_too_deep(&list.source_len_nested(1).unwrap_err()));
    let bytes: Vec<u8> = encode_to_vec(&list).unwrap();
    assert!(ListRef::<Option<Twig>>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        ListRef::<Option<Twig>>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );

    // a struct whose values can have different levels counts them, even when not held in a loop
    let pot: Pot = Pot::new(
        Bud::new(Some(Leaf::new(1))),
        vec![Bud::new(None), Bud::new(Some(Leaf::new(2)))],
    );
    check_forms!(&pot, Pot, PotRef, PotBuf, PotView);
    let builder: PotBuilder<'_> = PotBuilder {
        bud: *pot.bud(),
        buds: List::from(pot.buds()),
    };
    check_builder!(&builder, &pot);
    assert_eq!(
        builder.source_len_nested(3).unwrap(),
        pot.encoded_len().unwrap()
    );
    assert!(is_too_deep(&builder.source_len_nested(2).unwrap_err()));

    // a value with fewer levels than the most of its type fits in those levels
    let shallow: Vec<Pot> = vec![Pot::new(Bud::new(None), Vec::default())];
    assert!(shallow.source_len_nested(2).is_ok());
    assert!(is_too_deep(&shallow.source_len_nested(1).unwrap_err()));
    let bytes: Vec<u8> = encode_to_vec(shallow.as_slice()).unwrap();
    assert!(ListRef::<Pot>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(
        ListRef::<Pot>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );
}

#[test]
fn fields_of_a_struct_that_holds_itself() {
    let leaf: Leaf = Leaf::new(7);
    let bare: Bud = Bud::new(None);
    let full: Bud = Bud::new(Some(leaf));

    // the last branch of a list of branches, and the levels it has
    let test_cases: Vec<(&str, Branch, usize)> = vec![
        ("no fields", empty_branch(), 1),
        ("a leaf", empty_branch().with_leaf(Some(leaf)), 2),
        ("a twig", empty_branch().with_twig(Some(Twig::new(leaf))), 3),
        ("a bud", empty_branch().with_bud(Some(bare)), 2),
        ("a bud with a leaf", empty_branch().with_bud(Some(full)), 3),
        ("an array", empty_branch().with_pair(Some([bare, bare])), 2),
        (
            "an array with a leaf",
            empty_branch().with_pair(Some([bare, full])),
            3,
        ),
        ("a list", empty_branch().with_buds(vec![bare, bare]), 2),
        (
            "a list with a leaf",
            empty_branch().with_buds(vec![bare, bare, full]),
            3,
        ),
        (
            "a map",
            empty_branch().with_labels(BTreeMap::from([(1, bare), (2, bare)])),
            2,
        ),
        (
            "a map with a leaf",
            empty_branch().with_labels(BTreeMap::from([(1, full), (2, bare)])),
            3,
        ),
    ];

    for (name, last, levels) in &test_cases {
        check_forms!(last, Branch, BranchRef, BranchBuf, BranchView);

        let count: usize = MAX_NESTED_LEVELS + 1 - levels;
        let valid: Branch = branches(count, last);
        let bytes: Vec<u8> = check_nested_levels(&valid, BranchRef::validate, true, name);
        assert_eq!(
            encode_branch_builders(count, last).unwrap(),
            bytes,
            "{name}"
        );

        let invalid: Branch = branches(count + 1, last);
        check_nested_levels(&invalid, BranchRef::validate, false, name);
        assert!(
            is_too_deep(&encode_branch_builders(count + 1, last).unwrap_err()),
            "{name}"
        );
    }
}

#[test]
fn fields_of_a_message_that_holds_itself() {
    let leaf: Leaf = Leaf::new(7);
    let bare: Bud = Bud::new(None);
    let full: Bud = Bud::new(Some(leaf));

    // a field the message doesn't know, which is 3 buds that aren't counted
    let unknown: Vine = Vine::decode_from_slice(&join(&[&le16(0), &bits(&[9]), &[0; 15]])).unwrap();

    // the last vine of a list of vines, and the levels it has
    let test_cases: Vec<(&str, Vine, usize)> = vec![
        ("no fields", Vine::default(), 1),
        ("a number", Vine::default().with_length(Some(1)), 1),
        ("a leaf", Vine::default().with_leaf(Some(leaf)), 2),
        ("a bud", Vine::default().with_bud(Some(bare)), 2),
        ("a bud with a leaf", Vine::default().with_bud(Some(full)), 3),
        (
            "a list without elements",
            Vine::default().with_buds(Some(Vec::default())),
            1,
        ),
        (
            "a list",
            Vine::default().with_buds(Some(vec![bare, bare])),
            2,
        ),
        (
            "a list with a leaf",
            Vine::default().with_buds(Some(vec![bare, full])),
            3,
        ),
        ("a field it doesn't know", unknown, 1),
    ];

    for (name, last, levels) in &test_cases {
        check_forms!(last, Vine, VineRef, VineBuf, VineView);

        let count: usize = MAX_NESTED_LEVELS + 1 - levels;
        check_nested_levels(&vines(count, last), VineRef::validate, true, name);
        check_nested_levels(&vines(count + 1, last), VineRef::validate, false, name);
    }

    // the builders
    let buds: [Bud; 2] = [bare, full];
    let last: VineBuilder<'_> = message!(VineBuilder {
        leaf: leaf,
        buds: List::from(&buds),
    });
    let expected: Vine = Vine::default()
        .with_leaf(Some(leaf))
        .with_buds(Some(buds.to_vec()));
    assert_eq!(
        encode_vine_builders(MAX_NESTED_LEVELS - 2, &last).unwrap(),
        encode!(&vines(MAX_NESTED_LEVELS - 2, &expected))
    );
    assert!(is_too_deep(
        &encode_vine_builders(MAX_NESTED_LEVELS - 1, &last).unwrap_err()
    ));
}

#[test]
fn cases_of_a_variant_that_holds_itself() {
    let leaf: Leaf = Leaf::new(7);
    let bare: Bud = Bud::new(None);
    let full: Bud = Bud::new(Some(leaf));

    // a case the variant doesn't know, whose value is 3 buds that aren't counted
    let unknown: Fruit = Fruit::decode_from_slice(&join(&[&le16(9), &[0; 15]])).unwrap();

    // the last fruit of a list of fruits, and the levels it has
    let test_cases: Vec<(&str, Fruit, usize)> = vec![
        ("a number", Fruit::Seed(1), 1),
        ("a leaf", Fruit::Leaf(leaf), 2),
        ("a bud", Fruit::Bud(bare), 2),
        ("a bud with a leaf", Fruit::Bud(full), 3),
        ("a list without elements", Fruit::Buds(Vec::default()), 1),
        ("a list", Fruit::Buds(vec![bare, bare]), 2),
        ("a list with a leaf", Fruit::Buds(vec![full, bare]), 3),
        ("a case it doesn't know", unknown, 1),
    ];

    for (name, last, levels) in &test_cases {
        check_forms!(last, Fruit, FruitRef, FruitBuf, FruitView);

        let count: usize = MAX_NESTED_LEVELS + 1 - levels;
        check_nested_levels(&fruits(count, last), FruitRef::validate, true, name);
        check_nested_levels(&fruits(count + 1, last), FruitRef::validate, false, name);
    }

    // the builders
    let buds: [Bud; 2] = [full, bare];
    let last: FruitBuilder<'_> = FruitBuilder::Buds(List::from(&buds));
    assert_eq!(
        encode_fruit_builders(MAX_NESTED_LEVELS - 2, &last).unwrap(),
        encode!(&fruits(MAX_NESTED_LEVELS - 2, &Fruit::Buds(buds.to_vec())))
    );
    assert!(is_too_deep(
        &encode_fruit_builders(MAX_NESTED_LEVELS - 1, &last).unwrap_err()
    ));
}

#[test]
fn structs_that_count_at_any_level() {
    // a struct that counts its levels also counts them where nothing holds it
    let bare: Bud = Bud::new(None);
    let full: Bud = Bud::new(Some(Leaf::new(7)));
    for bud in [bare, full] {
        check_forms!(&bud, Bud, BudRef, BudBuf, BudView);
    }
    assert!(BudRef::validate_nested(&unchecked_bytes(&bare), 1).is_ok());
    assert_eq!(
        BudRef::validate_nested(&unchecked_bytes(&full), 1),
        Err(Error::NestedTooDeep)
    );
    assert_eq!(bare.source_len_nested(1).unwrap(), 5);
    assert!(is_too_deep(&full.source_len_nested(1).unwrap_err()));
    assert_eq!(full.source_len_nested(2).unwrap(), 5);

    // a list of them is only gone through when the most levels of the type don't fit
    let buds: Vec<Bud> = vec![bare, bare, bare];
    let bytes: Vec<u8> = encode_to_vec(buds.as_slice()).unwrap();
    assert!(ListRef::<Bud>::validate_nested(&bytes, 1).is_ok());
    assert_eq!(buds.as_slice().source_len_nested(1).unwrap(), 15);
    assert_eq!(
        ListRef::<Bud>::validate_nested(&bytes, 0),
        Err(Error::NestedTooDeep)
    );
    assert!(is_too_deep(
        &buds.as_slice().source_len_nested(0).unwrap_err()
    ));
    let buds: Vec<Bud> = vec![bare, full, bare];
    let bytes: Vec<u8> = encode_to_vec(buds.as_slice()).unwrap();
    assert!(ListRef::<Bud>::validate_nested(&bytes, 2).is_ok());
    assert_eq!(buds.as_slice().source_len_nested(2).unwrap(), 15);
    assert_eq!(
        ListRef::<Bud>::validate_nested(&bytes, 1),
        Err(Error::NestedTooDeep)
    );
    assert!(is_too_deep(
        &buds.as_slice().source_len_nested(1).unwrap_err()
    ));
}
