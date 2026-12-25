use crate::Place;
use crate::json::{Entry, PairSeed, ValueSeed};
use proto_packet_tree::TypeTag;
use serde::de::{MapAccess, SeqAccess};

impl ValueSeed<'_> {
    //! Read Collections

    /// Reads each element of the `base` type of the `seq`.
    pub(crate) fn read_elements<'de, A>(
        self,
        base: &TypeTag,
        mut seq: A,
    ) -> Result<Vec<Vec<u8>>, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut elements: Vec<Vec<u8>> = Vec::default();
        while let Some(element) =
            seq.next_element_seed(self.held(self.place.element(elements.len()), base))?
        {
            elements.push(element);
        }
        Ok(elements)
    }

    /// Reads each entry of the `map`, whose keys are text or integers.
    pub(crate) fn read_entries<'de, A>(
        self,
        key: &TypeTag,
        value: &TypeTag,
        mut map: A,
    ) -> Result<Vec<Entry>, A::Error>
    where
        A: MapAccess<'de>,
    {
        let mut entries: Vec<Entry> = Vec::default();
        loop {
            let place: Place<'_> = self.place.element(entries.len());
            let Some(key) = map.next_key_seed(self.held(place, key))? else {
                return Ok(entries);
            };
            entries.push((key, map.next_value_seed(self.held(place, value))?));
        }
    }

    /// Reads each entry of the `seq`, which are pairs of a key and its value.
    pub(crate) fn read_pairs<'de, A>(
        self,
        key: &TypeTag,
        value: &TypeTag,
        mut seq: A,
    ) -> Result<Vec<Entry>, A::Error>
    where
        A: SeqAccess<'de>,
    {
        let mut entries: Vec<Entry> = Vec::default();
        loop {
            let place: Place<'_> = self.place.element(entries.len());
            let pair: PairSeed<'_> = PairSeed {
                key: self.held(place, key),
                value: self.held(place, value),
            };
            let Some(entry) = seq.next_element_seed(pair)? else {
                return Ok(entries);
            };
            entries.push(entry);
        }
    }

    /// Gets the bytes of the map with the `entries`, in the order of their keys.
    pub(crate) fn map_bytes<E>(
        self,
        key: &TypeTag,
        value: &TypeTag,
        entries: Vec<Entry>,
    ) -> Result<Vec<u8>, E>
    where
        E: serde::de::Error,
    {
        let (keys, values): (Vec<Vec<u8>>, Vec<Vec<u8>>) = entries.into_iter().unzip();
        let indexes: Vec<usize> = self
            .codec
            .sorted_indexes(key, &keys)
            .map_err(E::custom)?
            .ok_or_else(|| E::custom("a repeated key"))?;
        let keys: Vec<Vec<u8>> = self.in_order(&indexes, keys);
        let values: Vec<Vec<u8>> = self.in_order(&indexes, values);
        self.codec
            .join_map(key, value, &keys, &values)
            .map_err(E::custom)
    }

    /// Gets the `values` in the order of the `indexes`.
    pub(crate) fn in_order(self, indexes: &[usize], mut values: Vec<Vec<u8>>) -> Vec<Vec<u8>> {
        indexes
            .iter()
            .map(|index: &usize| std::mem::take(&mut values[*index]))
            .collect()
    }
}
