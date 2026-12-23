use crate::{SchemaFileValidator, ValidateError, ValidateErrorReason};
use custom_string::ValidationError;
use lex::lexer::Span;
use proto_packet_parse::{ReservedItemTree, ReservedTree};
use proto_packet_tree::{Reserved, TagRange, TreeError};
use std::num::NonZeroU16;

impl SchemaFileValidator<'_> {
    //! Reserved

    /// Validates the reserved statements of a type whose members have names of the type `N`.
    ///
    /// # Note
    /// - A duplicate also points at the first item it shares a tag number or a name with.
    /// - The errors of every item are returned.
    pub(crate) fn validate_reserved<N>(
        &self,
        trees: &[ReservedTree],
    ) -> Result<Reserved, Vec<ValidateError>>
    where
        for<'a> N: TryFrom<&'a str, Error = ValidationError>,
    {
        let mut reserved: Reserved = Reserved::default();
        let mut errors: Vec<ValidateError> = Vec::default();
        let items: Vec<ReservedItemTree> = trees
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter().copied())
            .collect();
        for (index, item) in items.iter().enumerate() {
            let result: Result<(), ValidateError> = match *item {
                ReservedItemTree::Name(span) => {
                    self.validate_reserved_name::<N>(span, &items[..index], &mut reserved)
                }
                _ => self.validate_reserved_tags(item, &items[..index], &mut reserved),
            };
            if let Err(error) = result {
                errors.push(error);
            }
        }
        if errors.is_empty() {
            Ok(reserved)
        } else {
            Err(errors)
        }
    }

    /// Validates the name at the `span` and adds it to the `reserved` items after the `earlier`.
    fn validate_reserved_name<N>(
        &self,
        span: Span,
        earlier: &[ReservedItemTree],
        reserved: &mut Reserved,
    ) -> Result<(), ValidateError>
    where
        for<'a> N: TryFrom<&'a str, Error = ValidationError>,
    {
        self.validate_name::<N>(span)?;
        let name: &str = span.text(self.source());
        reserved
            .add_name(name.to_string())
            .map_err(|error: TreeError| {
                let first: Option<Span> = earlier
                    .iter()
                    .map(ReservedItemTree::span)
                    .find(|earlier: &Span| earlier.text(self.source()) == name);
                ValidateError::new(span, ValidateErrorReason::Tree(error)).with_first(first)
            })
    }

    /// Validates the tag numbers of the `item` and adds them to the `reserved` after the `earlier`.
    fn validate_reserved_tags(
        &self,
        item: &ReservedItemTree,
        earlier: &[ReservedItemTree],
        reserved: &mut Reserved,
    ) -> Result<(), ValidateError> {
        let tag_range: TagRange = self.validate_tag_range(item)?;
        reserved
            .add_tag_range(tag_range)
            .map_err(|error: TreeError| {
                let first: Option<Span> = self.reserving_item(earlier, tag_range);
                ValidateError::new(item.span(), ValidateErrorReason::Tree(error)).with_first(first)
            })
    }

    /// Validates the tag number or the range of tag numbers of the `item`.
    fn validate_tag_range(&self, item: &ReservedItemTree) -> Result<TagRange, ValidateError> {
        match *item {
            ReservedItemTree::Range { start, end } => {
                let start: NonZeroU16 = self.validate_tag_number(start)?;
                let end: NonZeroU16 = self.validate_tag_number(end)?;
                TagRange::new(start, end).map_err(|error: TreeError| {
                    ValidateError::new(item.span(), ValidateErrorReason::Tree(error))
                })
            }
            _ => Ok(TagRange::from(self.validate_tag_number(item.span())?)),
        }
    }

    /// Gets the span of the first of the `items` that reserves a tag number of the `tag_range`.
    fn reserving_item<'a, I>(&self, items: I, tag_range: TagRange) -> Option<Span>
    where
        I: IntoIterator<Item = &'a ReservedItemTree>,
    {
        items
            .into_iter()
            .find(|item: &&ReservedItemTree| {
                self.reserved_tag_range(item)
                    .is_some_and(|reserved: TagRange| reserved.overlaps(tag_range))
            })
            .map(|item: &ReservedItemTree| item.span())
    }

    /// Gets the tag numbers of the `item`.
    ///
    /// # Note
    /// - A name or an invalid tag number has none.
    fn reserved_tag_range(&self, item: &ReservedItemTree) -> Option<TagRange> {
        match item {
            ReservedItemTree::Name(_) => None,
            _ => self.validate_tag_range(item).ok(),
        }
    }

    /// Creates the error of the tree `error` of a member at the `span` with a reserved item.
    ///
    /// # Note
    /// - The error also points at the item of the reserved `trees` that reserves it.
    pub(crate) fn reserved_error(
        &self,
        error: TreeError,
        span: Span,
        trees: &[ReservedTree],
    ) -> ValidateError {
        let items: Vec<&ReservedItemTree> = trees
            .iter()
            .flat_map(|tree: &ReservedTree| tree.items.iter())
            .collect();
        let first: Option<Span> = match &error {
            TreeError::ReservedTagNumber { tag_number, .. } => {
                self.reserving_item(items, TagRange::from(*tag_number))
            }
            TreeError::ReservedName { name, .. } => items
                .into_iter()
                .find(|item: &&ReservedItemTree| {
                    matches!(item, ReservedItemTree::Name(span) if span.text(self.source()) == name)
                })
                .map(|item: &ReservedItemTree| item.span()),
            _ => None,
        };
        ValidateError::new(span, ValidateErrorReason::Tree(error)).with_first(first)
    }

    /// Creates the error of the tree `error` of setting the reserved `trees` of a type.
    ///
    /// # Note
    /// - A tag number a service can't reserve is at its item, and any other error at the
    ///   `type_name`.
    pub(crate) fn set_reserved_error(
        &self,
        error: TreeError,
        type_name: Span,
        trees: &[ReservedTree],
    ) -> ValidateError {
        let span: Option<Span> = match &error {
            TreeError::ReservedTagInService { tag_range, .. } => self.reserving_item(
                trees
                    .iter()
                    .flat_map(|tree: &ReservedTree| tree.items.iter()),
                *tag_range,
            ),
            _ => None,
        };
        ValidateError::new(span.unwrap_or(type_name), ValidateErrorReason::Tree(error))
    }
}
