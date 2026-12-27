//! Tests of the types of a project that is compiled by a build script.

use money::money::{Amount, Currency};
use proto_packet_test_built::shop::{Item, Shop, ShopRef};

#[test]
fn built_types() {
    let price: Amount = Amount::new(3, Currency::Dollar);
    let shop: Shop = Shop::default().with_items(Some(vec![Item::new("tea".to_string(), price)]));

    let bytes: Vec<u8> = shop.encode_to_vec().unwrap();
    assert_eq!(Shop::decode_from_slice(&bytes).as_ref(), Ok(&shop));
    assert_eq!(shop, ShopRef::new(&bytes).unwrap());

    let json: String = serde_json::to_string(&shop).unwrap();
    assert_eq!(serde_json::from_str::<Shop>(&json).unwrap(), shop);
}
