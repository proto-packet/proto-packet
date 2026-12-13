use proto_packet::Error;
use proto_packet::build::List;
use proto_packet::io::{Element, ListRef, Lookup, MapRef, SetRef, encode_to_vec};
use proto_packet::message::MessageRef;
use proto_packet::support::cmp_encoded;
use proto_packet::types::{Fixed64, Float32};
use proto_packet_test::boxing::{Expression, ExpressionRef, Point, Tree, TreeRef};
use proto_packet_test::levels::messages::{Vine, VineRef};
use proto_packet_test::levels::variants::{Fruit, FruitRef};
use proto_packet_test::structs::plain::Triangle;
use proto_packet_test::variants::cases::{ListCases, ListCasesBuf};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A custom lookup implementing the unsafe `Lookup` contract.
struct ExactKey(u32);

unsafe impl Lookup<u32> for ExactKey {
    fn index_in(&self, elements: ListRef<'_, u32>) -> Option<usize> {
        self.0.index_in(elements)
    }
}

#[test]
fn lookup_contract_and_queries() {
    let map_bytes: Vec<u8> = encode_to_vec(&BTreeMap::from([(1u32, "one".to_string())])).unwrap();
    let map: MapRef<'_, u32, String> = MapRef::new(map_bytes.as_slice()).unwrap();
    assert_eq!(map.get(&ExactKey(1)), Some("one"));
    assert_eq!(map.get(&ExactKey(2)), None);

    let set_bytes: Vec<u8> = encode_to_vec(&BTreeSet::from([1u32])).unwrap();
    let set: SetRef<'_, u32> = SetRef::new(set_bytes.as_slice()).unwrap();
    assert!(set.contains(&ExactKey(1)));
    assert!(!set.contains(&ExactKey(2)));
}

#[test]
fn variant_buf_set_panic_safety() {
    fn panic_on_marker(byte: &u8) -> u8 {
        assert_ne!(*byte, 255, "intentional encode panic");
        *byte
    }

    let original: ListCases = ListCases::One([7, 8, 9]);
    let mut buf: ListCasesBuf = ListCasesBuf::new(original.encode_to_vec().unwrap()).unwrap();

    // Small payload takes the stack-buffer path in `set_case`.
    let small: [u8; 4] = [1, 2, 255, 4];
    let small_list: List<'_, u8> = unsafe { List::mapped(small.as_slice(), panic_on_marker) };
    let small_panic = catch_unwind(AssertUnwindSafe(|| {
        let _ = buf.set_two(&small_list);
    }));
    assert!(small_panic.is_err());
    assert_eq!(buf.as_ref().decode(), original);

    // Large payload takes the temporary heap-buffer path in `set_case`.
    let mut large: Vec<u8> = vec![1; 80];
    large.push(255);
    let large_list: List<'_, u8> = unsafe { List::mapped(large.as_slice(), panic_on_marker) };
    let large_panic = catch_unwind(AssertUnwindSafe(|| {
        let _ = buf.set_two(&large_list);
    }));
    assert!(large_panic.is_err());
    assert_eq!(buf.as_ref().decode(), original);
}

/// Builds a chain of `depth` nested `Vine` messages ending with the `tail_length`.
fn vine_chain(depth: usize, tail_length: Option<u32>) -> Vine {
    let mut current: Vine = match tail_length {
        Some(length) => Vine::default().with_length(Some(length)),
        None => Vine::default(),
    };
    for _ in 1..depth {
        current = Vine::default().with_next(Some(Box::new(current)));
    }
    current
}

/// Builds a chain of `depth` nested `Tree` messages with the `leaf_value`.
fn tree_chain(depth: usize, leaf_value: u32) -> Tree {
    let mut current: Tree = Tree::default().with_value(Some(leaf_value));
    for _ in 1..depth {
        current = Tree::default().with_left(Some(Box::new(current)));
    }
    current
}

/// Builds a chain of `depth` nested `Fruit` variants ending in `Fruit::Seed(seed)`.
fn fruit_chain(depth: usize, seed: u32) -> Fruit {
    let mut current: Fruit = Fruit::Seed(seed);
    for _ in 1..depth {
        current = Fruit::Inner(Box::new(current));
    }
    current
}

/// Builds a chain of `depth` nested `Expression` variants ending in `Expression::Number(n)`.
fn expr_chain(depth: usize, number: i64) -> Expression {
    let mut current: Expression = Expression::Number(number);
    for _ in 1..depth {
        current = Expression::Negate(Box::new(current));
    }
    current
}

/// Verifies total-order axioms and agreement with `cmp_encoded` and `Element::cmp_element`.
fn assert_total_order_and_ref_consistency<T, F>(values: &[T], read_ref: F)
where
    T: Element + std::fmt::Debug,
    F: Fn(&[u8]) -> T::Ref<'_>,
{
    let encoded: Vec<Option<Vec<u8>>> = values
        .iter()
        .map(|value: &T| encode_to_vec(value).ok())
        .collect();
    let matrix: Vec<Vec<Ordering>> = values
        .iter()
        .map(|a: &T| values.iter().map(|b: &T| a.cmp(b)).collect())
        .collect();

    for (i, a) in values.iter().enumerate() {
        assert_eq!(matrix[i][i], Ordering::Equal, "reflexivity failed at {i}");
        for (j, b) in values.iter().enumerate() {
            let ab: Ordering = matrix[i][j];
            let ba: Ordering = matrix[j][i];
            assert_eq!(
                ab,
                ba.reverse(),
                "antisymmetry failed for ({i}, {j}): {ab:?} vs {ba:?}"
            );
            if let Some(expected) = cmp_encoded(a, b) {
                assert_eq!(ab, expected, "cmp_encoded mismatch for ({i}, {j})");
            }
            if let Some(b_bytes) = encoded[j].as_deref() {
                let b_ref: T::Ref<'_> = read_ref(b_bytes);
                assert_eq!(
                    a.cmp_element(b_ref),
                    ab,
                    "cmp_element mismatch for ({i}, {j})"
                );
            }
            for (k, (&bc, &ac)) in matrix[j].iter().zip(&matrix[i]).enumerate() {
                if ab != Ordering::Greater && bc != Ordering::Greater {
                    assert_ne!(
                        ac,
                        Ordering::Greater,
                        "transitivity failed for ({i}, {j}, {k}): {ab:?}, {bc:?}, {ac:?}"
                    );
                    if ab == Ordering::Less || bc == Ordering::Less {
                        assert_eq!(
                            ac,
                            Ordering::Less,
                            "strict transitivity failed for ({i}, {j}, {k}): {ab:?}, {bc:?}, {ac:?}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn message_ord_transitivity_and_ref_consistency() {
    let vines: Vec<Vine> = vec![
        Vine::default(),
        Vine::default().with_length(Some(1)),
        vine_chain(2, Some(1)),
        vine_chain(63, Some(1)),
        vine_chain(64, Some(1)),
        vine_chain(65, None),
        vine_chain(65, Some(1)),
        vine_chain(66, Some(1)),
    ];
    assert!(vines[4].encoded_len().is_ok());
    assert!(vines[5].encoded_len().is_err());
    assert!(vines[6].encoded_len().is_err());
    assert!(vines[7].encoded_len().is_err());
    assert_total_order_and_ref_consistency(&vines, |bytes: &[u8]| VineRef::new(bytes).unwrap());

    let trees: Vec<Tree> = vec![
        Tree::default(),
        Tree::default().with_value(Some(1)),
        Tree::default().with_right(Some(Box::new(Tree::default()))),
        tree_chain(2, 1),
        tree_chain(64, 1),
        tree_chain(65, 0),
        tree_chain(65, 1),
        tree_chain(66, 1),
    ];
    assert_total_order_and_ref_consistency(&trees, |bytes: &[u8]| TreeRef::new(bytes).unwrap());
}

#[test]
fn variant_ord_transitivity_and_ref_consistency() {
    let fruits: Vec<Fruit> = vec![
        Fruit::Seed(0),
        Fruit::Seed(1),
        fruit_chain(2, 1),
        fruit_chain(64, 1),
        fruit_chain(65, 0),
        fruit_chain(65, 1),
        fruit_chain(66, 1),
    ];
    assert!(fruits[3].encoded_len().is_ok());
    assert!(fruits[4].encoded_len().is_err());
    assert_total_order_and_ref_consistency(&fruits, |bytes: &[u8]| FruitRef::new(bytes).unwrap());

    let exprs: Vec<Expression> = vec![
        Expression::Number(1),
        expr_chain(2, 1),
        expr_chain(64, 1),
        expr_chain(65, 1),
        expr_chain(66, 1),
        Expression::Pair(Box::new([Expression::Number(1), Expression::Number(2)])),
        Expression::Pair(Box::new([Expression::Number(1), expr_chain(64, 1)])),
        Expression::All(vec![Expression::Number(1), Expression::Number(2)]),
        Expression::All(vec![expr_chain(64, 1)]),
        Expression::All(vec![Expression::Number(1), expr_chain(64, 1)]),
    ];
    assert!(exprs[2].encoded_len().is_ok());
    assert!(exprs[3].encoded_len().is_err());
    assert!(exprs[6].encoded_len().is_err());
    assert!(exprs[8].encoded_len().is_err());
    assert!(exprs[9].encoded_len().is_err());
    assert_total_order_and_ref_consistency(&exprs, |bytes: &[u8]| {
        ExpressionRef::new(bytes).unwrap()
    });
}

#[test]
fn message_validator_rejects_excessive_high_count() {
    let high: u16 = u16::MAX - 64 + 1;
    let mut bytes: [u8; 10] = [0; 10];
    bytes[..2].copy_from_slice(&high.to_le_bytes());
    assert_eq!(MessageRef::new(&bytes), Err(Error::InvalidMessage));
}

#[test]
fn validate_elements_rejects_trailing_bytes() {
    assert_eq!(u32::validate_elements(&[1, 2, 3]), Err(Error::InvalidList));
    assert_eq!(
        char::validate_elements(&[b'a', 0, 0, 0, 0]),
        Err(Error::InvalidList)
    );
    assert_eq!(
        Float32::validate_elements(&[0, 0, 0, 0, 0]),
        Err(Error::InvalidList)
    );
    assert_eq!(
        Fixed64::<5, 2>::validate_elements(&[0; 9]),
        Err(Error::InvalidList)
    );
    assert_eq!(Point::validate_elements(&[0; 5]), Err(Error::InvalidList));
    assert_eq!(
        Triangle::validate_elements(&[0; 4]),
        Err(Error::InvalidList)
    );
}

#[test]
fn message_walk_handles_high_trailing_bytes() {
    let vine: Vine = Vine::default().with_length(Some(u32::MAX));
    let bytes: Vec<u8> = vine.encode_to_vec().unwrap();
    let decoded: Vine = Vine::decode_from_slice(bytes.as_slice()).unwrap();
    assert_eq!(decoded, vine);
}
